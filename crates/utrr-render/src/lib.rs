//! wgpu rendering: cells, glyphs, cursor and UI.

mod atlas;
mod color;
mod grid;
mod layout;
mod renderer;

pub use color::Rgb;
pub use layout::{grid_pixel_size, scaled_padding};
pub use renderer::{GridSettings, Renderer, RendererError, surface_extent};
