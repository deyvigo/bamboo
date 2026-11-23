//! What the window shows besides the grid: the color of its title bar and the blur behind.
//!
//! The title bar is transparent, so it shows the color of the window itself: it is given
//! the background of the terminal and its opacity, and the bar looks like the rest.
//!
//! `winit` only turns the blur on or off, with a fixed radius. The intensity of
//! `background-blur` needs the call it makes itself, `CGSSetWindowBackgroundBlurRadius`,
//! the one Terminal.app uses. It is not documented by Apple, so every failure here is
//! logged and left at that: the window keeps working without the blur.

use std::ffi::c_void;

use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use utrr_render::Rgb;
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

/// The `NSWindow` of `window`, from its `NSView`.
///
/// # Safety
/// `window` must be alive for as long as the result is used, and it is used on the main
/// thread.
unsafe fn ns_window(window: &Window) -> Option<&AnyObject> {
    let RawWindowHandle::AppKit(handle) = window.window_handle().ok()?.as_raw() else {
        return None;
    };
    // SAFETY: `ns_view` is the `NSView` of a live window and `window` is a plain getter.
    unsafe {
        let view: &AnyObject = handle.ns_view.cast::<AnyObject>().as_ref();
        msg_send![view, window]
    }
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
