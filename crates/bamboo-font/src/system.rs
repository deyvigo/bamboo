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
    use crate::font::CellMetrics;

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
        pub fn advance(&self, _glyph: u16) -> f64 {
            0.0
        }
        pub fn is_color(&self) -> bool {
            false
        }
        pub fn draw(&self, _: u16, _: i64, _: CellMetrics, _: &mut [u8]) {}
        pub fn draw_color(&self, _: u16, _: (f64, f64), _: CellMetrics, _: &mut [u8]) {}
    }
}

#[cfg(target_os = "macos")]
mod mac {
    use std::ffi::c_void;
    use std::ptr::NonNull;

    use objc2_core_foundation::{CFRange, CFRetained, CFString, CGFloat, CGPoint, CGRect};
    use objc2_core_graphics::CGColorSpace as ColorSpace;
    use objc2_core_graphics::{CGBitmapContextCreate, CGColorSpace, CGContext, CGImageAlphaInfo};
    use objc2_core_text::{CTFont, CTFontOrientation, CTFontSymbolicTraits};

    use crate::font::CellMetrics;

    /// A font the system gave, sized for the grid.
    pub struct SystemFont {
        font: CFRetained<CTFont>,
        name: String,
        /// Whether its glyphs are images in color, as those of an emoji font.
        color: bool,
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
                let color = font
                    .symbolic_traits()
                    .contains(CTFontSymbolicTraits::TraitColorGlyphs);
                let this = Self { font, name, color };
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

        /// Whether the glyphs of the font are images in color.
        pub fn is_color(&self) -> bool {
            self.color
        }

        /// Where the ink of `glyph` starts and how wide it is, in pixels from its origin;
        /// `None` if it has none.
        pub fn ink(&self, glyph: u16) -> Option<(f64, f64)> {
            self.bounds(glyph).map(|(left, _, width, _)| (left, width))
        }

        /// How far `glyph` moves the pen, in pixels.
        pub fn advance(&self, glyph: u16) -> f64 {
            let mut glyph = glyph;
            // SAFETY: one glyph, and no array of advances to fill.
            unsafe {
                self.font.advances_for_glyphs(
                    CTFontOrientation::Horizontal,
                    NonNull::from(&mut glyph),
                    std::ptr::null_mut(),
                    1,
                )
            }
        }

        /// The box of the ink of `glyph` in pixels from its origin: left, bottom (above the
        /// baseline), width and height; `None` if it has none.
        fn bounds(&self, glyph: u16) -> Option<(f64, f64, f64, f64)> {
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
            (rect.size.width > 0.0 && rect.size.height > 0.0).then_some((
                rect.origin.x,
                rect.origin.y,
                rect.size.width,
                rect.size.height,
            ))
        }

        /// Draws the color glyph `glyph` over `out`, a `width × height` bitmap of
        /// premultiplied RGBA with the first row on top.
        ///
        /// The glyph is scaled down, keeping its proportions, to fit a box of the height
        /// of `out` that starts `room.0` pixels from its left and is `room.1` wide, and
        /// centered in it. The baseline is `baseline` pixels from the top.
        pub fn draw_color(&self, glyph: u16, room: (f64, f64), cell: CellMetrics, out: &mut [u8]) {
            let CellMetrics {
                width,
                height,
                baseline,
            } = cell;
            let Some((left, bottom, ink_width, ink_height)) = self.bounds(glyph) else {
                return;
            };
            let (w, h) = (width as usize, height as usize);
            let (x, box_width) = room;
            let box_height = f64::from(height);
            let scale = (box_width / ink_width)
                .min(box_height / ink_height)
                .min(1.0);
            let origin_x = x + (box_width - ink_width * scale) / 2.0 - left * scale;
            // From the bottom of the bitmap. The glyph stays on the baseline unless that
            // pushes it out of the cell.
            let base = box_height - f64::from(baseline);
            let mut origin_y = base;
            let (low, high) = (
                origin_y + bottom * scale,
                origin_y + (bottom + ink_height) * scale,
            );
            if high > box_height {
                origin_y -= high - box_height;
            } else if low < 0.0 {
                origin_y -= low;
            }
            let mut canvas = vec![0u8; w * h * 4];
            // SAFETY: `canvas` outlives the context and holds `w * h * 4` bytes, which is
            // what a premultiplied RGBA context of that size needs.
            unsafe {
                let Some(space) = ColorSpace::new_device_rgb() else {
                    return;
                };
                let Some(context) = CGBitmapContextCreate(
                    canvas.as_mut_ptr().cast::<c_void>(),
                    w,
                    h,
                    8,
                    w * 4,
                    Some(&space),
                    CGImageAlphaInfo::PremultipliedLast.0,
                ) else {
                    return;
                };
                CGContext::set_should_antialias(Some(&context), true);
                CGContext::translate_ctm(Some(&context), origin_x, origin_y);
                CGContext::scale_ctm(Some(&context), scale, scale);
                let mut glyph = glyph;
                let mut position = CGPoint { x: 0.0, y: 0.0 };
                self.font.draw_glyphs(
                    NonNull::from(&mut glyph),
                    NonNull::from(&mut position),
                    1,
                    &context,
                );
            }
            // `over`, with both sides premultiplied.
            let (targets, _) = out.as_chunks_mut::<4>();
            let (drawn_pixels, _) = canvas.as_chunks::<4>();
            for (target, drawn) in targets.iter_mut().zip(drawn_pixels) {
                let keep = 255 - u32::from(drawn[3]);
                for (t, d) in target.iter_mut().zip(drawn) {
                    *t = (u32::from(*d) + u32::from(*t) * keep / 255).min(255) as u8;
                }
            }
        }

        /// Draws `glyph` into `out`, a `width × height` bitmap of coverage bytes with
        /// the first row on top. The origin of the glyph is `x` pixels from the left
        /// and `baseline` pixels from the top. Pixels already in `out` stay where they
        /// are darker.
        pub fn draw(&self, glyph: u16, x: i64, cell: CellMetrics, out: &mut [u8]) {
            let CellMetrics {
                width,
                height,
                baseline,
            } = cell;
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

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    use crate::font::CellMetrics;

    fn emoji() -> Option<(SystemFont, u16)> {
        let font = SystemFont::for_char("Menlo", '😀', 28.0)?;
        let glyph = font.glyph('😀');
        Some((font, glyph))
    }

    fn cell(width: u32, height: u32) -> CellMetrics {
        CellMetrics {
            width,
            height,
            baseline: 30,
        }
    }

    fn rows_with_ink(bitmap: &[u8], width: usize) -> usize {
        bitmap
            .chunks_exact(width * 4)
            .filter(|row| row.as_chunks::<4>().0.iter().any(|px| px[3] > 0))
            .count()
    }

    #[test]
    fn the_emoji_font_has_color_glyphs_and_menlo_does_not() {
        let Some((font, _)) = emoji() else {
            eprintln!("skipped: no emoji font");
            return;
        };
        assert!(font.is_color());
        let letters = SystemFont::for_char("Menlo", '漢', 28.0).unwrap();
        assert!(!letters.is_color());
    }

    #[test]
    fn a_color_glyph_wider_than_its_box_is_scaled_down_not_clipped() {
        let Some((font, glyph)) = emoji() else { return };
        let (width, height) = (4u32, 40u32);
        let mut scaled = vec![0u8; (width * height * 4) as usize];
        font.draw_color(
            glyph,
            (0.0, f64::from(2 * width)),
            cell(width, height),
            &mut scaled,
        );
        // 8 pixels of box for a glyph that is 33 wide: it is about 8 rows tall, not the
        // 28 it would be unscaled and cut.
        let rows = rows_with_ink(&scaled, width as usize);
        assert!((4..=12).contains(&rows), "{rows} rows");
    }

    #[test]
    fn a_color_glyph_that_fits_keeps_its_size() {
        let Some((font, glyph)) = emoji() else { return };
        let (width, height) = (40u32, 40u32);
        let mut out = vec![0u8; (width * height * 4) as usize];
        font.draw_color(
            glyph,
            (0.0, f64::from(2 * width)),
            cell(width, height),
            &mut out,
        );
        assert!(rows_with_ink(&out, width as usize) >= 24);
    }
}
