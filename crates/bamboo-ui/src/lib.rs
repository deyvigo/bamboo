//! Layout: windows, tabs and sidebar, and the titles of the tabs.
//!
//! Nothing here knows about the window system or the GPU: the application keeps its
//! sessions in [`Tabs`] and both the renderer and the hit testing place the tab bar with
//! [`TabStrip`], so they always agree.

mod edit;
mod panes;
mod sidebar;
mod sidebar_width;
mod stack;
mod strip;
mod tabs;
mod title;

pub use edit::{EDIT_MAX_CHARS, EditKey, EditMods, EditOutcome, LineEdit};
pub use panes::{Direction, Divider, PaneId, PaneTree, Side, SplitError};
pub use sidebar::{
    EntryPlace, Rect, SIDEBAR_GAP_PT, SIDEBAR_ICON_RADIUS_PT, SIDEBAR_MARGIN_PT,
    SIDEBAR_PADDING_PT, SIDEBAR_RADIUS_PT, SIDEBAR_WIDTH_PT, Sidebar, SidebarBar, SidebarHit,
};
pub use sidebar_width::{Dock, SIDEBAR_EDGE_GRAB_PT, SidebarWidth, on_sidebar_edge};
pub use stack::End;
pub use strip::{
    BAR_INSET_PT, Hit, NEW_TAB_GAP_PT, Range, STRIP_MARGIN_PT, Stack, StripBar, StripOptions,
    TAB_MAX_WIDTH, TAB_MIN_WIDTH, TAB_MIN_WIDTH_FLOOR, TAB_PADDING_PT, TabPlace, TabStrip,
};
pub use tabs::Tabs;
pub use title::{
    DEFAULT_TITLE_FORMAT, ProgramTitle, TitleFormat, TitleVars, UnknownVariable, folder_name,
    home_relative,
};
