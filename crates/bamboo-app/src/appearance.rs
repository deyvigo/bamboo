//! What the window shows besides the grid: the color of its title bar, the blur behind and
//! where the last frame stays while the window changes size.
//!
//! The title bar is transparent, so it shows the color of the window itself: it is given
//! the background of the terminal and its opacity, and the bar looks like the rest.
//!
//! `winit` only turns the blur on or off, with a fixed radius. The intensity of
//! `background-blur` needs the call it makes itself, `CGSSetWindowBackgroundBlurRadius`,
//! the one Terminal.app uses. It is not documented by Apple, so every failure here is
//! logged and left at that: the window keeps working without the blur.

use std::ffi::c_void;

use bamboo_render::Rgb;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGSMainConnectionID() -> *mut c_void;
    fn CGSSetWindowBackgroundBlurRadius(
        connection: *mut c_void,
        window_number: isize,
        radius: i32,
    ) -> i32;
}

/// The `NSView` of `window`.
///
/// # Safety
/// `window` must be alive for as long as the result is used, and it is used on the main
/// thread.
unsafe fn ns_view(window: &Window) -> Option<&AnyObject> {
    let RawWindowHandle::AppKit(handle) = window.window_handle().ok()?.as_raw() else {
        return None;
    };
    // SAFETY: `ns_view` is the `NSView` of a live window.
    unsafe { Some(handle.ns_view.cast::<AnyObject>().as_ref()) }
}

/// The `NSWindow` of `window`, from its `NSView`.
///
/// # Safety
/// Whether the system moves the window when the pointer drags the place of the title
/// bar. The tab bar stands there, so it is off while a tab is pressed: otherwise the
/// window would move instead of the tab.
pub fn set_movable(window: &Window, movable: bool) {
    // SAFETY: on the main thread, where the event loop calls it.
    unsafe {
        if let Some(ns_window) = ns_window(window) {
            let _: () = msg_send![ns_window, setMovable: movable];
        }
    }
}

/// Makes the input method of `window` forget the text it is composing (a dead key): the
/// next key starts afresh instead of combining with it.
pub fn discard_marked_text(window: &Window) {
    // SAFETY: on the main thread, where the event loop calls it; the context is the
    // view's own and lives as long as it.
    unsafe {
        let Some(view) = ns_view(window) else {
            return;
        };
        let context: *mut AnyObject = msg_send![view, inputContext];
        if let Some(context) = context.as_ref() {
            let _: () = msg_send![context, discardMarkedText];
        }
    }
}

/// As in [`ns_view`].
unsafe fn ns_window(window: &Window) -> Option<&AnyObject> {
    // SAFETY: as the caller promises; `window` is a plain getter of the view.
    unsafe { msg_send![ns_view(window)?, window] }
}

/// The number the window server knows `window` by.
fn window_number(window: &Window) -> Option<isize> {
    // SAFETY: `window` is borrowed for the whole call, and the getter runs on the main
    // thread like the rest of the window code.
    unsafe {
        let number: isize = msg_send![ns_window(window)?, windowNumber];
        Some(number)
    }
}

/// Gives the window the color of the terminal background with its opacity, which is what
/// the transparent title bar shows. Call it after `Window::set_transparent`, which sets
/// its own color.
pub fn set_background(window: &Window, color: Rgb, opacity: f32) {
    // SAFETY: as in `window_number`; the color is a new object the window retains.
    unsafe {
        let Some(ns_window) = ns_window(window) else {
            tracing::warn!("title bar color: the window has no NSWindow");
            return;
        };
        let channel = |value: u8| f64::from(value) / 255.0;
        let color: Option<&AnyObject> = msg_send![
            class!(NSColor),
            colorWithDeviceRed: channel(color.r),
            green: channel(color.g),
            blue: channel(color.b),
            alpha: f64::from(opacity.clamp(0.0, 1.0)),
        ];
        let _: () = msg_send![ns_window, setBackgroundColor: color];
    }
}

/// Blurs what is behind `window` with this intensity; `0` takes the blur away.
pub fn set_blur(window: &Window, intensity: u32) {
    let Some(number) = window_number(window) else {
        tracing::warn!("background-blur: the window has no number to blur");
        return;
    };
    let radius = i32::try_from(intensity).unwrap_or(i32::MAX);
    // SAFETY: the two functions are the system's, called with the connection it gave and
    // the number of one of this application's windows.
    let status = unsafe { CGSSetWindowBackgroundBlurRadius(CGSMainConnectionID(), number, radius) };
    if status != 0 {
        tracing::warn!(status, "background-blur: the system refused the blur");
    }
}

/// Keeps the last frame at its size, pinned to the top left corner, while the window grows
/// and the next frame is not drawn yet. By default the Metal layer stretches it to the new
/// size, so entering full screen (or dragging the edge of the window) shows the text
/// magnified for a moment. The part the old frame does not cover shows the window's own
/// color, which is the background of the terminal (see [`set_background`]).
///
/// The layer is the `CAMetalLayer` that wgpu adds under the view's own layer, so call it
/// after the renderer is created.
pub fn pin_frames_to_top_left(window: &Window) {
    // SAFETY: the view is the one of a live window, used on the main thread, and every
    // call is a plain getter or setter of AppKit and Core Animation.
    unsafe {
        let Some(view) = ns_view(window) else {
            tracing::warn!("frame gravity: the window has no NSView");
            return;
        };
        let root: Option<&AnyObject> = msg_send![view, layer];
        let Some(root) = root else {
            tracing::warn!("frame gravity: the view has no layer");
            return;
        };
        let metal = class!(CAMetalLayer);
        let mut layers: Vec<&AnyObject> = vec![root];
        let sublayers: Option<&AnyObject> = msg_send![root, sublayers];
        if let Some(sublayers) = sublayers {
            let count: usize = msg_send![sublayers, count];
            for index in 0..count {
                layers.push(msg_send![sublayers, objectAtIndex: index]);
            }
        }
        let mut found = false;
        for layer in layers {
            let is_metal: bool = msg_send![layer, isKindOfClass: metal];
            if !is_metal {
                continue;
            }
            // The names of the gravity assume a layer whose contents are not flipped;
            // when they are, the visual top is the layer's bottom.
            let flipped: bool = msg_send![layer, contentsAreFlipped];
            let name = if flipped { c"bottomLeft" } else { c"topLeft" };
            let gravity: Option<&AnyObject> =
                msg_send![class!(NSString), stringWithUTF8String: name.as_ptr()];
            let _: () = msg_send![layer, setContentsGravity: gravity];
            found = true;
        }
        if !found {
            tracing::warn!("frame gravity: no Metal layer under the view");
        }
    }
}
