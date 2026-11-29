//! The layer that shows the cursor while it blinks with nothing else happening (H12.6).
//!
//! Presenting a Metal frame at every phase of the blink keeps about 42 MB of graphics
//! memory resident. On macOS the cursor is drawn once into a small `CAMetalLayer` over
//! its cell, and Core Animation blinks it on its own: Bamboo presents nothing until
//! something changes. On other systems there is no layer and the cursor blinks in the
//! grid, as before.

use std::time::Duration;

use bamboo_render::{BlinkStyle, Renderer};
use winit::window::Window;

use crate::blink::{BLINK_INTERVAL, EXPAND_TRANSITION};

/// The key times of the expand animation over one cycle (off then on), as fractions of
/// it, and the size of the cursor at each, from 0 (gone) to 1 (full): it shrinks during
/// the transition, stays gone the rest of the phase, grows back and stays full.
pub fn expand_keyframes(interval: Duration, transition: Duration) -> ([f64; 5], [f64; 5]) {
    let cycle = 2.0 * interval.as_secs_f64();
    let transition = transition.min(interval).as_secs_f64();
    let interval = interval.as_secs_f64();
    let times = [
        0.0,
        transition / cycle,
        interval / cycle,
        (interval + transition) / cycle,
        1.0,
    ];
    (times, [1.0, 0.0, 0.0, 1.0, 1.0])
}

/// How long one cycle of the blink takes: off, then on.
pub fn cycle() -> Duration {
    2 * BLINK_INTERVAL
}

/// The layer over the window, where there is one.
pub struct CursorLayerHost {
    #[cfg(target_os = "macos")]
    native: native::NativeLayer,
}

impl CursorLayerHost {
    /// Makes the layer over the Metal layer of `window` and the surface of `renderer` on
    /// it. `None` where there is no such layer, or when it cannot be made.
    pub fn new(window: &Window, renderer: &mut Renderer) -> Option<Self> {
        #[cfg(target_os = "macos")]
        {
            let native = native::NativeLayer::new(window)?;
            // SAFETY: the layer is a CAMetalLayer, and the surface retains it.
            if !unsafe { renderer.attach_cursor_layer(native.as_ptr()) } {
                return None;
            }
            Some(Self { native })
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = (window, renderer);
            None
        }
    }

    /// Shows the layer over `rect` (physical pixels from the top left of the surface),
    /// blinking with `style` from the off phase.
    pub fn show(&self, rect: [u32; 4], scale: f64, style: BlinkStyle, horizontal: bool) {
        #[cfg(target_os = "macos")]
        self.native.show(rect, scale, style, horizontal);
        #[cfg(not(target_os = "macos"))]
        let _ = (rect, scale, style, horizontal);
    }

    /// Hides the layer and stops its animation.
    pub fn hide(&self) {
        #[cfg(target_os = "macos")]
        self.native.hide();
    }
}

#[cfg(target_os = "macos")]
mod native {
    use std::ffi::c_void;

    use bamboo_render::BlinkStyle;
    use objc2::encode::{Encode, Encoding};
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2::{class, msg_send};
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use winit::window::Window;

    use super::{EXPAND_TRANSITION, cycle, expand_keyframes};
    use crate::blink::BLINK_INTERVAL;

    #[repr(C)]
    #[derive(Clone, Copy, Debug)]
    struct Point {
        x: f64,
        y: f64,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Debug)]
    struct Size {
        width: f64,
        height: f64,
    }

    #[repr(C)]
    #[derive(Clone, Copy, Debug)]
    struct Rect {
        origin: Point,
        size: Size,
    }

    // SAFETY: the same layout as `CGPoint`, `CGSize` and `CGRect` on 64-bit macOS.
    unsafe impl Encode for Point {
        const ENCODING: Encoding = Encoding::Struct("CGPoint", &[f64::ENCODING, f64::ENCODING]);
    }
    // SAFETY: as above.
    unsafe impl Encode for Size {
        const ENCODING: Encoding = Encoding::Struct("CGSize", &[f64::ENCODING, f64::ENCODING]);
    }
    // SAFETY: as above.
    unsafe impl Encode for Rect {
        const ENCODING: Encoding = Encoding::Struct("CGRect", &[Point::ENCODING, Size::ENCODING]);
    }

    /// A `CAMetalLayer` added over the one wgpu draws the window into.
    pub struct NativeLayer {
        layer: Retained<AnyObject>,
        /// The Metal layer of the window, which the cursor layer is placed in.
        parent: Retained<AnyObject>,
    }

    /// An `NSString` from a constant.
    fn string(text: &std::ffi::CStr) -> Retained<AnyObject> {
        // SAFETY: a plain constructor with a NUL-terminated UTF-8 string.
        unsafe { msg_send![class!(NSString), stringWithUTF8String: text.as_ptr()] }
    }

    /// An `NSNumber` holding `value`.
    fn number(value: f64) -> Retained<AnyObject> {
        // SAFETY: a plain constructor.
        unsafe { msg_send![class!(NSNumber), numberWithDouble: value] }
    }

    /// An `NSArray` of `items`.
    fn array(items: &[Retained<AnyObject>]) -> Retained<AnyObject> {
        let pointers: Vec<*const AnyObject> = items.iter().map(Retained::as_ptr).collect();
        // SAFETY: `pointers` holds `items.len()` live objects, which the array retains.
        unsafe {
            msg_send![class!(NSArray), arrayWithObjects: pointers.as_ptr(), count: pointers.len()]
        }
    }

    /// Runs `change` in a Core Animation transaction without implicit animations, so the
    /// layer moves and shows at once.
    fn without_actions(change: impl FnOnce()) {
        // SAFETY: class methods of CATransaction on the main thread.
        unsafe {
            let _: () = msg_send![class!(CATransaction), begin];
            let _: () = msg_send![class!(CATransaction), setDisableActions: true];
        }
        change();
        // SAFETY: closes the transaction opened above.
        unsafe {
            let _: () = msg_send![class!(CATransaction), commit];
        }
    }

    impl NativeLayer {
        pub fn new(window: &Window) -> Option<Self> {
            let RawWindowHandle::AppKit(handle) = window.window_handle().ok()?.as_raw() else {
                return None;
            };
            // SAFETY: the view of a live window, on the main thread; every call is a plain
            // getter, setter or constructor of AppKit and Core Animation.
            unsafe {
                let view = handle.ns_view.cast::<AnyObject>().as_ref();
                let root: Option<Retained<AnyObject>> = msg_send![view, layer];
                let root = root?;
                let parent = Self::metal_layer(&root)?;
                let layer: Retained<AnyObject> = msg_send![class!(CAMetalLayer), new];
                let _: () = msg_send![&*layer, setHidden: true];
                let _: () = msg_send![&*layer, setOpaque: false];
                // The expand style shrinks the bounds: the contents stay at their size,
                // centered and cut, as the grid draws it.
                let _: () = msg_send![&*layer, setMasksToBounds: true];
                let center = string(c"center");
                let _: () = msg_send![&*layer, setContentsGravity: &*center];
                let _: () = msg_send![&*layer, setContentsScale: window.scale_factor()];
                let _: () = msg_send![&*parent, addSublayer: &*layer];
                Some(Self { layer, parent })
            }
        }

        /// The `CAMetalLayer` wgpu draws into: the view's own layer or one under it.
        ///
        /// # Safety
        /// `root` is the live layer of the view, used on the main thread.
        unsafe fn metal_layer(root: &AnyObject) -> Option<Retained<AnyObject>> {
            // SAFETY: plain getters on live layers.
            unsafe {
                let metal = class!(CAMetalLayer);
                let is_metal: bool = msg_send![root, isKindOfClass: metal];
                if is_metal {
                    return Some(msg_send![root, self]);
                }
                let sublayers: Option<Retained<AnyObject>> = msg_send![root, sublayers];
                let sublayers = sublayers?;
                let count: usize = msg_send![&*sublayers, count];
                (0..count).find_map(|index| {
                    let layer: Retained<AnyObject> = msg_send![&*sublayers, objectAtIndex: index];
                    let is_metal: bool = msg_send![&*layer, isKindOfClass: metal];
                    is_metal.then_some(layer)
                })
            }
        }

        pub fn as_ptr(&self) -> *mut c_void {
            Retained::as_ptr(&self.layer).cast_mut().cast()
        }

        pub fn show(&self, rect: [u32; 4], scale: f64, style: BlinkStyle, horizontal: bool) {
            let layer = &*self.layer;
            // SAFETY: getters and setters of live layers and constructors of animations,
            // on the main thread.
            without_actions(|| unsafe {
                let bounds: Rect = msg_send![&*self.parent, bounds];
                // Without flipped contents the y axis of the parent goes up.
                let flipped: bool = msg_send![&*self.parent, contentsAreFlipped];
                let [x, y, width, height] = rect.map(|value| f64::from(value) / scale);
                let top = if flipped {
                    y
                } else {
                    bounds.size.height - y - height
                };
                let frame = Rect {
                    origin: Point { x, y: top },
                    size: Size { width, height },
                };
                let _: () = msg_send![layer, setContentsScale: scale];
                let _: () = msg_send![layer, setFrame: frame];
                let _: () = msg_send![layer, removeAllAnimations];
                let animation = match style {
                    BlinkStyle::Blink => Self::blink_animation(),
                    BlinkStyle::Expand => {
                        Self::expand_animation(if horizontal { width } else { height }, horizontal)
                    }
                };
                let key = string(c"blink");
                let _: () = msg_send![layer, addAnimation: &*animation, forKey: &*key];
                let _: () = msg_send![layer, setHidden: false];
            });
        }

        pub fn hide(&self) {
            let layer = &*self.layer;
            // SAFETY: setters of a live layer on the main thread.
            without_actions(|| unsafe {
                let _: () = msg_send![layer, setHidden: true];
                let _: () = msg_send![layer, removeAllAnimations];
            });
        }

        /// A repeating keyframe animation of `path` with `values` at `times`.
        ///
        /// # Safety
        /// On the main thread.
        unsafe fn keyframes(
            path: &std::ffi::CStr,
            values: &[f64],
            times: &[f64],
        ) -> Retained<AnyObject> {
            let path = string(path);
            // SAFETY: constructors and setters of a new animation.
            unsafe {
                let animation: Retained<AnyObject> =
                    msg_send![class!(CAKeyframeAnimation), animationWithKeyPath: &*path];
                let values = array(&values.iter().copied().map(number).collect::<Vec<_>>());
                let times = array(&times.iter().copied().map(number).collect::<Vec<_>>());
                let _: () = msg_send![&*animation, setValues: &*values];
                let _: () = msg_send![&*animation, setKeyTimes: &*times];
                let _: () = msg_send![&*animation, setDuration: cycle().as_secs_f64()];
                let _: () = msg_send![&*animation, setRepeatCount: f32::INFINITY];
                animation
            }
        }

        /// Off for one interval, on for the next, flipping at once.
        fn blink_animation() -> Retained<AnyObject> {
            // SAFETY: on the main thread, as `show`.
            unsafe {
                let animation = Self::keyframes(c"opacity", &[0.0, 1.0], &[0.0, 0.5, 1.0]);
                let discrete = string(c"discrete");
                let _: () = msg_send![&*animation, setCalculationMode: &*discrete];
                animation
            }
        }

        /// Shrinks to nothing from the center and grows back, as the grid does: the
        /// height, or the width of an underline, `size` points at full size.
        fn expand_animation(size: f64, horizontal: bool) -> Retained<AnyObject> {
            let (times, levels) = expand_keyframes(BLINK_INTERVAL, EXPAND_TRANSITION);
            let values = levels.map(|level| level * size);
            let path = if horizontal {
                c"bounds.size.width"
            } else {
                c"bounds.size.height"
            };
            // SAFETY: on the main thread, as `show`.
            unsafe {
                let animation = Self::keyframes(path, &values, &times);
                let ease = string(c"easeInEaseOut");
                let linear = string(c"linear");
                let ease: Retained<AnyObject> =
                    msg_send![class!(CAMediaTimingFunction), functionWithName: &*ease];
                let linear: Retained<AnyObject> =
                    msg_send![class!(CAMediaTimingFunction), functionWithName: &*linear];
                let functions = array(&[ease.clone(), linear.clone(), ease, linear]);
                let _: () = msg_send![&*animation, setTimingFunctions: &*functions];
                animation
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expand_shrinks_during_the_transition_and_grows_back_after_the_interval() {
        let (times, levels) = expand_keyframes(BLINK_INTERVAL, EXPAND_TRANSITION);
        let cycle = 1.06;
        let expected = [0.0, 0.15 / cycle, 0.53 / cycle, 0.68 / cycle, 1.0];
        for (time, want) in times.iter().zip(expected) {
            assert!((time - want).abs() < 1e-9, "{times:?}");
        }
        assert_eq!(levels, [1.0, 0.0, 0.0, 1.0, 1.0]);
        assert!(times.windows(2).all(|pair| pair[0] <= pair[1]));
    }

    #[test]
    fn a_transition_longer_than_the_interval_is_cut_to_it() {
        let interval = Duration::from_millis(100);
        let (times, _) = expand_keyframes(interval, Duration::from_millis(300));
        assert_eq!(times, [0.0, 0.5, 0.5, 1.0, 1.0]);
    }

    #[test]
    fn one_cycle_is_an_interval_off_and_one_on() {
        assert_eq!(cycle(), Duration::from_millis(1060));
    }
}
