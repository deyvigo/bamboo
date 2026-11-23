use std::fs::File;
use std::path::Path;

use memmap2::Mmap;
use swash::scale::{Render, ScaleContext, Source};
use swash::zeno::Format;
use swash::{FontRef, Style, Weight};

/// System monospace fonts, in order of preference.
const CANDIDATES: &[&str] = &[
    "/System/Library/Fonts/Menlo.ttc",
    "/System/Library/Fonts/Monaco.ttf",
    "/System/Library/Fonts/Courier.ttc",
];

/// Errors raised while loading a font.
#[derive(Debug, thiserror::Error)]
pub enum FontError {
    #[error("no monospace system font found (tried {0})")]
    NotFound(String),
}

/// The size of one grid cell in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CellMetrics {
    pub width: u32,
    pub height: u32,
    /// Distance from the top of the cell to the text baseline.
    pub baseline: u32,
}

/// Which face of the family to draw with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct FaceStyle {
    pub bold: bool,
    pub italic: bool,
}

impl FaceStyle {
    pub const REGULAR: Self = Self {
        bold: false,
        italic: false,
    };

    fn slot(self) -> usize {
        usize::from(self.bold) | usize::from(self.italic) << 1
    }
}

/// A monospace font mapped into memory, able to rasterize one glyph per cell.
///
/// The font file may hold several faces (regular, bold, italic, bold italic). A face the
/// file lacks is drawn with the regular one.
pub struct Font {
    data: Mmap,
    /// Face indices by [`FaceStyle::slot`]; `faces[0]` is the regular face.
    faces: [usize; 4],
    context: ScaleContext,
    size_px: f32,
    metrics: CellMetrics,
}

impl Font {
    /// Loads the first available system monospace font at `size_pt` points
    /// on a display with the given `scale_factor`.
    pub fn load(size_pt: f32, scale_factor: f64) -> Result<Self, FontError> {
        for path in CANDIDATES {
            if let Some(font) = Self::open(Path::new(path), size_pt, scale_factor) {
                return Ok(font);
            }
        }
        Err(FontError::NotFound(CANDIDATES.join(", ")))
    }

    fn open(path: &Path, size_pt: f32, scale_factor: f64) -> Option<Self> {
        let file = File::open(path).ok()?;
        // SAFETY: system font files are read-only and are not modified while uTrr runs.
        let data = unsafe { Mmap::map(&file) }.ok()?;
        let faces = find_faces(&data)?;
        let size_px = size_px(size_pt, scale_factor);
        let metrics = cell_metrics(&FontRef::from_index(&data, faces[0])?, size_px);
        tracing::info!(
            font = %path.display(),
            ?faces,
            size_px,
            cell_width = metrics.width,
            cell_height = metrics.height,
            "font loaded"
        );
        Some(Self {
            data,
            faces,
            context: ScaleContext::new(),
            size_px,
            metrics,
        })
    }

    /// Changes the size, for example after the display's scale factor changed.
    pub fn set_size(&mut self, size_pt: f32, scale_factor: f64) {
        self.size_px = size_px(size_pt, scale_factor);
        if let Some(font) = FontRef::from_index(&self.data, self.faces[0]) {
            self.metrics = cell_metrics(&font, self.size_px);
        }
    }

    pub fn cell_metrics(&self) -> CellMetrics {
        self.metrics
    }

    /// Whether the font file has a face of its own for `style`, not the regular one.
    pub fn has_face(&self, style: FaceStyle) -> bool {
        style == FaceStyle::REGULAR || self.faces[style.slot()] != self.faces[0]
    }

    /// Rasterizes `ch` into `out` as `width × height` coverage bytes, one cell.
    ///
    /// The glyph sits on the baseline and is clipped to the cell. A character the font
    /// lacks is drawn as the font's `.notdef` glyph. `out` is resized and overwritten.
    pub fn rasterize(&mut self, ch: char, style: FaceStyle, out: &mut Vec<u8>) {
        let CellMetrics {
            width,
            height,
            baseline,
        } = self.metrics;
        out.clear();
        out.resize(width as usize * height as usize, 0);

        let Some(font) = FontRef::from_index(&self.data, self.faces[style.slot()]) else {
            return;
        };
        let glyph = font.charmap().map(ch);
        let mut scaler = self
            .context
            .builder(font)
            .size(self.size_px)
            .hint(false)
            .build();
        let Some(image) = Render::new(&[Source::Outline])
            .format(Format::Alpha)
            .render(&mut scaler, glyph)
        else {
            return;
        };

        let placement = image.placement;
        let left = placement.left;
        let top = i64::from(baseline) - i64::from(placement.top);
        for row in 0..placement.height as usize {
            let y = top + row as i64;
            if !(0..i64::from(height)).contains(&y) {
                continue;
            }
            for col in 0..placement.width as usize {
                let x = i64::from(left) + col as i64;
                if !(0..i64::from(width)).contains(&x) {
                    continue;
                }
                out[y as usize * width as usize + x as usize] =
                    image.data[row * placement.width as usize + col];
            }
        }
    }
}

fn size_px(size_pt: f32, scale_factor: f64) -> f32 {
    size_pt * scale_factor as f32
}

/// The face indices of a font file or collection, by [`FaceStyle::slot`].
///
/// A style without a match uses the regular face, or the first face if there is no
/// regular one.
fn find_faces(data: &[u8]) -> Option<[usize; 4]> {
    let mut found: [Option<usize>; 4] = [None; 4];
    let mut first = None;
    for index in 0.. {
        let Some(font) = FontRef::from_index(data, index) else {
            break;
        };
        first.get_or_insert(index);
        let attributes = font.attributes();
        let bold = attributes.weight() == Weight::BOLD;
        let italic = matches!(attributes.style(), Style::Italic | Style::Oblique(_));
        if attributes.weight() != Weight::NORMAL && !bold {
            continue;
        }
        found[FaceStyle { bold, italic }.slot()].get_or_insert(index);
    }
    let regular = found[0].or(first)?;
    Some(found.map(|face| face.unwrap_or(regular)))
}

fn cell_metrics(font: &FontRef, size_px: f32) -> CellMetrics {
    let metrics = font.metrics(&[]).scale(size_px);
    let advance = font
        .glyph_metrics(&[])
        .scale(size_px)
        .advance_width(font.charmap().map('M'));
    let width = advance.round().max(1.0) as u32;
    let height = (metrics.ascent + metrics.descent + metrics.leading)
        .round()
        .max(1.0) as u32;
    // Half the leading goes above the text.
    let baseline = ((metrics.ascent + metrics.leading / 2.0).round() as u32).min(height);
    CellMetrics {
        width,
        height,
        baseline,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn font(scale: f64) -> Font {
        Font::load(14.0, scale).expect("a system monospace font")
    }

    fn glyph(font: &mut Font, ch: char) -> Vec<u8> {
        let mut out = Vec::new();
        font.rasterize(ch, FaceStyle::REGULAR, &mut out);
        out
    }

    /// Rows (top to bottom) that contain any ink.
    fn inked_rows(font: &Font, bitmap: &[u8]) -> Vec<usize> {
        let width = font.cell_metrics().width as usize;
        bitmap
            .chunks(width)
            .enumerate()
            .filter(|(_, row)| row.iter().any(|&value| value > 0))
            .map(|(index, _)| index)
            .collect()
    }

    #[test]
    fn metrics_describe_a_plausible_cell() {
        let metrics = font(2.0).cell_metrics();
        assert!(metrics.width > 4 && metrics.width < metrics.height);
        assert!(metrics.baseline > 0 && metrics.baseline < metrics.height);
    }

    #[test]
    fn cell_size_scales_with_the_display_factor() {
        let one = font(1.0).cell_metrics();
        let two = font(2.0).cell_metrics();
        assert!(two.width.abs_diff(one.width * 2) <= 1);
        assert!(two.height.abs_diff(one.height * 2) <= 1);
    }

    #[test]
    fn set_size_updates_the_metrics() {
        let mut font = font(1.0);
        let before = font.cell_metrics();
        font.set_size(14.0, 2.0);
        assert!(font.cell_metrics().width > before.width);
    }

    #[test]
    fn every_glyph_is_exactly_one_cell() {
        let mut font = font(2.0);
        let metrics = font.cell_metrics();
        let expected = metrics.width as usize * metrics.height as usize;
        for ch in ['W', 'i', ' ', 'g', '€', '日', '\u{e0b0}'] {
            assert_eq!(glyph(&mut font, ch).len(), expected, "glyph {ch:?}");
        }
    }

    #[test]
    fn letters_have_ink_and_space_does_not() {
        let mut font = font(2.0);
        assert!(glyph(&mut font, 'A').iter().any(|&value| value > 0));
        assert!(glyph(&mut font, ' ').iter().all(|&value| value == 0));
    }

    #[test]
    fn rasterizing_twice_gives_the_same_bitmap() {
        let mut font = font(2.0);
        assert_eq!(glyph(&mut font, 'A'), glyph(&mut font, 'A'));
    }

    #[test]
    fn glyphs_sit_on_the_baseline() {
        let mut font = font(2.0);
        let baseline = font.cell_metrics().baseline as usize;
        // `A` has no descender: no ink below the baseline, ink right above it.
        let bitmap = glyph(&mut font, 'A');
        let rows = inked_rows(&font, &bitmap);
        assert!(rows.iter().all(|&row| row <= baseline), "rows {rows:?}");
        assert!(rows.contains(&(baseline - 1)), "rows {rows:?}");
        // `g` has a descender: ink below the baseline.
        let bitmap = glyph(&mut font, 'g');
        let rows = inked_rows(&font, &bitmap);
        assert!(rows.iter().any(|&row| row > baseline), "rows {rows:?}");
    }

    #[test]
    fn missing_characters_fall_back_to_notdef_without_failing() {
        let mut font = font(2.0);
        let unmapped = glyph(&mut font, '\u{e0b0}');
        assert_eq!(unmapped.len(), glyph(&mut font, 'A').len());
    }

    fn ink(bitmap: &[u8]) -> u64 {
        bitmap.iter().map(|&value| u64::from(value)).sum()
    }

    const BOLD: FaceStyle = FaceStyle {
        bold: true,
        italic: false,
    };
    const ITALIC: FaceStyle = FaceStyle {
        bold: false,
        italic: true,
    };

    #[test]
    fn every_style_rasterizes_one_cell_with_ink() {
        let mut font = font(2.0);
        let metrics = font.cell_metrics();
        let expected = metrics.width as usize * metrics.height as usize;
        for style in [
            FaceStyle::REGULAR,
            BOLD,
            ITALIC,
            FaceStyle {
                bold: true,
                italic: true,
            },
        ] {
            let mut out = Vec::new();
            font.rasterize('A', style, &mut out);
            assert_eq!(out.len(), expected, "{style:?}");
            assert!(out.iter().any(|&value| value > 0), "{style:?}");
        }
    }

    #[test]
    fn bold_has_more_ink_and_italic_differs_from_regular() {
        let mut font = font(2.0);
        if !font.has_face(BOLD) || !font.has_face(ITALIC) {
            return;
        }
        let (mut regular, mut bold, mut italic) = (Vec::new(), Vec::new(), Vec::new());
        font.rasterize('l', FaceStyle::REGULAR, &mut regular);
        font.rasterize('l', BOLD, &mut bold);
        font.rasterize('l', ITALIC, &mut italic);
        assert!(ink(&bold) > ink(&regular));
        assert_ne!(italic, regular);
    }

    #[test]
    fn menlo_has_all_four_faces() {
        let font = font(2.0);
        if std::path::Path::new("/System/Library/Fonts/Menlo.ttc").exists() {
            assert!(font.has_face(BOLD) && font.has_face(ITALIC));
            assert!(font.has_face(FaceStyle {
                bold: true,
                italic: true
            }));
        }
    }
}
