//! Font loading, fallback, shaping and the glyph atlas.

mod font;

pub use font::{
    CellGlyphs, CellMetrics, DEFAULT_FEATURES, FaceStyle, Feature, Font, FontError, Part,
    ShapeHints,
};
