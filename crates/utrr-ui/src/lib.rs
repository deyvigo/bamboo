//! Layout: windows, tabs and sidebar, and the titles of the tabs.
//!
//! Nothing here knows about the window system or the GPU: the application keeps its
//! sessions in [`Tabs`] and both the renderer and the hit testing place the tab bar with
//! [`TabStrip`], so they always agree.

mod edit;
mod strip;
mod tabs;
mod title;

pub use edit::{EDIT_MAX_CHARS, EditKey, EditMods, EditOutcome, LineEdit};
pub use strip::{
    ARROW_WIDTH, Hit, NEW_TAB_WIDTH, Span, StripOptions, TAB_MAX_WIDTH, TAB_MIN_WIDTH,
    TAB_MIN_WIDTH_FLOOR, TabStrip,
};
pub use tabs::Tabs;
pub use title::{
    DEFAULT_TITLE_FORMAT, ProgramTitle, TitleFormat, TitleVars, UnknownVariable, home_relative,
};
