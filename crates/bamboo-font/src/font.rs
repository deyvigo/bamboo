use std::collections::HashSet;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use harfrust::{Buffer, Direction, ShaperFont, Tag};
use memmap2::Mmap;
use swash::scale::{Render, ScaleContext, Source};
use swash::zeno::Format;
use swash::{FontRef, Style};

use crate::{lines, system};

/// System monospace fonts, in order of preference.
const CANDIDATES: &[&str] = &[
    "/System/Library/Fonts/Menlo.ttc",
    "/System/Library/Fonts/Monaco.ttf",
    "/System/Library/Fonts/Courier.ttc",
];

/// The font of the interface of the system, by its file: macOS.
const UI_FILES: &[&str] = &["/System/Library/Fonts/SFNS.ttf"];
/// The font of the interface by family, where there is no file of the system to take:
/// common sans-serif ones of Linux.
const UI_FAMILIES: &[&str] = &["Cantarell", "Ubuntu", "Noto Sans", "DejaVu Sans"];

/// Where fonts are looked up by family name.
const FONT_DIRS: &[&str] = &["/System/Library/Fonts", "/Library/Fonts"];
/// How deep inside a font directory the search goes.
const SEARCH_DEPTH: usize = 3;
/// The most glyphs that can put ink in one cell. More are dropped.
const MAX_PARTS: usize = 4;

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

/// An OpenType feature to shape with, such as `liga`; `enabled: false` turns it off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Feature {
    pub tag: [u8; 4],
    pub enabled: bool,
}

/// The features on unless the configuration says otherwise.
pub const DEFAULT_FEATURES: [Feature; 2] = [
    Feature {
        tag: *b"calt",
        enabled: true,
    },
    Feature {
        tag: *b"liga",
        enabled: true,
    },
];

/// What [`Font::shape`] needs to know about the cells besides their characters.
#[derive(Clone, Copy, Debug, Default)]
pub struct ShapeHints<'a> {
    /// Cells where a ligature must not be.
    pub breaks: &'a [usize],
    /// Cells with an edge on their left (the edge of a selection): a ligature that
    /// covers the cell and the one before it is broken, and one that does not cross the
    /// edge is left whole.
    pub edges: &'a [usize],
    /// Cells that are the left half of a wide character, sorted. The ink of their glyph
    /// is shared between that cell and the next one, which holds the right half.
    pub wide: &'a [usize],
}

/// A glyph that puts ink in a cell: `glyph` of a font, whose own cell is `dx` cells to
/// the right of this one (so `dx` is negative for a glyph that starts in an earlier cell).
///
/// `font` says which font the glyph is of: 0 is the main one, then the other
/// `font-family` ones in order and then the ones the system gave. `span` is how many cells
/// a glyph in color is scaled to fit, 1 or 2; it is 0 for the rest.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Part {
    pub glyph: u16,
    pub dx: i8,
    pub font: u8,
    pub span: u8,
}

/// What is drawn in one cell: up to [`MAX_PARTS`] glyphs, usually one at `dx` 0.
///
/// A ligature glyph that spans several cells appears in each of them, so the cell shows
/// its slice. A glyph the font substitutes into a neighbor's cell does too.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct CellGlyphs {
    parts: [Part; MAX_PARTS],
    len: u8,
}

impl CellGlyphs {
    /// A cell that shows one glyph in its own cell.
    pub fn single(glyph: u16) -> Self {
        let mut cell = Self::default();
        cell.push(Part {
            glyph,
            dx: 0,
            font: 0,
            span: 0,
        });
        cell
    }

    /// A cell that shows `ch` drawn by code (a line, a block or a separator) and not by a
    /// font.
    fn drawn(ch: char) -> Self {
        let mut cell = Self::default();
        cell.push(Part {
            glyph: ch as u32 as u16,
            dx: 0,
            font: lines::DRAWN_FONT,
            span: 0,
        });
        cell
    }

    pub fn parts(&self) -> &[Part] {
        &self.parts[..usize::from(self.len)]
    }

    /// Nothing to draw: a space, or a glyph without ink.
    pub fn is_blank(&self) -> bool {
        self.len == 0
    }

    /// Whether any glyph of the cell starts in another cell, as a ligature does.
    pub fn is_spanning(&self) -> bool {
        self.parts().iter().any(|part| part.dx != 0)
    }

    fn push(&mut self, part: Part) {
        if usize::from(self.len) < MAX_PARTS {
            self.parts[usize::from(self.len)] = part;
            self.len += 1;
        }
    }
}

/// A glyph of a line of proportional text (the bars), placed by the advances of the
/// glyphs before it rather than in a cell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LineGlyph {
    pub glyph: CellGlyphs,
    /// Where its origin is, in pixels from the start of the line.
    pub x: f32,
}

/// One face of the family: the file it is in and its index inside it.
#[derive(Clone)]
struct Face {
    data: Arc<Mmap>,
    index: usize,
    path: PathBuf,
}

impl Face {
    fn swash(&self) -> Option<FontRef<'_>> {
        FontRef::from_index(&self.data, self.index)
    }

    fn same_as(&self, other: &Face) -> bool {
        Arc::ptr_eq(&self.data, &other.data) && self.index == other.index
    }

    /// Where to find the face again once it is let go.
    fn location(&self) -> (PathBuf, usize) {
        (self.path.clone(), self.index)
    }
}

/// The weight of normal text and of bold text, from 1 to 1000.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Weights {
    pub normal: u16,
    pub bold: u16,
}

impl Weights {
    pub const DEFAULT: Self = Self {
        normal: 400,
        bold: 700,
    };

    fn of(self, style: FaceStyle) -> u16 {
        if style.bold { self.bold } else { self.normal }
    }
}

impl Default for Weights {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// What a face says about its weight and slant.
struct Described {
    /// The weight of the face; for a variable font, the one it has by default.
    weight: f32,
    italic: bool,
    /// The range of the `wght` axis of a variable font.
    axis: Option<(f32, f32)>,
}

impl Face {
    fn describe(&self) -> Option<Described> {
        let font = self.swash()?;
        let attributes = font.attributes();
        let italic = matches!(attributes.style(), Style::Italic | Style::Oblique(_));
        let axis = font
            .variations()
            .find_by_tag(swash::tag_from_bytes(b"wght"))
            .map(|axis| (axis.min_value(), axis.max_value()));
        Some(Described {
            weight: f32::from(attributes.weight().0),
            italic,
            axis,
        })
    }
}

/// The face of `faces` that draws `weight` best among those with the given slant, and the
/// `wght` value to draw it with when it is a variable font. A static face is the one with
/// the closest weight, the heavier on a tie; a variable one is as close as its axis lets
/// it be.
fn pick(faces: &[Face], italic: Option<bool>, weight: u16) -> Option<(usize, Option<f32>)> {
    let target = f32::from(weight);
    faces
        .iter()
        .enumerate()
        .filter_map(|(at, face)| Some((at, face.describe()?)))
        .filter(|(_, face)| italic.is_none_or(|italic| face.italic == italic))
        .map(|(at, face)| match face.axis {
            Some((low, high)) => {
                let value = target.clamp(low, high);
                (at, Some(value), (target - value).abs(), value)
            }
            None => (at, None, (target - face.weight).abs(), face.weight),
        })
        .min_by(|a, b| a.2.total_cmp(&b.2).then(b.3.total_cmp(&a.3)))
        .map(|(at, value, _, _)| (at, value))
}

/// The faces of one family and the four of them in use, with their shaping views, built
/// the first time each shapes.
struct FontSet {
    /// Every face of the family, so the weights can be chosen again.
    all: Vec<Face>,
    /// The face of each [`FaceStyle::slot`].
    faces: [Face; 4],
    /// The `wght` value each of them is drawn with, if it is a variable font.
    wght: [Option<f32>; 4],
    shaping: [Option<harfrust::font::Font>; 4],
}

impl FontSet {
    /// A set from the faces of a family, with each style at its weight. `None` if there
    /// is no face.
    fn new(all: Vec<Face>, weights: Weights) -> Option<Self> {
        let first = all.first()?.clone();
        let mut set = Self {
            all,
            faces: [first.clone(), first.clone(), first.clone(), first],
            wght: [None; 4],
            shaping: [None, None, None, None],
        };
        set.choose(weights);
        Some(set)
    }

    /// Picks the face of each style for `weights`. A style with no face of its slant
    /// uses the one that is not slanted.
    fn choose(&mut self, weights: Weights) {
        for slot in 0..4 {
            let style = FaceStyle {
                bold: slot & 1 == 1,
                italic: slot >> 1 == 1,
            };
            let weight = weights.of(style);
            let found = pick(&self.all, Some(style.italic), weight)
                .or_else(|| pick(&self.all, Some(false), weight))
                .or_else(|| pick(&self.all, None, weight));
            if let Some((at, wght)) = found {
                self.faces[slot] = self.all[at].clone();
                self.wght[slot] = wght;
            }
            self.shaping[slot] = None;
        }
    }

    /// Opens the face of `slot` for shaping, at its weight, if it is not yet: a bold
    /// drawn from a variable font is shaped with the advances of that weight.
    fn prepare_shaping(&mut self, slot: usize) {
        if self.shaping[slot].is_some() {
            return;
        }
        let face = &self.faces[slot];
        let source: Arc<dyn AsRef<[u8]> + Send + Sync> = face.data.clone();
        self.shaping[slot] = harfrust::font::Font::new(source, face.index as u32).map(|font| {
            match self.wght[slot] {
                Some(value) => font
                    .instance_builder()
                    .variations([("wght", value)])
                    .build(),
                None => font,
            }
        });
    }

    /// The `wght` setting of `slot`, ready for the scaler.
    fn variation(&self, slot: usize) -> Option<(&'static str, f32)> {
        self.wght[slot].map(|value| ("wght", value))
    }

    /// Whether the face for `style` has a glyph of its own for `ch`.
    fn has_glyph(&self, style: FaceStyle, ch: char) -> bool {
        self.faces[style.slot()]
            .swash()
            .is_some_and(|font| font.charmap().map(ch) != 0)
    }
}

/// A font of the search, by its position: 0 is the main one.
enum Slot {
    Open(Box<FontSet>),
    /// A `font-family` fallback found but not mapped yet: the file and index of each of its faces.
    Pending(Vec<(PathBuf, usize)>),
    /// A font the system gave, drawn by the system itself.
    System(system::SystemFont),
    /// One that could not be opened when it was needed.
    Gone,
}

/// A monospace font mapped into memory, able to rasterize one glyph per cell.
///
/// A family may be spread over several files and a file may hold several faces (regular,
/// bold, italic, bold italic). A face the family lacks is drawn with the regular one.
pub struct Font {
    /// The fonts a character is looked up in, in order: the main one (`sets[0]`, always
    /// open), the other families of `font-family` and the ones the system gave.
    sets: Vec<Slot>,
    /// The font of each char of the run being shaped, by position in `sets`.
    assigned: Vec<u8>,
    /// The chars of the run being shaped with the ones drawn by code swapped for spaces.
    plain: Vec<char>,
    /// Chars no font has, so the system is not asked again.
    unavailable: HashSet<char>,
    features: Vec<harfrust::Feature>,
    /// The cells each substituted glyph of the last shaping covers, first to last.
    groups: Vec<(usize, usize)>,
    buffer: Buffer,
    context: ScaleContext,
    size_px: f32,
    scale_factor: f64,
    /// The cell of the font alone, before `line-height` and `letter-spacing`.
    natural: CellMetrics,
    /// The weights of the normal and the bold faces.
    weights: Weights,
    /// The cell in use: `natural` adjusted by `adjust`.
    metrics: CellMetrics,
    adjust: Adjust,
    /// Pixels a glyph moves to the right inside the cell, to stay centered in the extra
    /// width of `letter-spacing`.
    offset_x: i64,
}

/// How the cell differs from the one the font gives.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Adjust {
    /// Multiplies the height of the cell.
    line_height: f32,
    /// Width added to the cell, in points.
    letter_spacing_pt: f32,
}

impl Default for Adjust {
    fn default() -> Self {
        Self {
            line_height: 1.0,
            letter_spacing_pt: 0.0,
        }
    }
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

    /// Loads the proportional font of the interface of the system (SF Pro on macOS), or
    /// `None` if there is none.
    pub fn load_system_ui(size_pt: f32, scale_factor: f64) -> Option<Self> {
        UI_FILES
            .iter()
            .find_map(|path| Self::open(Path::new(path), size_pt, scale_factor))
            .or_else(|| {
                UI_FAMILIES
                    .iter()
                    .find_map(|family| Self::load_family(family, size_pt, scale_factor))
            })
    }

    /// Loads the font family called `family` from the system font directories and the
    /// user's, or `None` if there is no such family. The match ignores case, spaces and
    /// punctuation.
    pub fn load_family(family: &str, size_pt: f32, scale_factor: f64) -> Option<Self> {
        let faces = find_family(family)?;
        Self::from_faces(faces, size_pt, scale_factor)
    }

    /// Loads the fonts of `families`, the first one found being the main font and the
    /// rest the ones a character is looked up in when the main one lacks it. If none is
    /// found the default font is the main one. Also returns the families that were not
    /// found, in order, so they can be told to the user.
    ///
    /// The fallback families are only located here; each one is mapped into memory the
    /// first time a character needs it.
    pub fn load_families(
        families: &[String],
        size_pt: f32,
        scale_factor: f64,
    ) -> Result<(Self, Vec<String>), FontError> {
        let mut missing = Vec::new();
        let mut found = Vec::new();
        for family in families {
            match find_family(family) {
                Some(faces) => found.push(faces),
                None => missing.push(family.clone()),
            }
        }
        let mut found = found.into_iter();
        let mut font = match found
            .next()
            .and_then(|f| Self::from_faces(f, size_pt, scale_factor))
        {
            Some(font) => font,
            None => Self::load(size_pt, scale_factor)?,
        };
        for faces in found {
            font.sets
                .push(Slot::Pending(faces.iter().map(Face::location).collect()));
        }
        Ok((font, missing))
    }

    /// Loads the font file at `path`, whatever its family.
    pub fn load_file(path: &Path, size_pt: f32, scale_factor: f64) -> Option<Self> {
        Self::open(path, size_pt, scale_factor)
    }

    fn open(path: &Path, size_pt: f32, scale_factor: f64) -> Option<Self> {
        let data = map_file(path)?;
        let faces: Vec<Face> = (0..)
            .map_while(|index| {
                FontRef::from_index(&data, index)?;
                Some(Face {
                    data: Arc::clone(&data),
                    index,
                    path: path.to_path_buf(),
                })
            })
            .collect();
        tracing::info!(font = %path.display(), "font file found");
        Self::from_faces(faces, size_pt, scale_factor)
    }

    fn from_faces(faces: Vec<Face>, size_pt: f32, scale_factor: f64) -> Option<Self> {
        let size_px = size_px(size_pt, scale_factor);
        let set = FontSet::new(faces, Weights::DEFAULT)?;
        let natural = cell_metrics(&set.faces[0].swash()?, set.wght[0], size_px);
        let (metrics, offset_x) = adjusted(natural, Adjust::default(), scale_factor);
        tracing::info!(
            size_px,
            cell_width = metrics.width,
            cell_height = metrics.height,
            "font loaded"
        );
        Some(Self {
            sets: vec![Slot::Open(Box::new(set))],
            assigned: Vec::new(),
            plain: Vec::new(),
            unavailable: HashSet::new(),
            features: shaping_features(&DEFAULT_FEATURES),
            groups: Vec::new(),
            buffer: Buffer::new(),
            context: ScaleContext::new(),
            size_px,
            scale_factor,
            natural,
            weights: Weights::DEFAULT,
            metrics,
            adjust: Adjust::default(),
            offset_x,
        })
    }

    /// Changes the size, for example after the display's scale factor changed.
    pub fn set_size(&mut self, size_pt: f32, scale_factor: f64) {
        self.size_px = size_px(size_pt, scale_factor);
        self.scale_factor = scale_factor;
        for slot in &mut self.sets {
            if let Slot::System(font) = slot {
                font.resize(self.size_px);
            }
        }
        self.measure();
    }

    /// Measures the cell again, with the face of normal text at its weight.
    fn measure(&mut self) {
        let set = self.main();
        if let Some(font) = set.faces[0].swash() {
            self.natural = cell_metrics(&font, set.wght[0], self.size_px);
            self.readjust();
        }
    }

    /// Sets the weight of normal and of bold text. A variable font is drawn at that
    /// weight; another one uses the face of the family closest to it. Says whether the
    /// cell changed, in which case the caller builds the atlas again; the glyphs already
    /// drawn are not valid either way.
    pub fn set_weights(&mut self, weights: Weights) -> bool {
        self.weights = weights;
        for slot in &mut self.sets {
            if let Slot::Open(set) = slot {
                set.choose(weights);
            }
        }
        let before = self.metrics;
        self.measure();
        self.metrics != before
    }

    /// Sets how the cell differs from the font's own: `line_height` multiplies its
    /// height and `letter_spacing_pt` adds points to its width (scaled with the display).
    /// The text keeps its place in the middle of the extra space. The glyphs already
    /// drawn are not valid any more: the caller builds the atlas again.
    pub fn set_metrics(&mut self, line_height: f32, letter_spacing_pt: f32) {
        self.adjust = Adjust {
            line_height,
            letter_spacing_pt,
        };
        self.readjust();
    }

    fn readjust(&mut self) {
        (self.metrics, self.offset_x) = adjusted(self.natural, self.adjust, self.scale_factor);
    }

    /// Sets the OpenType features text is shaped with.
    pub fn set_features(&mut self, features: &[Feature]) {
        self.features = shaping_features(features);
    }

    pub fn cell_metrics(&self) -> CellMetrics {
        self.metrics
    }

    /// Whether the font has a face of its own for `style`, not the regular one.
    pub fn has_face(&self, style: FaceStyle) -> bool {
        let set = self.main();
        let (slot, regular) = (style.slot(), 0);
        style == FaceStyle::REGULAR
            || !set.faces[slot].same_as(&set.faces[regular])
            || set.wght[slot] != set.wght[regular]
    }

    /// Rasterizes `ch` into `out` as `width × height` coverage bytes, one cell.
    ///
    /// The glyph sits on the baseline and is clipped to the cell. A character the font
    /// lacks is drawn as the font's `.notdef` glyph. `out` is resized and overwritten.
    pub fn rasterize(&mut self, ch: char, style: FaceStyle, out: &mut Vec<u8>) {
        if lines::is_drawn(ch) {
            return self.rasterize_cell(&CellGlyphs::drawn(ch), style, out);
        }
        let glyph = self.main().faces[style.slot()]
            .swash()
            .map_or(0, |font| font.charmap().map(ch));
        self.rasterize_cell(&CellGlyphs::single(glyph), style, out);
    }

    /// Rasterizes what `cell` shows into `out`, like [`Font::rasterize`].
    pub fn rasterize_cell(&mut self, cell: &CellGlyphs, style: FaceStyle, out: &mut Vec<u8>) {
        let CellMetrics { width, height, .. } = self.metrics;
        out.clear();
        out.resize(width as usize * height as usize, 0);
        let metrics = self.metrics;
        for part in cell.parts() {
            let x = i64::from(part.dx) * i64::from(width) + self.offset_x;
            self.blit(*part, style, metrics, x, out);
        }
    }

    /// Whether `cell` shows a glyph that is an image in color, as an emoji is: draw it
    /// with [`Font::rasterize_color_cell`] and not with [`Font::rasterize_cell`], which
    /// would only give its silhouette.
    pub fn is_color(&self, cell: &CellGlyphs) -> bool {
        cell.parts().first().is_some_and(|part| {
            matches!(self.sets.get(usize::from(part.font)), Some(Slot::System(font)) if font.is_color())
        })
    }

    /// Rasterizes what the color cell `cell` shows into `out` as `width × height` pixels
    /// of premultiplied RGBA, one cell, the first row on top. `out` is resized and
    /// overwritten. A cell that is not in color gives a transparent bitmap.
    pub fn rasterize_color_cell(&mut self, cell: &CellGlyphs, out: &mut Vec<u8>) {
        let CellMetrics { width, height, .. } = self.metrics;
        out.clear();
        out.resize(width as usize * height as usize * 4, 0);
        for part in cell.parts() {
            if let Some(Slot::System(font)) = self.sets.get(usize::from(part.font)) {
                let x = f64::from(part.dx) * f64::from(width);
                let room = (x, f64::from(width) * f64::from(part.span.max(1)));
                font.draw_color(part.glyph, room, self.metrics, out);
            }
        }
    }

    /// Draws one glyph into `out`, a bitmap of the size of `metrics` with the baseline
    /// where it says, with the origin of the glyph `x` pixels from its left. Keeps the
    /// darker pixel where two glyphs overlap.
    fn blit(&mut self, part: Part, style: FaceStyle, metrics: CellMetrics, x: i64, out: &mut [u8]) {
        let CellMetrics {
            width,
            height,
            baseline,
        } = metrics;
        let glyph = part.glyph;
        if part.font == lines::DRAWN_FONT {
            if let Some(ch) = char::from_u32(u32::from(glyph)) {
                lines::draw(ch, width, height, out);
            }
            return;
        }
        let set = match self.sets.get(usize::from(part.font)) {
            Some(Slot::Open(set)) => set,
            Some(Slot::System(font)) => {
                font.draw(glyph, x, metrics, out);
                return;
            }
            _ => return,
        };
        let Some(font) = set.faces[style.slot()].swash() else {
            return;
        };
        let mut scaler = self
            .context
            .builder(font)
            .size(self.size_px)
            .hint(false)
            .variations(set.variation(style.slot()))
            .build();
        let Some(image) = Render::new(&[Source::Outline])
            .format(Format::Alpha)
            .render(&mut scaler, glyph)
        else {
            return;
        };

        let placement = image.placement;
        let left = i64::from(placement.left) + x;
        let top = i64::from(baseline) - i64::from(placement.top);
        for row in 0..placement.height as usize {
            let y = top + row as i64;
            if !(0..i64::from(height)).contains(&y) {
                continue;
            }
            for col in 0..placement.width as usize {
                let x = left + col as i64;
                if !(0..i64::from(width)).contains(&x) {
                    continue;
                }
                let target = &mut out[y as usize * width as usize + x as usize];
                *target = (*target).max(image.data[row * placement.width as usize + col]);
            }
        }
    }

    /// Shapes `chars` as a line of proportional text in `style`: each glyph where the
    /// advances of the ones before it leave it, kerning included, with the same fallback
    /// fonts as [`Font::shape`]. Spaces give no glyph, only their advance. Returns the
    /// width of the line in pixels.
    pub fn shape_line(
        &mut self,
        chars: &[char],
        style: FaceStyle,
        out: &mut Vec<LineGlyph>,
    ) -> f32 {
        out.clear();
        if chars.is_empty() {
            return 0.0;
        }
        self.assign_fonts(chars, style);
        let assigned = std::mem::take(&mut self.assigned);
        let features = std::mem::take(&mut self.features);
        let mut pen = 0.0;
        let mut start = 0;
        while start < chars.len() {
            let set = assigned[start];
            let end = start
                + assigned[start..]
                    .iter()
                    .take_while(|other| **other == set)
                    .count();
            pen = self.shape_line_run(
                usize::from(set),
                &chars[start..end],
                style,
                &features,
                pen,
                out,
            );
            start = end;
        }
        self.assigned = assigned;
        self.features = features;
        pen
    }

    /// Shapes a stretch of a line that the font `set` draws, from `pen`, and returns
    /// where the pen ends.
    fn shape_line_run(
        &mut self,
        set: usize,
        chars: &[char],
        style: FaceStyle,
        features: &[harfrust::Feature],
        mut pen: f32,
        out: &mut Vec<LineGlyph>,
    ) -> f32 {
        let font = set as u8;
        if let Some(Slot::System(system)) = self.sets.get(set) {
            let span = u8::from(system.is_color());
            for &ch in chars {
                let glyph = system.glyph(ch);
                if ch != ' ' && glyph != 0 {
                    let mut cell = CellGlyphs::default();
                    cell.push(Part {
                        glyph,
                        dx: 0,
                        font,
                        span,
                    });
                    out.push(LineGlyph {
                        glyph: cell,
                        x: pen,
                    });
                }
                pen += system.advance(glyph) as f32;
            }
            return pen;
        }
        let slot = style.slot();
        let Some(Slot::Open(fontset)) = self.sets.get_mut(set) else {
            return pen;
        };
        fontset.prepare_shaping(slot);
        let Some(hb_font) = &fontset.shaping[slot] else {
            return pen;
        };
        let shaper = ShaperFont::new(hb_font);
        let ratio = self.size_px / f32::from(hb_font.units_per_em().max(1));
        self.buffer.clear();
        for (index, ch) in chars.iter().enumerate() {
            let ch = if *ch == '\0' { ' ' } else { *ch };
            self.buffer.push(u32::from(ch), index as u32);
        }
        self.buffer.set_direction(Direction::LeftToRight);
        self.buffer.guess_segment_properties();
        self.buffer.set_direction(Direction::LeftToRight);
        let options = harfrust::ShapeOptions::new().features(features);
        if harfrust::shape(&shaper, &mut self.buffer, options).is_err() {
            return pen;
        }
        let infos = self.buffer.glyph_infos();
        let positions = self.buffer.glyph_positions();
        for (info, position) in infos.iter().zip(positions) {
            let blank = chars.get(info.cluster as usize) == Some(&' ');
            if let (false, Ok(glyph)) = (blank, u16::try_from(info.glyph_id)) {
                let mut cell = CellGlyphs::default();
                cell.push(Part {
                    glyph,
                    dx: 0,
                    font,
                    span: 0,
                });
                out.push(LineGlyph {
                    glyph: cell,
                    x: pen + position.x_offset as f32 * ratio,
                });
            }
            pen += position.x_advance as f32 * ratio;
        }
        pen
    }

    /// Rasterizes a glyph of a line ([`Font::shape_line`]) into `out` as coverage bytes
    /// of the size of `slot`, with its baseline, and the origin of the glyph `x` pixels
    /// from the left. The glyph is cut only by the edges of `slot`. `out` is resized
    /// and overwritten.
    pub fn rasterize_line_glyph(
        &mut self,
        glyph: &LineGlyph,
        style: FaceStyle,
        slot: CellMetrics,
        x: i64,
        out: &mut Vec<u8>,
    ) {
        out.clear();
        out.resize(slot.width as usize * slot.height as usize, 0);
        for part in glyph.glyph.parts() {
            self.blit(*part, style, slot, x, out);
        }
    }

    /// Rasterizes a glyph of a line in color, as [`Font::rasterize_line_glyph`] does,
    /// into premultiplied RGBA: scaled down to fit its advance and the height of `slot`.
    pub fn rasterize_line_color(
        &mut self,
        glyph: &LineGlyph,
        slot: CellMetrics,
        x: i64,
        out: &mut Vec<u8>,
    ) {
        out.clear();
        out.resize(slot.width as usize * slot.height as usize * 4, 0);
        for part in glyph.glyph.parts() {
            if let Some(Slot::System(font)) = self.sets.get(usize::from(part.font)) {
                let room = (x as f64, font.advance(part.glyph));
                font.draw_color(part.glyph, room, slot, out);
            }
        }
    }

    /// The size of the font in pixels: one em.
    pub fn em(&self) -> f32 {
        self.size_px
    }

    /// Shapes `chars`, one per cell, in `style` and says what each cell shows.
    ///
    /// The result has one entry per char. A glyph that is the font's plain glyph for its
    /// char stays in its own cell. A glyph the features substituted (a ligature, or a
    /// contextual alternate) is also given to every other cell its ink reaches, since
    /// fonts such as Fira Code draw an arrow with the glyph of its last char, reaching
    /// back over the first ones. Without features that apply, the result is the same as
    /// mapping each char alone.
    ///
    /// `hints.breaks` are cells where a ligature must not be: the cells of every
    /// substituted glyph that covers one of them are shaped again, apart and without the
    /// features that join characters, so each char shows its own glyph.
    ///
    /// `hints.wide` are the cells that start a wide character: its glyph is drawn across
    /// that cell and the next one, and is cut at the edge of the pair instead of at the
    /// edge of its own cell.
    pub fn shape(
        &mut self,
        chars: &[char],
        style: FaceStyle,
        hints: ShapeHints<'_>,
        out: &mut Vec<CellGlyphs>,
    ) {
        if !chars.iter().copied().any(lines::is_drawn) {
            return self.shape_chars(chars, style, hints, out);
        }
        // What is drawn by code is shaped as a space, which cuts a ligature like any space
        // and asks no font for the char, and then its cell is replaced by the drawing.
        let mut plain = std::mem::take(&mut self.plain);
        plain.clear();
        plain.extend(
            chars
                .iter()
                .map(|&ch| if lines::is_drawn(ch) { ' ' } else { ch }),
        );
        self.shape_chars(&plain, style, hints, out);
        self.plain = plain;
        for (cell, &ch) in out.iter_mut().zip(chars) {
            if lines::is_drawn(ch) {
                *cell = CellGlyphs::drawn(ch);
            }
        }
    }

    fn shape_chars(
        &mut self,
        chars: &[char],
        style: FaceStyle,
        hints: ShapeHints<'_>,
        out: &mut Vec<CellGlyphs>,
    ) {
        let features = std::mem::take(&mut self.features);
        if self.assign_fonts(chars, style) {
            self.shape_by_font(chars, style, hints, &features, out);
        } else {
            self.shape_run(0, chars, style, hints, &features, out);
        }
        self.features = features;
    }

    /// Shapes `chars` with the font `set` alone, and breaks the ligatures `hints` ask for.
    fn shape_run(
        &mut self,
        set: usize,
        chars: &[char],
        style: FaceStyle,
        hints: ShapeHints<'_>,
        features: &[harfrust::Feature],
        out: &mut Vec<CellGlyphs>,
    ) {
        self.shape_with(set, chars, style, features, hints.wide, out);
        if !hints.breaks.is_empty() || !hints.edges.is_empty() {
            self.break_groups(set, chars, style, hints, features, out);
        }
    }

    /// Shapes a run that more than one font draws: each stretch of chars of the same
    /// font apart, so a ligature never joins chars of two fonts.
    fn shape_by_font(
        &mut self,
        chars: &[char],
        style: FaceStyle,
        hints: ShapeHints<'_>,
        features: &[harfrust::Feature],
        out: &mut Vec<CellGlyphs>,
    ) {
        let assigned = std::mem::take(&mut self.assigned);
        out.clear();
        out.resize(chars.len(), CellGlyphs::default());
        let (mut breaks, mut edges, mut wide, mut stretch) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        let mut start = 0;
        while start < chars.len() {
            let set = assigned[start];
            let end = start
                + assigned[start..]
                    .iter()
                    .take_while(|other| **other == set)
                    .count();
            let within = |cells: &[usize], into: &mut Vec<usize>| {
                into.clear();
                into.extend(
                    cells
                        .iter()
                        .filter(|cell| (start..end).contains(cell))
                        .map(|cell| cell - start),
                );
            };
            within(hints.breaks, &mut breaks);
            // An edge at the start of a stretch is between two fonts: nothing to break.
            within(hints.edges, &mut edges);
            edges.retain(|cell| *cell > 0);
            within(hints.wide, &mut wide);
            let local = ShapeHints {
                breaks: &breaks,
                edges: &edges,
                wide: &wide,
            };
            self.shape_run(
                usize::from(set),
                &chars[start..end],
                style,
                local,
                features,
                &mut stretch,
            );
            out[start..end].copy_from_slice(&stretch);
            start = end;
        }
        self.assigned = assigned;
    }

    /// The main font: the one metrics and baseline come from.
    fn main(&self) -> &FontSet {
        match &self.sets[0] {
            Slot::Open(set) => set,
            _ => unreachable!("the main font is always open"),
        }
    }

    /// Notes in `assigned` which font draws each of `chars`, and says whether any is not
    /// the main one.
    ///
    /// A char goes to the first font that has a glyph for it: the main one, the other
    /// families in order, then one the system gives. Spaces and controls go with the
    /// char before, so they do not cut a run in two. A char no font has stays with the
    /// main one, which draws its `.notdef`.
    fn assign_fonts(&mut self, chars: &[char], style: FaceStyle) -> bool {
        const NEUTRAL: u8 = u8::MAX;
        const MISSING: u8 = u8::MAX - 1;
        let mut assigned = std::mem::take(&mut self.assigned);
        assigned.clear();
        let mut missing = false;
        {
            let font = self.main().faces[style.slot()].swash();
            let charmap = font.as_ref().map(FontRef::charmap);
            for ch in chars {
                assigned.push(if *ch == ' ' || ch.is_control() {
                    NEUTRAL
                } else if charmap.as_ref().is_none_or(|map| map.map(*ch) != 0) {
                    0
                } else {
                    missing = true;
                    MISSING
                });
            }
        }
        if missing {
            for (at, ch) in chars.iter().enumerate() {
                if assigned[at] == MISSING {
                    assigned[at] = self.fallback_for(*ch, style) as u8;
                }
            }
        }
        let mut last = 0;
        let mut other = false;
        for font in &mut assigned {
            if *font == NEUTRAL {
                *font = last;
            }
            last = *font;
            other |= last != 0;
        }
        self.assigned = assigned;
        other
    }

    /// The position of the first font after the main one that has a glyph for `ch`, or 0
    /// if there is none.
    fn fallback_for(&mut self, ch: char, style: FaceStyle) -> usize {
        if self.unavailable.contains(&ch) {
            return 0;
        }
        for at in 1..self.sets.len() {
            if self.open_slot(at) && self.set_has(at, style, ch) {
                return at;
            }
        }
        match self.system_fallback(ch) {
            Some(at) => at,
            None => {
                self.unavailable.insert(ch);
                0
            }
        }
    }

    fn set_has(&self, at: usize, style: FaceStyle, ch: char) -> bool {
        match &self.sets[at] {
            Slot::Open(set) => set.has_glyph(style, ch),
            Slot::System(font) => font.glyph(ch) != 0,
            _ => false,
        }
    }

    /// Maps a pending fallback family, and says whether the font at `at` is open.
    fn open_slot(&mut self, at: usize) -> bool {
        let weights = self.weights;
        if let Slot::Pending(places) = &self.sets[at] {
            let mut files: Vec<(PathBuf, Arc<Mmap>)> = Vec::new();
            let mut faces = Vec::with_capacity(places.len());
            for (path, index) in places {
                let data = match files.iter().find(|(other, _)| other == path) {
                    Some((_, data)) => Some(Arc::clone(data)),
                    None => map_file(path).inspect(|data| {
                        files.push((path.clone(), Arc::clone(data)));
                    }),
                };
                faces.extend(data.map(|data| Face {
                    data,
                    index: *index,
                    path: path.clone(),
                }));
            }
            self.sets[at] = match FontSet::new(faces, weights) {
                Some(set) => {
                    tracing::info!(font = %set.faces[0].path.display(), "fallback font opened");
                    Slot::Open(Box::new(set))
                }
                None => Slot::Gone,
            };
        }
        matches!(self.sets[at], Slot::Open(_) | Slot::System(_))
    }

    /// Asks the system for a font that has `ch` and returns its position.
    fn system_fallback(&mut self, ch: char) -> Option<usize> {
        if self.sets.len() >= usize::from(u8::MAX - 1) {
            return None;
        }
        let name = self.main().faces[0]
            .swash()
            .and_then(|font| postscript_name(&font));
        let font =
            system::SystemFont::for_char(name.as_deref().unwrap_or("Menlo"), ch, self.size_px)?;
        // The system can give a font already in use, for another char.
        if let Some(at) = self
            .sets
            .iter()
            .position(|slot| matches!(slot, Slot::System(other) if other.name() == font.name()))
        {
            return Some(at);
        }
        // Not the character: it comes from what the terminal shows (H12.4 R9).
        tracing::info!(font = font.name(), "system fallback font in use");
        self.sets.push(Slot::System(font));
        Some(self.sets.len() - 1)
    }

    /// Shapes `chars` in a font the system gave: each char is its own glyph, and a wide
    /// one shares it with the next cell. These fonts take no features, so there are no
    /// ligatures.
    fn shape_system(&mut self, set: usize, chars: &[char], wide: &[usize], out: &mut [CellGlyphs]) {
        let Some(Slot::System(font)) = self.sets.get(set) else {
            return;
        };
        let width = i64::from(self.metrics.width);
        let id = set as u8;
        let color = font.is_color();
        for (cell, ch) in chars.iter().enumerate() {
            let glyph = font.glyph(*ch);
            let Some((left, ink)) = font.ink(glyph).filter(|_| glyph != 0) else {
                continue;
            };
            let right = left.round() as i64 + ink.round().max(1.0) as i64;
            let wide_cell = wide.binary_search(&cell).is_ok();
            if color {
                // A glyph in color is a picture scaled to fit the cells of its char: the
                // two of a wide one, or one.
                let cells = if wide_cell && cell + 1 < chars.len() {
                    2
                } else {
                    1
                };
                if cells == 2 {
                    self.groups.push((cell, cell + 1));
                }
                for step in 0..cells {
                    out[cell + step].push(Part {
                        glyph,
                        dx: -(step as i8),
                        font: id,
                        span: cells as u8,
                    });
                }
                continue;
            }
            if !wide_cell {
                out[cell].push(Part {
                    glyph,
                    dx: 0,
                    font: id,
                    span: 0,
                });
                if may_overflow(chars, cell) && right > width {
                    out[cell + 1].push(Part {
                        glyph,
                        dx: -1,
                        font: id,
                        span: 0,
                    });
                }
                continue;
            }
            let last = (right - 1)
                .div_euclid(width)
                .clamp(0, 1.min((chars.len() - 1 - cell) as i64));
            self.groups.push((cell, cell + last as usize));
            for step in 0..=last {
                // `dx` is where the glyph's own cell is, seen from the cell it is drawn in.
                out[cell + step as usize].push(Part {
                    glyph,
                    dx: -(step as i8),
                    font: id,
                    span: 0,
                });
            }
        }
    }

    /// Shapes again the groups of cells that cover a cell of `breaks`, with the features
    /// that join characters turned off; the rest of `chars` is shaped as it was.
    fn break_groups(
        &mut self,
        set: usize,
        chars: &[char],
        style: FaceStyle,
        hints: ShapeHints<'_>,
        features: &[harfrust::Feature],
        out: &mut [CellGlyphs],
    ) {
        let breaks = hints.breaks;
        let mut ranges: Vec<(usize, usize)> = self
            .groups
            .iter()
            .copied()
            .filter(|(first, last)| {
                breaks.iter().any(|cell| (*first..=*last).contains(cell))
                    || hints
                        .edges
                        .iter()
                        .any(|edge| (*first + 1..=*last).contains(edge))
            })
            .collect();
        if ranges.is_empty() {
            return;
        }
        ranges.sort_unstable();
        let mut merged: Vec<(usize, usize)> = Vec::new();
        for (first, last) in ranges {
            match merged.last_mut() {
                Some((_, end)) if first <= *end + 1 => *end = (*end).max(last),
                _ => merged.push((first, last)),
            }
        }
        let plain = joining_features_off(features);
        let mut segment = Vec::new();
        let mut wide = Vec::new();
        let mut done = 0;
        for (first, last) in merged {
            for (start, end, with) in [(done, first, features), (first, last + 1, &plain[..])] {
                if start < end {
                    wide.clear();
                    wide.extend(
                        hints
                            .wide
                            .iter()
                            .filter(|cell| (start..end).contains(cell))
                            .map(|cell| cell - start),
                    );
                    self.shape_with(set, &chars[start..end], style, with, &wide, &mut segment);
                    out[start..end].copy_from_slice(&segment);
                }
            }
            done = last + 1;
        }
        if done < chars.len() {
            wide.clear();
            wide.extend(
                hints
                    .wide
                    .iter()
                    .filter(|cell| **cell >= done)
                    .map(|cell| cell - done),
            );
            self.shape_with(set, &chars[done..], style, features, &wide, &mut segment);
            out[done..].copy_from_slice(&segment);
        }
    }

    /// Shapes `chars` with `features`, and notes in `groups` the cells of each substituted
    /// glyph.
    fn shape_with(
        &mut self,
        set: usize,
        chars: &[char],
        style: FaceStyle,
        features: &[harfrust::Feature],
        wide: &[usize],
        out: &mut Vec<CellGlyphs>,
    ) {
        self.groups.clear();
        out.clear();
        out.resize(chars.len(), CellGlyphs::default());
        if chars.is_empty() {
            return;
        }
        let slot = style.slot();
        if matches!(self.sets.get(set), Some(Slot::System(_))) {
            self.shape_system(set, chars, wide, out);
            return;
        }
        let Some(Slot::Open(fontset)) = self.sets.get_mut(set) else {
            return;
        };
        fontset.prepare_shaping(slot);
        let Some(hb_font) = &fontset.shaping[slot] else {
            return;
        };
        let font = set as u8;
        let shaper = ShaperFont::new(hb_font);
        let upem = f32::from(hb_font.units_per_em().max(1));
        let ratio = self.size_px / upem;

        self.buffer.clear();
        for (index, ch) in chars.iter().enumerate() {
            let ch = if *ch == '\0' { ' ' } else { *ch };
            self.buffer.push(u32::from(ch), index as u32);
        }
        self.buffer.set_direction(Direction::LeftToRight);
        self.buffer.guess_segment_properties();
        self.buffer.set_direction(Direction::LeftToRight);
        let options = harfrust::ShapeOptions::new().features(features);
        if harfrust::shape(&shaper, &mut self.buffer, options).is_err() {
            return;
        }

        let width = self.metrics.width as i64;
        let infos = self.buffer.glyph_infos();
        for (at, info) in infos.iter().enumerate() {
            let cell = info.cluster as usize;
            if cell >= chars.len() {
                continue;
            }
            let Ok(glyph) = u16::try_from(info.glyph_id) else {
                continue;
            };
            let next = infos[at + 1..]
                .iter()
                .map(|next| next.cluster as usize)
                .find(|next| *next != cell)
                .unwrap_or(chars.len());
            let plain = next == cell + 1
                && Some(info.glyph_id)
                    == shaper
                        .nominal_glyph(u32::from(chars[cell]))
                        .map(|g| g.to_u32());
            let extents = shaper.glyph_extents(harfrust::GlyphId::new(info.glyph_id));
            let Some(extents) = extents.filter(|e| e.width != 0 && e.height != 0) else {
                continue;
            };
            // The ink in pixels from the origin of the glyph's own cell.
            let left = (extents.x_bearing as f32 * ratio).round() as i64;
            let right = left + (extents.width as f32 * ratio).round().max(1.0) as i64;
            let wide_cell = wide.binary_search(&cell).is_ok();
            if plain && !wide_cell {
                out[cell].push(Part {
                    glyph,
                    dx: 0,
                    font,
                    span: 0,
                });
                if may_overflow(chars, cell) && right > width {
                    out[cell + 1].push(Part {
                        glyph,
                        dx: -1,
                        font,
                        span: 0,
                    });
                }
                continue;
            }
            let (first, last) = if wide_cell {
                // A wide character owns its cell and the next one, and nothing else.
                (
                    0,
                    ((right - 1).div_euclid(width))
                        .clamp(0, 1.min((chars.len() - 1 - cell) as i64)),
                )
            } else {
                (
                    (left.div_euclid(width)).max(-(cell as i64)),
                    ((right - 1).div_euclid(width)).min((chars.len() - 1 - cell) as i64),
                )
            };
            // The group: the chars the glyph stands for and the cells its ink reaches.
            let reached = |step: i64| (cell as i64 + step) as usize;
            self.groups
                .push((reached(first.min(0)), reached(last).max(next - 1)));
            for step in first..=last {
                let target = cell as i64 + step;
                // `dx` is where the glyph's own cell is, seen from the target cell.
                if let Ok(dx) = i8::try_from(-step) {
                    out[target as usize].push(Part {
                        glyph,
                        dx,
                        font,
                        span: 0,
                    });
                }
            }
        }
    }
}

/// Whether the ink of the glyph of `chars[cell]` may go on over the cell after it: the
/// char is of the private use areas, where the icons of the Nerd Fonts are, which are
/// often wider than a cell, and the next cell is empty. Letters never overflow.
fn may_overflow(chars: &[char], cell: usize) -> bool {
    matches!(
        chars[cell],
        '\u{e000}'..='\u{f8ff}' | '\u{f0000}'..='\u{ffffd}' | '\u{100000}'..='\u{10fffd}'
    ) && chars.get(cell + 1) == Some(&' ')
}

/// `features` with the ones that join characters off: what the user turned on goes to 0,
/// and the standard ones (`liga`, `calt`, `clig`, `rlig`) too.
fn joining_features_off(features: &[harfrust::Feature]) -> Vec<harfrust::Feature> {
    let mut off: Vec<harfrust::Feature> = features
        .iter()
        .map(|feature| harfrust::Feature::new(feature.tag, 0, ..))
        .collect();
    for tag in [b"liga", b"calt", b"clig", b"rlig"] {
        off.push(harfrust::Feature::new(Tag::new(tag), 0, ..));
    }
    off
}

fn shaping_features(features: &[Feature]) -> Vec<harfrust::Feature> {
    features
        .iter()
        .map(|feature| {
            harfrust::Feature::new(Tag::new(&feature.tag), u32::from(feature.enabled), ..)
        })
        .collect()
}

fn map_file(path: &Path) -> Option<Arc<Mmap>> {
    let file = File::open(path).ok()?;
    // SAFETY: system font files are read-only and are not modified while Bamboo runs.
    unsafe { Mmap::map(&file) }.ok().map(Arc::new)
}

fn size_px(size_pt: f32, scale_factor: f64) -> f32 {
    size_pt * scale_factor as f32
}

/// A family name reduced for comparing: lowercase letters and digits only.
fn normalize(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// The family names of a face: the typographic one and the legacy one.
fn family_names(font: &FontRef) -> Vec<String> {
    use swash::StringId;
    font.localized_strings()
        .filter(|s| matches!(s.id(), StringId::Family | StringId::TypographicFamily))
        .map(|s| normalize(&s.to_string()))
        .collect()
}

fn is_font_file(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        matches!(
            e.to_ascii_lowercase().as_str(),
            "ttf" | "otf" | "ttc" | "otc"
        )
    })
}

fn collect_font_files(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = entries.filter_map(Result::ok).map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            if depth > 0 {
                collect_font_files(&path, depth - 1, out);
            }
        } else if is_font_file(&path) {
            out.push(path);
        }
    }
}

/// Finds the four faces of `family` among the font files of the system and the user.
///
/// Files whose name looks like the family are read first, which avoids opening every
/// font on the machine; if none of them has the family, every file is read.
fn find_family(family: &str) -> Option<Vec<Face>> {
    let wanted = normalize(family);
    if wanted.is_empty() {
        return None;
    }
    let mut files = Vec::new();
    for dir in &font_dirs() {
        collect_font_files(dir, SEARCH_DEPTH, &mut files);
    }
    let (likely, others): (Vec<_>, Vec<_>) = files.into_iter().partition(|path| {
        path.file_stem()
            .and_then(|s| s.to_str())
            .is_some_and(|stem| normalize(stem).contains(&wanted))
    });
    [likely, others]
        .iter()
        .find_map(|files| faces_of_family(&wanted, files))
}

fn faces_of_family(wanted: &str, files: &[PathBuf]) -> Option<Vec<Face>> {
    let mut found = Vec::new();
    for path in files {
        let Some(data) = map_file(path) else {
            continue;
        };
        for index in 0.. {
            let Some(font) = FontRef::from_index(&data, index) else {
                break;
            };
            if family_names(&font).iter().any(|name| name == wanted) {
                found.push(Face {
                    data: Arc::clone(&data),
                    index,
                    path: path.clone(),
                });
            }
        }
    }
    (!found.is_empty()).then_some(found)
}

/// The PostScript name of a face, which the system knows it by.
fn postscript_name(font: &FontRef) -> Option<String> {
    font.localized_strings()
        .find(|s| matches!(s.id(), swash::StringId::PostScript))
        .map(|s| s.to_string())
}

/// The family names of every font of the system and the user, as they are written, sorted
/// and without repeating. Fonts whose name starts with a dot are the system's own and
/// are left out.
pub fn list_families() -> Vec<String> {
    use swash::StringId;
    let mut files = Vec::new();
    for dir in font_dirs() {
        collect_font_files(&dir, SEARCH_DEPTH, &mut files);
    }
    let mut names = std::collections::BTreeSet::new();
    for path in files {
        let Some(data) = map_file(&path) else {
            continue;
        };
        for index in 0.. {
            let Some(font) = FontRef::from_index(&data, index) else {
                break;
            };
            let named = |id: StringId| {
                font.localized_strings()
                    .filter(|s| s.id() == id)
                    .map(|s| s.to_string())
                    .find(|name| !name.is_empty())
            };
            if let Some(name) =
                named(StringId::TypographicFamily).or_else(|| named(StringId::Family))
                && !name.starts_with('.')
            {
                names.insert(name);
            }
        }
    }
    names.into_iter().collect()
}

fn font_dirs() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = FONT_DIRS.iter().map(PathBuf::from).collect();
    if let Some(home) = std::env::var_os("HOME") {
        dirs.push(Path::new(&home).join("Library/Fonts"));
    }
    dirs
}

/// The cell of `natural` with `adjust` applied, and how far the glyphs move right.
fn adjusted(natural: CellMetrics, adjust: Adjust, scale_factor: f64) -> (CellMetrics, i64) {
    let height = (natural.height as f32 * adjust.line_height)
        .round()
        .max(1.0) as i64;
    let extra = (f64::from(adjust.letter_spacing_pt) * scale_factor).round() as i64;
    let width = (i64::from(natural.width) + extra).max(1);
    let shift = (height - i64::from(natural.height)) as f64 / 2.0;
    let baseline = (i64::from(natural.baseline) + shift.round() as i64).clamp(0, height);
    let metrics = CellMetrics {
        width: width as u32,
        height: height as u32,
        baseline: baseline as u32,
    };
    // Half of what the cell really gained or lost, so the text stays centered even when
    // the minimum width of one pixel cut the change short.
    let offset = ((width - i64::from(natural.width)) as f64 / 2.0).round() as i64;
    (metrics, offset)
}

/// The cell of `font` at `size_px`, with its `wght` axis at `wght` if it has one.
fn cell_metrics(font: &FontRef, wght: Option<f32>, size_px: f32) -> CellMetrics {
    let tag = swash::tag_from_bytes(b"wght");
    let coords: Vec<swash::NormalizedCoord> = font
        .variations()
        .map(|axis| match wght {
            Some(value) if axis.tag() == tag => axis.normalize(value),
            _ => 0,
        })
        .collect();
    let metrics = font.metrics(&coords).scale(size_px);
    // A digit: in a monospace font every glyph is as wide, and in a proportional one the
    // digits are the width of an average letter (and of each other).
    let charmap = font.charmap();
    let reference = match charmap.map('0') {
        0 => charmap.map('M'),
        glyph => glyph,
    };
    let advance = font
        .glyph_metrics(&coords)
        .scale(size_px)
        .advance_width(reference);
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
    fn the_default_adjustment_leaves_the_cell_as_the_font_gives_it() {
        let mut font = font(2.0);
        let natural = font.cell_metrics();
        let ink = glyph(&mut font, 'g');
        font.set_metrics(1.0, 0.0);
        assert_eq!(font.cell_metrics(), natural);
        assert_eq!(glyph(&mut font, 'g'), ink);
    }

    #[test]
    fn line_height_scales_the_cell_and_moves_the_baseline_half_of_the_difference() {
        let mut font = font(2.0);
        let natural = font.cell_metrics();
        font.set_metrics(1.5, 0.0);
        let tall = font.cell_metrics();
        assert_eq!(tall.width, natural.width);
        assert_eq!(tall.height, (natural.height as f32 * 1.5).round() as u32);
        let shift = (f64::from(tall.height - natural.height) / 2.0).round() as u32;
        assert_eq!(tall.baseline, natural.baseline + shift);
        // The same glyph, lower by the shift.
        font.set_metrics(1.0, 0.0);
        let before = glyph(&mut font, 'H');
        font.set_metrics(1.5, 0.0);
        let after = glyph(&mut font, 'H');
        let width = natural.width as usize;
        let rows = |bitmap: &[u8]| inked_rows(&font, bitmap);
        assert_eq!(
            rows(&after).first().copied(),
            rows(&before).first().map(|row| row + shift as usize)
        );
        assert_eq!(after.len(), width * tall.height as usize);
        // Shorter lines keep the baseline inside the cell.
        font.set_metrics(0.5, 0.0);
        let short = font.cell_metrics();
        assert_eq!(short.height, (natural.height as f32 * 0.5).round() as u32);
        assert!(short.baseline <= short.height);
    }

    #[test]
    fn letter_spacing_widens_the_cell_and_centers_the_glyph() {
        let mut font = font(2.0);
        let natural = font.cell_metrics();
        let before = glyph(&mut font, 'l');
        font.set_metrics(1.0, 2.0);
        // 2 points on a display of scale 2 are 4 pixels.
        assert_eq!(font.cell_metrics().width, natural.width + 4);
        assert_eq!(font.cell_metrics().height, natural.height);
        let after = glyph(&mut font, 'l');
        let (old, new) = (natural.width as usize, natural.width as usize + 4);
        let columns = |bitmap: &[u8], width: usize| -> Vec<usize> {
            (0..width)
                .filter(|col| bitmap.chunks(width).any(|row| row[*col] > 0))
                .collect()
        };
        let moved: Vec<usize> = columns(&before, old).iter().map(|col| col + 2).collect();
        assert_eq!(columns(&after, new), moved);
        // A negative spacing narrows the cell, but never below one pixel.
        font.set_metrics(1.0, -2.0);
        assert_eq!(font.cell_metrics().width, natural.width - 4);
        font.set_metrics(1.0, -1000.0);
        assert_eq!(font.cell_metrics().width, 1);
    }

    #[test]
    fn the_adjustment_survives_a_change_of_size() {
        let mut font = font(1.0);
        font.set_metrics(2.0, 3.0);
        font.set_size(14.0, 2.0);
        let mut plain = super::Font::load(14.0, 2.0).unwrap();
        let natural = plain.cell_metrics();
        plain.set_metrics(2.0, 3.0);
        assert_eq!(font.cell_metrics(), plain.cell_metrics());
        assert_eq!(font.cell_metrics().width, natural.width + 6);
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

    /// JetBrains Mono Regular (SIL OFL 1.1, see `tests/fonts/OFL.txt`), which has ligatures.
    const LIGATURE_FONT: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/fonts/JetBrainsMono-Regular.ttf"
    );

    fn ligature_font() -> Font {
        Font::load_file(Path::new(LIGATURE_FONT), 14.0, 2.0).expect("the test font loads")
    }

    fn shaped(font: &mut Font, text: &str) -> Vec<CellGlyphs> {
        shaped_breaking(font, text, &[])
    }

    fn shaped_breaking(font: &mut Font, text: &str, breaks: &[usize]) -> Vec<CellGlyphs> {
        let chars: Vec<char> = text.chars().collect();
        let mut out = Vec::new();
        let hints = ShapeHints {
            breaks,
            ..ShapeHints::default()
        };
        font.shape(&chars, FaceStyle::REGULAR, hints, &mut out);
        out
    }

    fn off(tags: &[&[u8; 4]]) -> Vec<Feature> {
        tags.iter()
            .map(|tag| Feature {
                tag: **tag,
                enabled: false,
            })
            .collect()
    }

    #[test]
    fn a_family_is_found_by_name_ignoring_case_and_spaces() {
        assert!(Font::load_family("menlo", 14.0, 1.0).is_some());
        assert!(Font::load_family("  MENLO ", 14.0, 1.0).is_some());
        assert!(Font::load_family("No Such Family", 14.0, 1.0).is_none());
        assert!(Font::load_family("", 14.0, 1.0).is_none());
    }

    #[test]
    fn a_family_has_its_own_bold_and_italic_faces() {
        let font = Font::load_family("Menlo", 14.0, 1.0).unwrap();
        for bold in [false, true] {
            for italic in [false, true] {
                assert!(font.has_face(FaceStyle { bold, italic }));
            }
        }
    }

    // --- weights (H5.5) ---

    const SF_MONO: &str = "/System/Library/Fonts/SFNSMono.ttf";

    /// The variable system font, or `None` (the test is skipped) when it is not there.
    fn variable_font() -> Option<Font> {
        let font = Font::load_file(Path::new(SF_MONO), 14.0, 2.0);
        if font.is_none() {
            eprintln!("skipping: no variable system font");
        }
        font
    }

    fn weights(normal: u16, bold: u16) -> Weights {
        Weights { normal, bold }
    }

    fn draw(font: &mut Font, ch: char, style: FaceStyle) -> Vec<u8> {
        let mut out = Vec::new();
        font.rasterize(ch, style, &mut out);
        out
    }

    #[test]
    fn the_default_weights_draw_a_static_font_as_before() {
        let mut font = Font::load_family("Menlo", 14.0, 2.0).unwrap();
        let regular = draw(&mut font, 'g', FaceStyle::REGULAR);
        let bold = draw(&mut font, 'g', BOLD);
        assert!(ink(&bold) > ink(&regular));
        assert!(!font.set_weights(Weights::DEFAULT), "the cell stays");
        assert_eq!(draw(&mut font, 'g', FaceStyle::REGULAR), regular);
        assert_eq!(draw(&mut font, 'g', BOLD), bold);
    }

    #[test]
    fn a_static_font_uses_the_face_closest_to_the_weight() {
        let mut font = Font::load_family("Menlo", 14.0, 2.0).unwrap();
        let regular = draw(&mut font, 'g', FaceStyle::REGULAR);
        let bold = draw(&mut font, 'g', BOLD);
        // Bold as regular: no heavier face is used.
        font.set_weights(weights(400, 400));
        assert_eq!(draw(&mut font, 'g', BOLD), regular);
        assert!(!font.has_face(BOLD));
        // 600 is closer to bold (700) than to regular (400).
        font.set_weights(weights(600, 700));
        assert_eq!(draw(&mut font, 'g', FaceStyle::REGULAR), bold);
        // 500 is closer to regular (400) than to bold; 550 is the middle, and a tie goes heavier.
        font.set_weights(weights(500, 700));
        assert_eq!(draw(&mut font, 'g', FaceStyle::REGULAR), regular);
        font.set_weights(weights(550, 700));
        assert_eq!(draw(&mut font, 'g', FaceStyle::REGULAR), bold);
        // Light is not in the family: the lightest face is used.
        font.set_weights(weights(100, 100));
        assert_eq!(draw(&mut font, 'g', FaceStyle::REGULAR), regular);
        // Italic follows the same weights.
        font.set_weights(weights(400, 700));
        assert!(font.has_face(ITALIC));
    }

    #[test]
    fn a_variable_font_is_drawn_at_the_weight_asked() {
        let Some(mut font) = variable_font() else {
            return;
        };
        font.set_weights(weights(300, 700));
        let light = draw(&mut font, 'l', FaceStyle::REGULAR);
        let heavy = draw(&mut font, 'l', BOLD);
        assert!(ink(&heavy) > ink(&light));
        // Bold at the weight of normal text is the normal text.
        font.set_weights(weights(300, 300));
        assert_eq!(draw(&mut font, 'l', BOLD), light);
        // A weight out of the range of the axis is the nearest end of it.
        font.set_weights(weights(1, 1000));
        let thinnest = draw(&mut font, 'l', FaceStyle::REGULAR);
        let heaviest = draw(&mut font, 'l', BOLD);
        font.set_weights(weights(2, 999));
        assert_eq!(draw(&mut font, 'l', FaceStyle::REGULAR), thinnest);
        assert_eq!(draw(&mut font, 'l', BOLD), heaviest);
        assert!(ink(&heaviest) > ink(&thinnest));
        assert!(
            font.has_face(BOLD),
            "bold differs from normal by its weight"
        );
    }

    #[test]
    fn the_cell_does_not_depend_on_the_weight() {
        let Some(mut font) = variable_font() else {
            return;
        };
        font.set_weights(weights(300, 700));
        let light = font.cell_metrics();
        assert!(!font.set_weights(weights(700, 700)));
        assert_eq!(font.cell_metrics(), light);
        let mut menlo = Font::load_family("Menlo", 14.0, 2.0).unwrap();
        let regular = menlo.cell_metrics();
        assert!(!menlo.set_weights(weights(700, 700)));
        assert_eq!(menlo.cell_metrics(), regular);
    }

    #[test]
    fn a_fallback_family_takes_the_weights_when_it_is_opened() {
        let families = ["Menlo".to_string(), "SF NS Mono".to_string()];
        let (mut font, missing) = Font::load_families(&families, 14.0, 2.0).unwrap();
        if !missing.is_empty() {
            eprintln!("skipping: no variable system family");
            return;
        }
        assert!(matches!(font.sets[1], Slot::Pending(_)));
        font.set_weights(weights(300, 900));
        assert!(font.open_slot(1));
        let Slot::Open(set) = &font.sets[1] else {
            panic!("the family is open");
        };
        assert_eq!(set.wght[0], Some(300.0));
        assert!(set.wght[1].unwrap() > 300.0);
        // Changing them later reaches the open family too.
        font.set_weights(weights(400, 700));
        let Slot::Open(set) = &font.sets[1] else {
            panic!("the family is open");
        };
        assert_eq!((set.wght[0], set.wght[1]), (Some(400.0), Some(700.0)));
    }

    #[test]
    fn without_ligatures_shaping_is_one_plain_glyph_per_cell() {
        let mut font = font(1.0);
        let text = "a -> == x";
        let cells = shaped(&mut font, text);
        assert_eq!(cells.len(), text.chars().count());
        for (ch, cell) in text.chars().zip(&cells) {
            assert!(!cell.is_spanning(), "{ch:?}");
            assert_eq!(cell.is_blank(), ch == ' ', "{ch:?}");
        }
    }

    #[test]
    fn a_plain_cell_draws_what_rasterize_draws() {
        let mut font = font(1.0);
        let cells = shaped(&mut font, "Hg~");
        for (ch, cell) in "Hg~".chars().zip(&cells) {
            let (mut shaped_bitmap, mut direct) = (Vec::new(), Vec::new());
            font.rasterize_cell(cell, FaceStyle::REGULAR, &mut shaped_bitmap);
            font.rasterize(ch, FaceStyle::REGULAR, &mut direct);
            assert_eq!(shaped_bitmap, direct, "{ch:?}");
        }
    }

    #[test]
    fn shaping_nothing_gives_nothing() {
        let mut font = font(1.0);
        assert!(shaped(&mut font, "").is_empty());
    }

    #[test]
    fn arrows_and_comparisons_reach_every_cell_they_cover() {
        let mut font = ligature_font();
        for text in ["->", "=>", "!=", "===", ">=", "<=", "|>", "<!--"] {
            let cells = shaped(&mut font, text);
            assert_eq!(cells.len(), text.len(), "{text}");
            assert!(
                cells.iter().all(|cell| !cell.is_blank()),
                "{text}: every cell has ink: {cells:?}"
            );
            assert!(cells.iter().any(CellGlyphs::is_spanning), "{text}");
            // One glyph drawn over all the cells, not one per character.
            let glyphs: std::collections::HashSet<_> = cells
                .iter()
                .flat_map(|c| c.parts())
                .map(|p| p.glyph)
                .collect();
            assert_eq!(glyphs.len(), 1, "{text}: {cells:?}");
        }
    }

    #[test]
    fn turning_the_features_off_gives_plain_cells() {
        let mut font = ligature_font();
        assert!(shaped(&mut font, "->").iter().any(CellGlyphs::is_spanning));
        font.set_features(&off(&[b"liga", b"calt"]));
        assert!(shaped(&mut font, "-> ===").iter().all(|c| !c.is_spanning()));
        font.set_features(&DEFAULT_FEATURES);
        assert!(shaped(&mut font, "->").iter().any(CellGlyphs::is_spanning));
    }

    #[test]
    fn a_ligature_is_the_same_wherever_it_appears() {
        let mut font = ligature_font();
        let first = shaped(&mut font, "->x");
        let later = shaped(&mut font, "ab ->");
        assert_eq!(first[0], later[3]);
        assert_eq!(first[1], later[4]);
    }

    #[test]
    fn the_cells_of_a_ligature_draw_one_glyph_across_them() {
        let mut font = ligature_font();
        let cells = shaped(&mut font, "===");
        let width = font.cell_metrics().width as usize;
        let mut bitmaps = Vec::new();
        for cell in &cells {
            let mut bitmap = Vec::new();
            font.rasterize_cell(cell, FaceStyle::REGULAR, &mut bitmap);
            assert_eq!(bitmap.len(), width * font.cell_metrics().height as usize);
            assert!(bitmap.iter().any(|&b| b > 0));
            bitmaps.push(bitmap);
        }
        // The middle of `===` is the same bar in every row it crosses.
        assert_eq!(bitmaps[0].len(), bitmaps[1].len());
    }

    #[test]
    fn a_missing_glyph_does_not_break_shaping() {
        let mut font = font(1.0);
        let cells = shaped(&mut font, "a\u{1F600}b");
        assert_eq!(cells.len(), 3);
        assert!(!cells[0].is_blank() && !cells[2].is_blank());
    }

    #[test]
    fn a_break_on_any_cell_of_a_ligature_draws_all_its_cells_apart() {
        let mut font = ligature_font();
        let text = "a -> b";
        let whole = shaped(&mut font, text);
        font.set_features(&off(&[b"liga", b"calt"]));
        let apart = shaped(&mut font, text);
        font.set_features(&DEFAULT_FEATURES);
        for cell in [2, 3] {
            let broken = shaped_breaking(&mut font, text, &[cell]);
            assert_eq!(&broken[2..4], &apart[2..4], "break at {cell}");
            // Outside the group nothing changes.
            assert_eq!(&broken[..2], &whole[..2], "break at {cell}");
            assert_eq!(&broken[4..], &whole[4..], "break at {cell}");
        }
        assert_ne!(&whole[2..4], &apart[2..4]);
    }

    #[test]
    fn a_break_only_reaches_the_ligature_it_is_on() {
        let mut font = ligature_font();
        let text = "-> <!-- ===";
        let whole = shaped(&mut font, text);
        let broken = shaped_breaking(&mut font, text, &[4]);
        // `<!--` is the cells 3 to 6: they change, the others do not.
        for (cell, (a, b)) in whole.iter().zip(&broken).enumerate() {
            assert_eq!(a == b, !(3..=6).contains(&cell), "cell {cell}");
        }
        assert!(broken[3..=6].iter().all(|cell| !cell.is_spanning()));
    }

    #[test]
    fn a_break_on_a_plain_cell_or_outside_the_text_changes_nothing() {
        let mut font = ligature_font();
        let text = "ab -> cd";
        let whole = shaped(&mut font, text);
        assert_eq!(shaped_breaking(&mut font, text, &[0, 1, 2, 5, 7]), whole);
        assert_eq!(shaped_breaking(&mut font, text, &[99]), whole);
        assert_eq!(shaped_breaking(&mut font, text, &[]), whole);
    }

    #[test]
    fn two_breaks_in_two_ligatures_break_both() {
        let mut font = ligature_font();
        let text = "-> =>";
        let broken = shaped_breaking(&mut font, text, &[0, 3]);
        assert!(broken.iter().all(|cell| !cell.is_spanning()));
    }

    fn shaped_with_edges(font: &mut Font, text: &str, edges: &[usize]) -> Vec<CellGlyphs> {
        let chars: Vec<char> = text.chars().collect();
        let mut out = Vec::new();
        let hints = ShapeHints {
            edges,
            ..ShapeHints::default()
        };
        font.shape(&chars, FaceStyle::REGULAR, hints, &mut out);
        out
    }

    #[test]
    fn an_edge_inside_a_ligature_breaks_it_and_one_outside_does_not() {
        let mut font = ligature_font();
        let text = "a -> b";
        let whole = shaped(&mut font, text);
        assert!(whole.iter().any(|cell| cell.is_spanning()));
        // The edge is on the left of cell 3: between `-` and `>`.
        let inside = shaped_with_edges(&mut font, text, &[3]);
        assert!(inside.iter().all(|cell| !cell.is_spanning()));
        assert_eq!(inside, shaped_breaking(&mut font, text, &[2]));
        // Edges before the ligature, after it and with none leave it whole.
        for edges in [&[][..], &[2], &[4], &[1], &[5]] {
            assert_eq!(
                shaped_with_edges(&mut font, text, edges),
                whole,
                "{edges:?}"
            );
        }
    }

    #[test]
    fn a_break_without_ligatures_changes_nothing() {
        let mut font = font(1.0);
        let text = "a -> == x";
        let plain = shaped(&mut font, text);
        assert_eq!(shaped_breaking(&mut font, text, &[2, 3, 6]), plain);
    }

    #[test]
    fn breaking_does_not_change_the_features_for_later_shaping() {
        let mut font = ligature_font();
        let whole = shaped(&mut font, "->");
        let _ = shaped_breaking(&mut font, "->", &[0]);
        assert_eq!(shaped(&mut font, "->"), whole);
    }

    /// A system font that has CJK, or `None` (the test is skipped) when it is missing.
    fn cjk_font() -> Option<Font> {
        let font = Font::load_file(Path::new("/Library/Fonts/Arial Unicode.ttf"), 14.0, 2.0);
        if font.is_none() {
            eprintln!("skipped: Arial Unicode is not installed");
        }
        font
    }

    fn shaped_wide(font: &mut Font, text: &str, wide: &[usize]) -> Vec<CellGlyphs> {
        let chars: Vec<char> = text.chars().collect();
        let mut out = Vec::new();
        let hints = ShapeHints {
            wide,
            ..ShapeHints::default()
        };
        font.shape(&chars, FaceStyle::REGULAR, hints, &mut out);
        out
    }

    #[test]
    fn a_wide_character_shares_its_glyph_between_its_two_cells() {
        let Some(mut font) = cjk_font() else { return };
        let cells = shaped_wide(&mut font, "漢 x", &[0]);
        let glyph = cells[0].parts()[0].glyph;
        assert_eq!(
            cells[0].parts(),
            [Part {
                glyph,
                dx: 0,
                font: 0,
                span: 0,
            }]
        );
        assert_eq!(
            cells[1].parts(),
            [Part {
                glyph,
                dx: -1,
                font: 0,
                span: 0,
            }]
        );
        assert!(cells[2].parts().iter().all(|p| p.glyph != glyph));
        // Without the hint the glyph is cut at its own cell.
        let cut = shaped_wide(&mut font, "漢 x", &[]);
        assert_eq!(
            cut[0].parts(),
            [Part {
                glyph,
                dx: 0,
                font: 0,
                span: 0,
            }]
        );
        assert!(cut[1].is_blank());
    }

    #[test]
    fn the_two_halves_of_a_wide_glyph_draw_all_of_its_ink() {
        let Some(mut font) = cjk_font() else { return };
        let cells = shaped_wide(&mut font, "漢 ", &[0]);
        let cut = shaped_wide(&mut font, "漢 ", &[]);
        let ink = |font: &mut Font, cell: &CellGlyphs| {
            let mut bitmap = Vec::new();
            font.rasterize_cell(cell, FaceStyle::REGULAR, &mut bitmap);
            bitmap.iter().map(|&b| u64::from(b)).sum::<u64>()
        };
        let (left, right) = (ink(&mut font, &cells[0]), ink(&mut font, &cells[1]));
        assert!(right > 0, "the right half has ink");
        assert!(
            left + right > ink(&mut font, &cut[0]),
            "more than one cell of ink"
        );
    }

    #[test]
    fn a_wide_hint_on_a_narrow_glyph_changes_nothing() {
        let mut font = font(1.0);
        let plain = shaped_wide(&mut font, "ab", &[]);
        assert_eq!(shaped_wide(&mut font, "ab", &[0]), plain);
    }

    #[test]
    fn wide_cells_after_a_break_keep_their_pair() {
        let Some(mut font) = cjk_font() else { return };
        let chars: Vec<char> = "a漢 ".chars().collect();
        let mut out = Vec::new();
        let hints = ShapeHints {
            breaks: &[0],
            wide: &[1],
            ..ShapeHints::default()
        };
        font.shape(&chars, FaceStyle::REGULAR, hints, &mut out);
        let whole = shaped_wide(&mut font, "a漢 ", &[1]);
        assert_eq!(out, whole);
    }

    // Fallback fonts (H5.3, phase B).

    fn fonts_of(cells: &[CellGlyphs]) -> Vec<Vec<u8>> {
        cells
            .iter()
            .map(|cell| cell.parts().iter().map(|part| part.font).collect())
            .collect()
    }

    fn open_sets(font: &Font) -> usize {
        font.sets
            .iter()
            .filter(|slot| matches!(slot, Slot::Open(_)))
            .count()
    }

    fn ink_of(font: &mut Font, cell: &CellGlyphs) -> u64 {
        let mut bitmap = Vec::new();
        font.rasterize_cell(cell, FaceStyle::REGULAR, &mut bitmap);
        bitmap.iter().map(|byte| u64::from(*byte)).sum()
    }

    #[test]
    fn text_the_main_font_has_opens_no_fallback() {
        let mut font = font(1.0);
        let cells = shaped(&mut font, "hello, world -> 1");
        assert!(fonts_of(&cells).iter().flatten().all(|font| *font == 0));
        assert_eq!(font.sets.len(), 1);
    }

    #[test]
    fn the_system_gives_a_font_for_what_menlo_lacks() {
        let mut font = font(1.0);
        let cells = shaped_wide(&mut font, "a漢 b", &[1]);
        let fonts = fonts_of(&cells);
        assert_eq!(fonts[0], [0], "a stays in the main font");
        assert!(fonts[1].iter().all(|font| *font > 0), "{fonts:?}");
        assert_eq!(fonts[3], [0], "b goes back to the main font");
        assert!(ink_of(&mut font, &cells[1]) > 0, "the left half has ink");
        assert!(ink_of(&mut font, &cells[2]) > 0, "the right half has ink");
        assert_eq!(font.sets.len(), 2, "one font opened for the system");
    }

    #[test]
    fn what_no_font_has_stays_in_the_main_font_and_is_not_asked_again() {
        let mut font = font(1.0);
        let cells = shaped(&mut font, "\u{10ffff}");
        assert!(fonts_of(&cells).iter().flatten().all(|font| *font == 0));
        assert_eq!(font.sets.len(), 1, "LastResort is not taken as a font");
        assert!(font.unavailable.contains(&'\u{10ffff}'));
    }

    #[test]
    fn the_fonts_of_font_family_come_before_the_system() {
        let Some(_) = cjk_font() else { return };
        let families = ["Menlo".to_string(), "Arial Unicode MS".to_string()];
        let (mut font, missing) = Font::load_families(&families, 14.0, 2.0).unwrap();
        assert!(missing.is_empty());
        let cells = shaped_wide(&mut font, "a漢 b", &[1]);
        assert_eq!(fonts_of(&cells)[1], [1], "{cells:?}");
        assert_eq!(font.sets.len(), 2, "the system was not asked");
        assert!(ink_of(&mut font, &cells[1]) > 0);
    }

    #[test]
    fn a_fallback_family_is_opened_when_a_char_needs_it() {
        let Some(_) = cjk_font() else { return };
        let families = ["Menlo".to_string(), "Arial Unicode MS".to_string()];
        let (mut font, _) = Font::load_families(&families, 14.0, 2.0).unwrap();
        assert!(matches!(font.sets[1], Slot::Pending(_)));
        let _ = shaped(&mut font, "plain text, no need for another font");
        assert!(matches!(font.sets[1], Slot::Pending(_)), "still unopened");
        let _ = shaped_wide(&mut font, "漢 ", &[0]);
        assert!(matches!(font.sets[1], Slot::Open(_)));
    }

    #[test]
    fn families_that_do_not_exist_are_reported_and_skipped() {
        let families = ["No Such Family".to_string(), "Menlo".to_string()];
        let (font, missing) = Font::load_families(&families, 14.0, 2.0).unwrap();
        assert_eq!(missing, ["No Such Family"]);
        assert_eq!(font.sets.len(), 1, "Menlo is the main font");
        let (font, missing) = Font::load_families(&["A".into(), "B".into()], 14.0, 2.0).unwrap();
        assert_eq!(missing, ["A", "B"]);
        assert_eq!(open_sets(&font), 1, "the default font is the main one");
        let (_, missing) = Font::load_families(&[], 14.0, 2.0).unwrap();
        assert!(missing.is_empty());
    }

    #[test]
    fn the_main_font_is_the_first_one_found() {
        let families = ["No Such Family".to_string(), "Menlo".to_string()];
        let (mut font, _) = Font::load_families(&families, 14.0, 2.0).unwrap();
        let alone = Font::load_family("Menlo", 14.0, 2.0).unwrap();
        assert_eq!(font.cell_metrics(), alone.cell_metrics());
        assert!(!shaped(&mut font, "abc").iter().any(CellGlyphs::is_blank));
    }

    #[test]
    fn a_ligature_never_joins_chars_of_two_fonts() {
        let mut font = ligature_font();
        let joined = shaped(&mut font, "->");
        assert!(joined.iter().any(CellGlyphs::is_spanning));
        let mixed = shaped_wide(&mut font, "-漢 >", &[1]);
        let fonts = fonts_of(&mixed);
        assert_eq!(fonts[0], [0]);
        assert!(fonts[1].iter().all(|font| *font > 0), "{fonts:?}");
        assert_eq!(fonts[3], [0]);
        assert!(!mixed[0].is_spanning(), "the - stays alone: {mixed:?}");
        assert!(!mixed[3].is_spanning(), "the > stays alone: {mixed:?}");
    }

    #[test]
    fn breaking_a_ligature_next_to_a_fallback_char_still_works() {
        let mut font = ligature_font();
        let chars: Vec<char> = "漢 ->x".chars().collect();
        let (mut whole, mut apart) = (Vec::new(), Vec::new());
        let wide = [0];
        let hints = ShapeHints {
            wide: &wide,
            ..ShapeHints::default()
        };
        font.shape(&chars, FaceStyle::REGULAR, hints, &mut whole);
        let hints = ShapeHints {
            breaks: &[3],
            wide: &wide,
            ..ShapeHints::default()
        };
        font.shape(&chars, FaceStyle::REGULAR, hints, &mut apart);
        assert!(whole[2].is_spanning() || whole[3].is_spanning());
        assert!(
            !apart[2].is_spanning() && !apart[3].is_spanning(),
            "{apart:?}"
        );
        assert_eq!(whole[0], apart[0], "the wide char is not touched");
    }

    #[test]
    fn a_fallback_glyph_is_clipped_to_one_cell_or_the_pair() {
        let mut font = font(1.0);
        let cells = shaped(&mut font, "é→");
        let cell = font.cell_metrics();
        for cell_glyphs in &cells {
            let mut bitmap = Vec::new();
            font.rasterize_cell(cell_glyphs, FaceStyle::REGULAR, &mut bitmap);
            assert_eq!(bitmap.len(), (cell.width * cell.height) as usize);
        }
    }

    #[test]
    fn the_list_of_families_is_sorted_without_repeats_or_hidden_fonts() {
        let families = list_families();
        assert!(families.iter().any(|name| name == "Menlo"), "{families:?}");
        assert!(families.windows(2).all(|pair| pair[0] < pair[1]));
        assert!(families.iter().all(|name| !name.starts_with('.')));
    }

    #[test]
    fn an_icon_wider_than_its_cell_goes_on_over_the_empty_cell_after_it() {
        let Some(mut font) = Font::load_family("FantasqueSansM Nerd Font", 14.0, 2.0) else {
            eprintln!("skipped: the Nerd Font is not installed");
            return;
        };
        let github = '\u{f09b}';
        let cells = shaped(&mut font, &format!("{github} "));
        assert!(
            cells[1].parts().iter().any(|part| part.dx == -1),
            "the right part of the icon is in the next cell: {cells:?}"
        );
        assert!(ink_of(&mut font, &cells[1]) > 0);
        // Not when something is there to be drawn.
        let cells = shaped(&mut font, &format!("{github}x"));
        assert!(
            cells[1].parts().iter().all(|part| part.dx == 0),
            "{cells:?}"
        );
    }

    #[test]
    fn letters_never_overflow_and_the_system_icons_do_not_either_without_room() {
        let mut font = font(1.0);
        let cells = shaped(&mut font, "W W");
        assert!(cells.iter().all(|cell| !cell.is_spanning()), "{cells:?}");
        assert!(!may_overflow(&['a', ' '], 0));
        assert!(may_overflow(&['\u{f09b}', ' '], 0));
        assert!(!may_overflow(&['\u{f09b}', 'x'], 0));
        assert!(
            !may_overflow(&['\u{f09b}'], 0),
            "the last cell has no next one"
        );
    }

    // Emoji in color (H5.3, phase C).

    fn emoji_font() -> Option<Font> {
        let mut font = font(2.0);
        let cells = shaped_wide(&mut font, "\u{1F600} ", &[0]);
        if font.is_color(&cells[0]) {
            Some(font)
        } else {
            eprintln!("skipped: no color emoji font");
            None
        }
    }

    fn color_pixels(font: &mut Font, cell: &CellGlyphs) -> Vec<[u8; 4]> {
        let mut bitmap = Vec::new();
        font.rasterize_color_cell(cell, &mut bitmap);
        bitmap.as_chunks::<4>().0.to_vec()
    }

    #[test]
    fn an_emoji_is_a_color_glyph_across_its_two_cells() {
        let Some(mut font) = emoji_font() else { return };
        let cells = shaped_wide(&mut font, "a\u{1F600} b", &[1]);
        assert!(!font.is_color(&cells[0]), "a letter is not in color");
        assert!(!font.is_color(&cells[3]));
        assert!(
            font.is_color(&cells[1]) && font.is_color(&cells[2]),
            "{cells:?}"
        );
        assert_eq!(cells[1].parts()[0].span, 2);
        assert_eq!(cells[2].parts()[0].dx, -1);
        for cell in [&cells[1], &cells[2]] {
            let pixels = color_pixels(&mut font, cell);
            assert!(pixels.iter().any(|px| px[3] > 0), "both halves have ink");
        }
    }

    #[test]
    fn an_emoji_has_more_than_one_hue() {
        let Some(mut font) = emoji_font() else { return };
        let cells = shaped_wide(&mut font, "\u{1F600} ", &[0]);
        let mut pixels = color_pixels(&mut font, &cells[0]);
        pixels.extend(color_pixels(&mut font, &cells[1]));
        let opaque: Vec<_> = pixels.iter().filter(|px| px[3] == 255).collect();
        assert!(!opaque.is_empty());
        let distinct: std::collections::HashSet<_> = opaque
            .iter()
            .map(|px| [px[0] / 32, px[1] / 32, px[2] / 32])
            .collect();
        assert!(distinct.len() > 2, "{} tones", distinct.len());
        // Premultiplied: no channel is above the alpha.
        assert!(pixels.iter().all(|px| px[..3].iter().all(|c| *c <= px[3])));
    }

    #[test]
    fn a_cell_that_is_not_in_color_gives_a_transparent_bitmap() {
        let mut font = font(1.0);
        let cells = shaped(&mut font, "a");
        assert!(!font.is_color(&cells[0]));
        assert!(
            color_pixels(&mut font, &cells[0])
                .iter()
                .all(|px| px[3] == 0)
        );
    }

    #[test]
    fn symbols_of_other_fonts_are_not_in_color() {
        let mut font = font(1.0);
        let cells = shaped_wide(&mut font, "\u{6f22} ", &[0]);
        assert!(!font.is_color(&cells[0]));
    }

    // --- chars drawn by code (H5.4) ---

    fn drawn_part(cell: &CellGlyphs) -> bool {
        matches!(cell.parts(), [part] if part.font == lines::DRAWN_FONT && part.dx == 0)
    }

    #[test]
    fn a_line_a_block_and_a_separator_are_drawn_by_code_even_if_the_font_has_them() {
        let mut font = font(2.0);
        let cells = shaped(&mut font, "a─▀b\u{e0b0}");
        assert!(!drawn_part(&cells[0]) && !drawn_part(&cells[3]));
        assert!(drawn_part(&cells[1]), "{:?}", cells[1]);
        assert!(drawn_part(&cells[2]));
        assert!(drawn_part(&cells[4]));
        assert_eq!(cells[1].parts()[0].glyph, '─' as u16);
    }

    #[test]
    fn a_drawn_char_asks_no_font_for_itself() {
        let mut font = font(2.0);
        let (sets, unavailable) = (font.sets.len(), font.unavailable.len());
        // Menlo has no glyph at U+E0B0 and the system has none to give.
        shaped(&mut font, "\u{e0b0}\u{e0b4}\u{2580}");
        assert_eq!(
            (font.sets.len(), font.unavailable.len()),
            (sets, unavailable)
        );
    }

    #[test]
    fn a_drawn_cell_is_the_drawing_of_the_char() {
        let mut font = font(2.0);
        let CellMetrics { width, height, .. } = font.cell_metrics();
        for ch in ['─', '┼', '╬', '█', '▒', '╭', '\u{e0b0}'] {
            let cells = shaped(&mut font, &ch.to_string());
            let mut expected = vec![0; (width * height) as usize];
            lines::draw(ch, width, height, &mut expected);
            let mut got = Vec::new();
            font.rasterize_cell(&cells[0], FaceStyle::REGULAR, &mut got);
            assert!(got == expected, "{ch:?}");
            font.rasterize(ch, FaceStyle::REGULAR, &mut got);
            assert!(got == expected, "{ch:?} alone");
            assert!(got.iter().any(|&v| v > 0));
        }
    }

    #[test]
    fn a_drawn_char_is_the_same_in_every_style() {
        let mut font = font(2.0);
        let mut regular = Vec::new();
        font.rasterize('┌', FaceStyle::REGULAR, &mut regular);
        for style in [
            FaceStyle {
                bold: true,
                italic: false,
            },
            FaceStyle {
                bold: false,
                italic: true,
            },
            FaceStyle {
                bold: true,
                italic: true,
            },
        ] {
            let mut other = Vec::new();
            font.rasterize('┌', style, &mut other);
            assert!(other == regular, "{style:?}");
        }
    }

    #[test]
    fn a_drawn_char_cuts_a_ligature_like_a_space() {
        let mut font = ligature_font();
        assert!(shaped(&mut font, "->").iter().any(CellGlyphs::is_spanning));
        let cells = shaped(&mut font, "-─>");
        assert!(cells.iter().all(|cell| !cell.is_spanning()), "{cells:?}");
        assert!(drawn_part(&cells[1]));
    }

    #[test]
    fn an_icon_does_not_go_on_over_a_drawn_cell() {
        let Some(mut font) = Font::load_family("FantasqueSansM Nerd Font", 14.0, 2.0) else {
            eprintln!("skipped: the Nerd Font is not installed");
            return;
        };
        let cells = shaped(&mut font, "\u{f09b}─");
        assert!(drawn_part(&cells[1]), "{:?}", cells[1]);
    }

    #[test]
    fn what_is_not_drawn_by_code_is_shaped_as_before() {
        let mut font = font(2.0);
        let cells = shaped(&mut font, "a b\u{2800}\u{e0b8}");
        assert!(cells.iter().all(|cell| !drawn_part(cell)), "{cells:?}");
    }

    // --- Lines of proportional text (H8.10) ---

    fn ui_font() -> Option<Font> {
        let font = Font::load_system_ui(14.0, 2.0);
        if font.is_none() {
            eprintln!("skipped: no font of the interface");
        }
        font
    }

    fn line(font: &mut Font, text: &str) -> (Vec<LineGlyph>, f32) {
        let chars: Vec<char> = text.chars().collect();
        let mut out = Vec::new();
        let width = font.shape_line(&chars, FaceStyle::REGULAR, &mut out);
        (out, width)
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_font_of_the_interface_is_sf_pro_on_macos() {
        let Some(font) = ui_font() else { return };
        assert!(font.main().faces[0].path.ends_with("SFNS.ttf"));
        // A variable font: its bold is a weight of its own.
        assert!(font.has_face(BOLD));
    }

    #[test]
    fn a_line_is_placed_by_the_advances_and_spaces_give_no_glyph() {
        let Some(mut font) = ui_font() else { return };
        let (narrow, narrow_width) = line(&mut font, "iiii");
        let (wide, wide_width) = line(&mut font, "MMMM");
        assert_eq!((narrow.len(), wide.len()), (4, 4));
        assert!(
            narrow_width < wide_width / 2.0,
            "{narrow_width} {wide_width}"
        );
        assert_eq!(narrow[0].x, 0.0);
        assert!(narrow.windows(2).all(|pair| pair[0].x < pair[1].x));
        let (spaced, spaced_width) = line(&mut font, "a b");
        assert_eq!(spaced.len(), 2);
        assert!(spaced_width > line(&mut font, "ab").1);
        assert_eq!(line(&mut font, "").1, 0.0);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_bold_line_of_a_variable_font_takes_the_advances_of_its_weight() {
        let Some(mut font) = ui_font() else { return };
        let chars: Vec<char> = "Documents uTrr".chars().collect();
        let mut out = Vec::new();
        let regular = font.shape_line(&chars, FaceStyle::REGULAR, &mut out);
        let bold = font.shape_line(&chars, BOLD, &mut out);
        assert!(bold > regular + 2.0, "{regular} {bold}");
    }

    #[test]
    fn a_monospace_line_advances_one_cell_per_char() {
        let mut font = font(2.0);
        let cell = font.cell_metrics().width as f32;
        let (glyphs, width) = line(&mut font, "abc");
        assert!((width - 3.0 * cell).abs() <= 3.0, "{width} {cell}");
        assert!((glyphs[2].x - 2.0 * cell).abs() <= 2.0);
    }

    /// Whether any pixel of the first or last column of `bitmap`, `width` wide, has ink.
    fn touches_the_sides(bitmap: &[u8], width: usize) -> bool {
        bitmap
            .chunks(width)
            .any(|row| row[0] > 0 || row[width - 1] > 0)
    }

    #[test]
    fn a_glyph_wider_than_a_cell_keeps_all_its_ink_in_a_slot_of_its_own() {
        // Measured with Menlo: these symbols reach both sides of its cell.
        let mut font = font(2.0);
        let metrics = font.cell_metrics();
        let slot = CellMetrics {
            width: (2.0 * font.em()).ceil() as u32,
            ..metrics
        };
        let pad = (font.em() / 2.0).round() as i64;
        let mut bitmap = Vec::new();
        for symbol in ['✳', '✻', '●'] {
            let (glyphs, _) = line(&mut font, &symbol.to_string());
            font.rasterize_line_glyph(&glyphs[0], FaceStyle::REGULAR, slot, pad, &mut bitmap);
            assert!(bitmap.iter().any(|&value| value > 0), "{symbol}");
            assert!(!touches_the_sides(&bitmap, slot.width as usize), "{symbol}");
        }
    }
}
