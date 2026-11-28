//! Font loading, fallback, shaping and the glyph atlas.

mod font;
mod lines;
mod system;

pub use font::{
    CellGlyphs, CellMetrics, DEFAULT_FEATURES, FaceStyle, Feature, Font, FontError, LineGlyph,
    Part, ShapeHints, Weights, list_families,
};
