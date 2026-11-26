//! Layout: windows, tabs and sidebar.
//!
//! Nothing here knows about the window system or the GPU: the application keeps its
//! sessions in [`Tabs`] and both the renderer and the hit testing place the tab bar with
//! [`TabStrip`], so they always agree.

mod strip;
mod tabs;

pub use strip::{Hit, NEW_TAB_WIDTH, Span, TAB_MAX_WIDTH, TAB_MIN_WIDTH, TabStrip};
pub use tabs::Tabs;
