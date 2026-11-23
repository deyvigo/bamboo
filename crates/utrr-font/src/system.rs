//! The fonts the system itself picks for a character the configured ones lack.
//!
//! On macOS this is `CTFontCreateForString`, which is what Terminal.app and every
//! native app use; it also gives the right font for CJK, Thai, emoji and symbols
//! without a list of file names that changes between releases.
//!
//! The glyphs of these fonts are drawn by CoreText as well. The CJK fonts of recent
//! macOS keep their outlines in a format of Apple's own that no font library reads, so
//! opening their files and drawing the glyphs ourselves is not possible.

#[cfg(target_os = "macos")]
pub use mac::SystemFont;

#[cfg(not(target_os = "macos"))]
pub use other::SystemFont;

/// Without CoreText there is no system font to ask for.
#[cfg(not(target_os = "macos"))]
mod other {
    pub struct SystemFont;

    impl SystemFont {
        pub fn for_char(_base: &str, _ch: char, _size_px: f32) -> Option<Self> {
            None
        }
        pub fn name(&self) -> &str {
            ""
        }
        pub fn resize(&mut self, _size_px: f32) {}
        pub fn glyph(&self, _ch: char) -> u16 {
            0
        }
        pub fn ink(&self, _glyph: u16) -> Option<(f64, f64)> {
            None
        }
        pub fn draw(&self, _: u16, _: i64, _: u32, _: u32, _: u32, _: &mut [u8]) {}
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use std::ffi::c_void;
    use std::ptr::NonNull;

    use objc2_core_foundation::{CFRange, CFRetained, CFString, CGFloat, CGPoint, CGRect};
    use objc2_core_graphics::{CGBitmapContextCreate, CGColorSpace, CGContext, CGImageAlphaInfo};
    use objc2_core_text::{CTFont, CTFontOrientation};

    /// A font the system gave, sized for the grid.
    pub struct SystemFont {
        font: CFRetained<CTFont>,
        name: String,
    }

    // SAFETY: a `CTFont` is immutable and CoreText documents it as safe to use from any
    // thread; the font is only ever used through `&self`.
    unsafe impl Send for SystemFont {}
    unsafe impl Sync for SystemFont {}

    impl SystemFont {
        /// The font the system would use to draw `ch` where the font called `base` lacks
        /// it, at `size_px` pixels, or `None` if it has none. `LastResort`, the system's
        /// font of boxes with the number of the block, counts as none.
        pub fn for_char(base: &str, ch: char, size_px: f32) -> Option<Self> {
            let base = CFString::from_str(base);
            let text = CFString::from_str(ch.encode_utf8(&mut [0; 4]));
            // SAFETY: the strings are alive for the calls, a null matrix is the identity
            // and the range is the whole of `text`.
            unsafe {
                let font = CTFont::with_name(&base, 14.0, std::ptr::null());
                let range = CFRange {
                    location: 0,
                    length: text.length(),
                };
                let fallback = font.for_string(&text, range);
                let name = fallback.post_script_name().to_string();
                if name == "LastResort" {
                    return None;
                }
                let font =
                    fallback.copy_with_attributes(CGFloat::from(size_px), std::ptr::null(), None);
                let this = Self { font, name };
                (this.glyph(ch) != 0).then_some(this)
            }
        }

        pub fn name(&self) -> &str {
            &self.name
        }

        /// Gives the font a new size in pixels.
        pub fn resize(&mut self, size_px: f32) {
            // SAFETY: a null matrix is the identity.
            self.font = unsafe {
                self.font
                    .copy_with_attributes(CGFloat::from(size_px), std::ptr::null(), None)
            };
        }

        /// The glyph of this font for `ch`, or 0.
        pub fn glyph(&self, ch: char) -> u16 {
            let mut units = [0u16; 2];
            let units = ch.encode_utf16(&mut units);
            let mut glyphs = [0u16; 2];
            // SAFETY: both buffers hold `units.len()` elements.
            let found = unsafe {
                self.font.glyphs_for_characters(
                    NonNull::from(&mut units[0]),
                    NonNull::from(&mut glyphs[0]),
                    units.len() as isize,
                )
            };
            if found { glyphs[0] } else { 0 }
        }

        /// Where the ink of `glyph` starts and how wide it is, in pixels from its origin;
        /// `None` if it has none.
        pub fn ink(&self, glyph: u16) -> Option<(f64, f64)> {
            let mut glyph = glyph;
            let mut rect = CGRect::default();
            // SAFETY: one glyph and one rect.
            unsafe {
                self.font.bounding_rects_for_glyphs(
                    CTFontOrientation::Horizontal,
                    NonNull::from(&mut glyph),
                    &mut rect,
                    1,
                );
            }
            (rect.size.width > 0.0 && rect.size.height > 0.0)
                .then_some((rect.origin.x, rect.size.width))
        }

        /// Draws `glyph` into `out`, a `width × height` bitmap of coverage bytes with
        /// the first row on top. The origin of the glyph is `x` pixels from the left
        /// and `baseline` pixels from the top. Pixels already in `out` stay where they
        /// are darker.
        pub fn draw(
            &self,
            glyph: u16,
            x: i64,
            baseline: u32,
            width: u32,
            height: u32,
            out: &mut [u8],
        ) {
            let (w, h) = (width as usize, height as usize);
            let mut canvas = vec![0u8; w * h];
            // SAFETY: `canvas` outlives the context and holds `w * h` bytes, one per
            // pixel, which is what an alpha-only context of that size needs.
            unsafe {
                let Some(context) = CGBitmapContextCreate(
                    canvas.as_mut_ptr().cast::<c_void>(),
                    w,
                    h,
                    8,
                    w,
                    None::<&CGColorSpace>,
                    CGImageAlphaInfo::Only.0,
                ) else {
                    return;
                };
                CGContext::set_should_antialias(Some(&context), true);
                CGContext::set_should_smooth_fonts(Some(&context), false);
                CGContext::set_gray_fill_color(Some(&context), 1.0, 1.0);
                let mut glyph = glyph;
                let mut position = CGPoint {
                    x: x as CGFloat,
                    y: CGFloat::from(height) - CGFloat::from(baseline),
                };
                self.font.draw_glyphs(
                    NonNull::from(&mut glyph),
                    NonNull::from(&mut position),
                    1,
                    &context,
                );
            }
            for (target, drawn) in out.iter_mut().zip(&canvas) {
                *target = (*target).max(*drawn);
            }
        }
    }
}
