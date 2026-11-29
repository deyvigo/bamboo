//! wgpu rendering: cells, glyphs, cursor and UI.

mod atlas;
mod color;
mod grid;
mod layout;
mod offscreen;
mod palette;
mod renderer;

pub use color::Rgb;
pub use grid::{
    BAR_TEXT_SCALE, CursorLayer, PaneFrame, PaneLayout, Preedit, SIDEBAR_ICON_COLORS, SearchBox,
    SidebarEntry, TabBarStyle, TabEdit, TabHover,
};
pub use layout::{
    grid_dimensions, grid_pixel_size, min_window_size, scaled_padding, tab_bar_height,
};
pub use offscreen::OffscreenGrid;
pub use palette::Palette;
pub use renderer::{BlinkStyle, GridSettings, Renderer, RendererError, surface_extent};
