//! Where the entries of the sidebar go: one rounded card per window, from the top, as
//! tall as a tab, and the button that opens a window at the bottom.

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
}

/// The places of the entries and of the `+`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sidebar {
    /// The entries that fit, in order: the rest are not placed.
    pub entries: Vec<Rect>,
    /// The button that opens a window, if the sidebar is tall enough.
    pub new_window: Option<Rect>,
    /// What an entry leaves blank inside it.
    pub padding: f32,
    /// The radius of the corners.
    pub radius: f32,
    /// How far the icon of an entry is from its edges, and the radius of its corners.
    pub icon_inset: f32,
    pub icon_radius: f32,
}

impl Sidebar {
    /// Places `count` entries and the `+` in `bar`.
    pub fn layout(count: usize, bar: SidebarBar) -> Self {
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
        sidebar.entries = (0..count)
            .map(|index| Rect {
                x: margin,
                y: first + index as f32 * (height + gap),
                width,
                height,
            })
            .take_while(|entry| entry.y + entry.height <= bottom)
            .collect();
        sidebar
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
        self.entries
            .iter()
            .position(|entry| entry.contains(x, y))
            .map(SidebarHit::Entry)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let sidebar = Sidebar::layout(3, bar(600.0));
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
    fn the_entries_that_do_not_fit_are_left_out() {
        // Room down to 600 − 4 = 596: one every 30 from 70, and the last one starts at
        // most at 596 − 26 = 570, the 17th (70 + 16 × 30 = 550).
        let sidebar = Sidebar::layout(30, bar(600.0));
        assert_eq!(sidebar.entries.len(), 17);
        assert_eq!(sidebar.entries[16].y, 550.0);
    }

    #[test]
    fn a_point_hits_its_entry_or_the_button() {
        let sidebar = Sidebar::layout(2, bar(600.0));
        assert_eq!(sidebar.hit(100.0, 50.0), Some(SidebarHit::NewWindow));
        assert_eq!(sidebar.hit(10.0, 80.0), Some(SidebarHit::Entry(0)));
        assert_eq!(sidebar.hit(10.0, 110.0), Some(SidebarHit::Entry(1)));
        assert_eq!(sidebar.hit(10.0, 98.0), None, "between two entries");
        assert_eq!(sidebar.hit(3.0, 80.0), None, "the margin");
        assert_eq!(sidebar.hit(100.0, 20.0), None, "above the button");
        assert_eq!(sidebar.hit(100.0, 580.0), None, "below the entries");
    }

    #[test]
    fn the_icon_is_a_square_at_the_left_of_its_entry() {
        let sidebar = Sidebar::layout(1, bar(600.0));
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
            SidebarBar {
                width: 36.0,
                entry: 28.0,
                ..bar(600.0)
            },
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
        let short = Sidebar::layout(2, bar(60.0));
        assert!(short.entries.is_empty());
        assert_eq!(short.new_window, None);
        let narrow = Sidebar::layout(
            2,
            SidebarBar {
                width: 8.0,
                ..bar(600.0)
            },
        );
        assert!(narrow.entries.is_empty());
    }
}
