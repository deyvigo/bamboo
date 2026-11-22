//! wgpu rendering: cells, glyphs, cursor and UI.

mod color;
mod renderer;

pub use color::Rgb;
pub use renderer::{Renderer, RendererError, surface_extent};
