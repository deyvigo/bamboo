//! Where the entries of the sidebar go: the button that opens a window at the top, and
//! below it one rounded card per window, as tall as a tab. When they do not all fit, the
//! column scrolls, and the entries that leave it stack at its top and bottom like the
//! tabs of the tab bar (see [`crate::stack`]).

use crate::stack::{Axis, End, Placed, Range};

/// The width of the sidebar, in points.
pub const SIDEBAR_WIDTH_PT: f32 = 200.0;
/// The room between the entries and the sides of the sidebar, in points: the one from a
/// tab to the edges of its bar, so a folded sidebar is a column of squares.
pub const SIDEBAR_MARGIN_PT: f32 = 4.0;
/// The room between two entries, in points.
pub const SIDEBAR_GAP_PT: f32 = 4.0;
/// What an entry leaves above and below its text, and on its sides, in points.
pub const SIDEBAR_PADDING_PT: f32 = 6.0;
/// The radius of the corners of an entry, in points: cards, not pills.
pub const SIDEBAR_RADIUS_PT: f32 = 6.0;
/// How far the square icon of an entry is from its top, its bottom and its left, in
/// points.
pub const SIDEBAR_ICON_INSET_PT: f32 = 4.0;
/// The radius of the corners of the icon, in points.
pub const SIDEBAR_ICON_RADIUS_PT: f32 = 4.0;

/// A rectangle in pixels of the window: x, y, width and height.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub fn contains(self, x: f32, y: f32) -> bool {
        self.x <= x && x < self.x + self.width && self.y <= y && y < self.y + self.height
    }
}

/// The size of the sidebar, in physical pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SidebarBar {
    pub width: f32,
    pub height: f32,
    /// Where the first entry starts: below the buttons of the window.
    pub top: f32,
    /// The height of an entry and of the `+`: the one of a tab.
    pub entry: f32,
    /// Pixels per point.
    pub scale: f32,
}

/// What is at a point of the sidebar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SidebarHit {
    /// The entry of the window at that index.
    Entry(usize),
    /// The button that opens a window.
    NewWindow,
    /// The stack at the top: there are entries to show above.
    ScrollUp,
    /// The stack at the bottom: there are entries to show below.
    ScrollDown,
}

/// Where an entry is, besides its rectangle.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EntryPlace {
    /// The rows of it not covered by the entries in front.
    pub visible: Range,
    /// The end it is stacked at, if the scroll took it past one.
    pub stack: Option<End>,
}

/// The places of the entries and of the `+`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sidebar {
    /// Every entry, in order. The ones the scroll took past an end are stacked there.
    pub entries: Vec<Rect>,
    /// What shows of each entry, in the order of `entries`.
    pub places: Vec<EntryPlace>,
    /// The button that opens a window, if the sidebar is tall enough.
    pub new_window: Option<Rect>,
    /// What an entry leaves blank inside it.
    pub padding: f32,
    /// The radius of the corners.
    pub radius: f32,
    /// How far the icon of an entry is from its edges, and the radius of its corners.
    pub icon_inset: f32,
    pub icon_radius: f32,
    /// The scroll, as the layout limits it, and the most it can be.
    pub scroll: f32,
    pub max_scroll: f32,
    /// The column of entries, for the stacks.
    axis: Option<Axis>,
}

impl Sidebar {
    /// Places `count` entries, `active` among them, and the `+` in `bar`, with the column
    /// of entries scrolled by `scroll` pixels.
    pub fn layout(count: usize, active: usize, bar: SidebarBar, scroll: f32) -> Self {
        let margin = SIDEBAR_MARGIN_PT * bar.scale;
        let gap = SIDEBAR_GAP_PT * bar.scale;
        let padding = SIDEBAR_PADDING_PT * bar.scale;
        let mut sidebar = Self {
            padding,
            radius: SIDEBAR_RADIUS_PT * bar.scale,
            icon_inset: SIDEBAR_ICON_INSET_PT * bar.scale,
            icon_radius: SIDEBAR_ICON_RADIUS_PT * bar.scale,
            ..Self::default()
        };
        let width = bar.width - 2.0 * margin;
        if width <= 0.0 {
            return sidebar;
        }
        // The button that opens a window goes first, at the top; the entries follow it.
        let height = bar.entry;
        if bar.top + height > bar.height - margin {
            return sidebar;
        }
        sidebar.new_window = Some(Rect {
            x: margin,
            y: bar.top,
            width,
            height,
        });
        let first = bar.top + height + gap;
        let bottom = bar.height - margin;
        if bottom - first < height {
            return sidebar;
        }
        // Each entry takes its height and the gap after it, so the gap stays while they
        // slide; the room has the gap after the last one too, so it ends at the bottom.
        let axis = Axis {
            origin: first,
            room: bottom - first + gap,
            size: height + gap,
            extent: height,
            count,
            active,
            scroll,
        };
        let placement = axis.place();
        sidebar.scroll = placement.scroll;
        sidebar.max_scroll = placement.max_scroll;
        sidebar.axis = Some(axis);
        for item in &placement.items {
            sidebar.entries.push(Rect {
                x: margin,
                y: item.pos,
                width,
                height,
            });
            sidebar.places.push(EntryPlace {
                visible: item.visible,
                stack: item.stack,
            });
        }
        sidebar
    }

    /// The order in which the entries are drawn, from the back to the front: the stack
    /// at the top with the last one in front, the stack at the bottom with the first one
    /// in front, the entries in their place, and the active one over everything.
    pub fn back_to_front(&self) -> Vec<usize> {
        let Some(axis) = self.axis else {
            return Vec::new();
        };
        let items: Vec<Placed> = self
            .entries
            .iter()
            .zip(&self.places)
            .enumerate()
            .map(|(index, (rect, place))| Placed {
                index,
                pos: rect.y,
                natural: rect.y,
                visible: place.visible,
                stack: place.stack,
            })
            .collect();
        crate::stack::back_to_front(&items, axis.active)
    }

    /// The scroll closest to the one shown with which the entry `index` is in its place,
    /// out of the stacks.
    pub fn scroll_showing(&self, index: usize) -> f32 {
        self.scroll_showing_from(self.scroll, index)
    }

    /// The scroll closest to `scroll` with which the entry `index` is in its place: from
    /// where a glide is going, not from where it is.
    pub fn scroll_showing_from(&self, scroll: f32, index: usize) -> f32 {
        match self.axis {
            Some(axis) => Axis { scroll, ..axis }.scroll_showing(index),
            None => scroll.clamp(0.0, self.max_scroll),
        }
    }

    /// How far one entry is from the next, in pixels: a step of the scroll.
    pub fn step(&self) -> f32 {
        self.axis.map_or(0.0, |axis| axis.size)
    }

    /// The square icon at the left of `entry`, as tall as the entry less the inset above
    /// and below.
    pub fn icon(&self, entry: Rect) -> Rect {
        let side = (entry.height - 2.0 * self.icon_inset).max(0.0);
        Rect {
            x: entry.x + self.icon_inset,
            y: entry.y + self.icon_inset,
            width: side,
            height: side,
        }
    }

    /// What is at the point `(x, y)`, if anything.
    pub fn hit(&self, x: f32, y: f32) -> Option<SidebarHit> {
        if self.new_window.is_some_and(|button| button.contains(x, y)) {
            return Some(SidebarHit::NewWindow);
        }
        let active = self.axis.map_or(0, |axis| axis.active);
        let index = self
            .entries
            .iter()
            .zip(&self.places)
            .position(|(entry, place)| {
                entry.x <= x && x < entry.x + entry.width && place.visible.contains(y)
            })?;
        let place = self.places[index];
        let height = self.entries[index].height;
        if index != active && place.visible.width() < height / 2.0 {
            match place.stack {
                Some(End::Start) => return Some(SidebarHit::ScrollUp),
                Some(End::End) => return Some(SidebarHit::ScrollDown),
                None => {}
            }
        }
        Some(SidebarHit::Entry(index))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stack::{End, Range};

    /// 200 wide and 600 tall at a scale of 1, from 40 down: the `+` at 40 and the entries
    /// after it, all 26 tall, 4 from the sides and 4 apart.
    fn bar(height: f32) -> SidebarBar {
        SidebarBar {
            width: 200.0,
            height,
            top: 40.0,
            entry: 26.0,
            scale: 1.0,
        }
    }

    #[test]
    fn the_button_goes_first_at_the_top_and_the_entries_follow_it() {
        let sidebar = Sidebar::layout(3, 0, bar(600.0), 0.0);
        assert_eq!(
            sidebar.entries,
            [
                Rect {
                    x: 4.0,
                    y: 70.0,
                    width: 192.0,
                    height: 26.0
                },
                Rect {
                    x: 4.0,
                    y: 100.0,
                    width: 192.0,
                    height: 26.0
                },
                Rect {
                    x: 4.0,
                    y: 130.0,
                    width: 192.0,
                    height: 26.0
                },
            ]
        );
        assert_eq!(
            sidebar.new_window,
            Some(Rect {
                x: 4.0,
                y: 40.0,
                width: 192.0,
                height: 26.0
            })
        );
        assert_eq!(sidebar.radius, 6.0);
        assert_eq!(sidebar.padding, 6.0);
    }

    #[test]
    fn the_entries_that_do_not_fit_scroll_and_stack_at_the_bottom() {
        // Room from 70 down to 596, with entries every 30 (26 and a gap of 4): the column
        // of 30 entries is 900 tall in a room of 596 − 70 + 4 = 530, so it scrolls 370.
        let sidebar = Sidebar::layout(30, 0, bar(600.0), 0.0);
        assert_eq!(sidebar.entries.len(), 30, "every entry is placed");
        assert_eq!(sidebar.max_scroll, 370.0);
        // The ones that fit are in their place, as before.
        assert_eq!(sidebar.entries[16].y, 550.0);
        assert_eq!(sidebar.places[16].stack, None);
        // The rest are stacked at the bottom, against it, under the 17th.
        let last = 596.0 - 26.0;
        for (entry, place) in sidebar.entries[17..].iter().zip(&sidebar.places[17..]) {
            assert_eq!(entry.y, last);
            assert_eq!(place.stack, Some(End::End));
        }
        assert_eq!(sidebar.places[17].visible, Range::new(576.0, 596.0));
        assert!(
            sidebar.places[18..]
                .iter()
                .all(|place| place.visible.is_empty())
        );
    }

    #[test]
    fn scrolled_the_entries_stack_at_the_top_too() {
        let sidebar = Sidebar::layout(30, 29, bar(600.0), 120.0);
        assert_eq!(sidebar.scroll, 120.0);
        // 120 scrolls four entries past the top: they stack at 70, under the fifth.
        for place in &sidebar.places[..4] {
            assert_eq!(place.stack, Some(End::Start));
        }
        assert_eq!(sidebar.entries[4].y, 70.0);
        assert_eq!(sidebar.places[4].stack, None);
        // The active one, the last, is held at the bottom, in front of everything.
        assert_eq!(sidebar.entries[29].y, 570.0);
        assert_eq!(sidebar.places[29].visible, Range::new(570.0, 596.0));
        assert_eq!(sidebar.back_to_front().last(), Some(&29));
        // The scroll is limited.
        assert_eq!(Sidebar::layout(30, 0, bar(600.0), 9999.0).scroll, 370.0);
        assert_eq!(Sidebar::layout(30, 0, bar(600.0), -5.0).scroll, 0.0);
    }

    #[test]
    fn scroll_showing_brings_an_entry_to_its_place() {
        let sidebar = Sidebar::layout(30, 0, bar(600.0), 0.0);
        assert_eq!(sidebar.scroll_showing(3), 0.0, "already in its place");
        assert_eq!(sidebar.scroll_showing(29), 370.0);
        assert_eq!(sidebar.step(), 30.0);
        assert_eq!(sidebar.scroll_showing_from(370.0, 29), 370.0);
        assert_eq!(sidebar.scroll_showing_from(370.0, 0), 0.0);
        let few = Sidebar::layout(3, 0, bar(600.0), 0.0);
        assert_eq!(few.scroll_showing(2), 0.0);
        assert_eq!(few.max_scroll, 0.0);
    }

    #[test]
    fn a_click_on_a_stack_scrolls_and_one_on_an_entry_picks_it() {
        let sidebar = Sidebar::layout(30, 29, bar(600.0), 120.0);
        // The top stack shows nothing: what is at 70 is the fifth entry.
        assert_eq!(sidebar.hit(100.0, 75.0), Some(SidebarHit::Entry(4)));
        // At the bottom, before the active one, the stack of the entries that come to it.
        let bottom = Sidebar::layout(30, 0, bar(600.0), 0.0);
        // The front of the stack at the bottom shows 20 of its 26: more than half, so it
        // is picked like any entry.
        assert_eq!(bottom.hit(100.0, 580.0), Some(SidebarHit::Entry(17)));
        assert_eq!(bottom.hit(100.0, 560.0), Some(SidebarHit::Entry(16)));
        // Scrolled by 350, entry 12 is in its place at 80 and entry 11, at the front of
        // the stack at the top, shows 10 of its 26: a click there scrolls up.
        let top = Sidebar::layout(30, 29, bar(600.0), 350.0);
        assert_eq!(top.entries[12].y, 80.0);
        assert_eq!(top.places[11].stack, Some(End::Start));
        assert_eq!(top.places[11].visible, Range::new(70.0, 80.0));
        assert_eq!(top.hit(100.0, 72.0), Some(SidebarHit::ScrollUp));
        assert_eq!(
            top.hit(100.0, 50.0),
            Some(SidebarHit::NewWindow),
            "the button stays"
        );
    }

    #[test]
    fn a_point_hits_its_entry_or_the_button() {
        let sidebar = Sidebar::layout(2, 0, bar(600.0), 0.0);
        assert_eq!(sidebar.hit(100.0, 50.0), Some(SidebarHit::NewWindow));
        assert_eq!(sidebar.hit(10.0, 80.0), Some(SidebarHit::Entry(0)));
        assert_eq!(sidebar.hit(10.0, 110.0), Some(SidebarHit::Entry(1)));
        assert_eq!(sidebar.hit(10.0, 98.0), None, "between two entries");
        assert_eq!(sidebar.hit(3.0, 80.0), None, "the margin");
        assert_eq!(sidebar.hit(100.0, 20.0), None, "above the button");
        assert_eq!(sidebar.hit(100.0, 580.0), None, "below the entries");
        assert_eq!(sidebar.hit(10.0, 128.0), None, "after the last one");
    }

    #[test]
    fn the_icon_is_a_square_at_the_left_of_its_entry() {
        let sidebar = Sidebar::layout(1, 0, bar(600.0), 0.0);
        // An entry of 26 from (4, 70): a square of 26 − 8 = 18, 4 in.
        assert_eq!(
            sidebar.icon(sidebar.entries[0]),
            Rect {
                x: 8.0,
                y: 74.0,
                width: 18.0,
                height: 18.0
            }
        );
        assert_eq!(sidebar.icon_radius, 4.0);
    }

    #[test]
    fn folded_as_wide_as_the_tab_bar_is_tall_the_entries_are_squares() {
        // A tab bar of 36 has tabs of 28, 4 from its edges: a sidebar of 36 has entries
        // of 28 × 28, 4 from its sides, with the icon of 20 in their middle.
        let sidebar = Sidebar::layout(
            1,
            0,
            SidebarBar {
                width: 36.0,
                entry: 28.0,
                ..bar(600.0)
            },
            0.0,
        );
        let entry = sidebar.entries[0];
        assert_eq!((entry.x, entry.width, entry.height), (4.0, 28.0, 28.0));
        let icon = sidebar.icon(entry);
        assert_eq!((icon.x, icon.width), (8.0, 20.0));
        assert_eq!(
            icon.x - entry.x,
            entry.x + entry.width - (icon.x + icon.width)
        );
        let button = sidebar.new_window.unwrap();
        assert_eq!((button.x, button.width, button.height), (4.0, 28.0, 28.0));
    }

    #[test]
    fn a_short_or_narrow_sidebar_places_nothing() {
        let short = Sidebar::layout(2, 0, bar(60.0), 0.0);
        assert!(short.entries.is_empty());
        assert_eq!(short.new_window, None);
        let narrow = Sidebar::layout(
            2,
            0,
            SidebarBar {
                width: 8.0,
                ..bar(600.0)
            },
            0.0,
        );
        assert!(narrow.entries.is_empty());
    }
}
