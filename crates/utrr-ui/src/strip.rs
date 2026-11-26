/// The narrowest a tab gets by default, in cells (`tab-min-width`). With less room the bar
/// scrolls.
pub const TAB_MIN_WIDTH: usize = 12;
/// The narrowest `tab-min-width` can make a tab: room for one character and `…`.
pub const TAB_MIN_WIDTH_FLOOR: usize = 4;
/// The widest a tab gets, in cells.
pub const TAB_MAX_WIDTH: usize = 24;
/// The cells of the button that opens a tab: ` + `.
pub const NEW_TAB_WIDTH: usize = 3;
/// The cells of each arrow that scrolls the bar: ` ‹ ` and ` › `.
pub const ARROW_WIDTH: usize = 3;

/// A run of cells of the bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub start: usize,
    pub width: usize,
}

impl Span {
    pub fn end(self) -> usize {
        self.start + self.width
    }

    pub fn contains(self, col: usize) -> bool {
        (self.start..self.end()).contains(&col)
    }
}

/// What a column of the bar is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    /// The tab at this index, among all of them.
    Tab(usize),
    /// The arrow that shows the tabs on the left.
    ScrollLeft,
    /// The arrow that shows the tabs on the right.
    ScrollRight,
    /// The button that opens a tab.
    NewTab,
}

/// How the tabs are placed besides their number and the width of the bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StripOptions {
    /// The narrowest a tab gets before the bar scrolls (`tab-min-width`).
    pub min_width: usize,
    /// The first tab shown when they do not all fit.
    pub offset: usize,
}

impl Default for StripOptions {
    fn default() -> Self {
        Self {
            min_width: TAB_MIN_WIDTH,
            offset: 0,
        }
    }
}

/// Where the tabs, the arrows and the `+` button go in a bar of cells.
///
/// Every tab shown is as wide as the others: the layout depends only on how many there
/// are, how wide the bar is and the options, never on their titles.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TabStrip {
    /// The tabs shown, from the one at index `first`.
    pub tabs: Vec<Span>,
    /// The index of the first tab shown.
    pub first: usize,
    /// How many tabs there are, shown or not.
    pub count: usize,
    /// The arrows, when the tabs do not all fit.
    pub scroll_left: Option<Span>,
    pub scroll_right: Option<Span>,
    /// The `+` button, after the last tab shown or the right arrow. `None` when the bar
    /// has no room for it.
    pub new_tab: Option<Span>,
}

impl TabStrip {
    /// Places `count` tabs and the `+` in a bar `columns` cells wide. When they do not
    /// fit at `options.min_width`, the arrows come in and the tabs from `options.offset`
    /// are shown, as many as fit.
    pub fn layout(count: usize, columns: usize, options: StripOptions) -> Self {
        let Some(room) = columns.checked_sub(NEW_TAB_WIDTH) else {
            return Self::default();
        };
        let min_width = options.min_width.clamp(TAB_MIN_WIDTH_FLOOR, TAB_MAX_WIDTH);
        let mut strip = Self {
            count,
            ..Self::default()
        };
        if count.saturating_mul(min_width) <= room {
            // Without tabs only the button is placed; the width does not matter.
            let width = room
                .checked_div(count)
                .unwrap_or(TAB_MAX_WIDTH)
                .clamp(min_width, TAB_MAX_WIDTH);
            strip.tabs = spans(0, count, width);
            strip.new_tab = Some(Span {
                start: count * width,
                width: NEW_TAB_WIDTH,
            });
            return strip;
        }
        let inner = room.saturating_sub(2 * ARROW_WIDTH);
        let visible = inner / min_width;
        if visible == 0 {
            strip.new_tab = Some(Span {
                start: 0,
                width: NEW_TAB_WIDTH,
            });
            return strip;
        }
        let width = (inner / visible).clamp(min_width, TAB_MAX_WIDTH);
        strip.first = options.offset.min(count - visible);
        strip.scroll_left = Some(Span {
            start: 0,
            width: ARROW_WIDTH,
        });
        strip.tabs = spans(ARROW_WIDTH, visible, width);
        let right = ARROW_WIDTH + visible * width;
        strip.scroll_right = Some(Span {
            start: right,
            width: ARROW_WIDTH,
        });
        strip.new_tab = Some(Span {
            start: right + ARROW_WIDTH,
            width: NEW_TAB_WIDTH,
        });
        strip
    }

    /// The tabs shown, each with its index among all the tabs and its span.
    pub fn shown(&self) -> impl Iterator<Item = (usize, Span)> + '_ {
        self.tabs
            .iter()
            .enumerate()
            .map(|(place, span)| (self.first + place, *span))
    }

    /// Whether some tab is out of the bar on the left.
    pub fn can_scroll_left(&self) -> bool {
        self.first > 0
    }

    /// Whether some tab is out of the bar on the right.
    pub fn can_scroll_right(&self) -> bool {
        self.first + self.tabs.len() < self.count
    }

    /// The offset closest to the one shown with which the tab `index` is shown.
    pub fn offset_showing(&self, index: usize) -> usize {
        let visible = self.tabs.len();
        if index < self.first || visible == 0 {
            index.min(self.count.saturating_sub(visible.max(1)))
        } else if index >= self.first + visible {
            index + 1 - visible
        } else {
            self.first
        }
    }

    /// What is at the column `col` of the bar, if anything.
    pub fn hit(&self, col: usize) -> Option<Hit> {
        if let Some(place) = self.tabs.iter().position(|span| span.contains(col)) {
            return Some(Hit::Tab(self.first + place));
        }
        let at = |span: Option<Span>| span.is_some_and(|span| span.contains(col));
        if at(self.scroll_left) {
            Some(Hit::ScrollLeft)
        } else if at(self.scroll_right) {
            Some(Hit::ScrollRight)
        } else if at(self.new_tab) {
            Some(Hit::NewTab)
        } else {
            None
        }
    }
}

/// `count` spans of `width` cells, one after the other from `start`.
fn spans(start: usize, count: usize, width: usize) -> Vec<Span> {
    (0..count)
        .map(|index| Span {
            start: start + index * width,
            width,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(count: usize, columns: usize) -> TabStrip {
        TabStrip::layout(count, columns, StripOptions::default())
    }

    fn scrolled(count: usize, columns: usize, min_width: usize, offset: usize) -> TabStrip {
        TabStrip::layout(count, columns, StripOptions { min_width, offset })
    }

    fn widths(strip: &TabStrip) -> Vec<usize> {
        strip.tabs.iter().map(|span| span.width).collect()
    }

    #[test]
    fn few_tabs_are_as_wide_as_the_maximum() {
        let strip = layout(2, 100);
        assert_eq!(widths(&strip), [TAB_MAX_WIDTH, TAB_MAX_WIDTH]);
        assert_eq!(strip.tabs[0].start, 0);
        assert_eq!(strip.tabs[1].start, TAB_MAX_WIDTH);
        assert_eq!(
            strip.new_tab,
            Some(Span {
                start: 2 * TAB_MAX_WIDTH,
                width: NEW_TAB_WIDTH
            })
        );
        assert_eq!((strip.scroll_left, strip.scroll_right), (None, None));
    }

    #[test]
    fn more_tabs_share_the_bar() {
        // 83 columns: 80 for the tabs, 16 each.
        let strip = layout(5, 83);
        assert_eq!(widths(&strip), [16; 5]);
        assert_eq!(strip.new_tab.unwrap().start, 80);
        assert!(!strip.can_scroll_left() && !strip.can_scroll_right());
    }

    #[test]
    fn tabs_that_fit_at_the_minimum_do_not_scroll() {
        // 6 × 12 = 72 ≤ 80.
        let strip = scrolled(6, 83, 12, 5);
        assert_eq!(widths(&strip), [13; 6]);
        assert_eq!(strip.first, 0, "the offset means nothing without overflow");
        assert_eq!(strip.scroll_left, None);
    }

    #[test]
    fn past_the_minimum_the_arrows_come_and_the_tabs_share_what_is_left() {
        // 83 columns: 80 for tabs and arrows, 74 for the tabs, 6 of 12 cells.
        let strip = layout(20, 83);
        assert_eq!(strip.scroll_left, Some(Span { start: 0, width: 3 }));
        assert_eq!(widths(&strip), [12; 6]);
        assert_eq!(strip.tabs[0].start, 3);
        assert_eq!(
            strip.scroll_right,
            Some(Span {
                start: 75,
                width: 3
            })
        );
        assert_eq!(
            strip.new_tab,
            Some(Span {
                start: 78,
                width: 3
            })
        );
        assert!(strip.new_tab.unwrap().end() <= 83);
        assert!(!strip.can_scroll_left() && strip.can_scroll_right());
    }

    #[test]
    fn the_offset_is_the_first_tab_shown_up_to_the_last_page() {
        let strip = scrolled(20, 83, 12, 4);
        assert_eq!(strip.first, 4);
        assert!(strip.can_scroll_left() && strip.can_scroll_right());
        let strip = scrolled(20, 83, 12, 99);
        assert_eq!(strip.first, 14, "the last six");
        assert!(strip.can_scroll_left() && !strip.can_scroll_right());
    }

    #[test]
    fn a_smaller_minimum_shows_more_tabs() {
        let strip = scrolled(30, 83, 8, 0);
        assert_eq!(widths(&strip), [8; 9]);
        let strip = scrolled(30, 83, 1, 0);
        assert_eq!(widths(&strip)[0], TAB_MIN_WIDTH_FLOOR, "kept to its floor");
    }

    #[test]
    fn without_tabs_there_is_only_the_button() {
        let strip = layout(0, 80);
        assert!(strip.tabs.is_empty());
        assert_eq!(strip.new_tab.unwrap().start, 0);
    }

    #[test]
    fn a_bar_too_narrow_for_anything_but_the_button() {
        assert_eq!(layout(3, 2), TabStrip::default());
        let strip = layout(1, NEW_TAB_WIDTH + 5);
        assert!(strip.tabs.is_empty(), "no room for one tab and its arrows");
        assert_eq!(strip.new_tab.unwrap().start, 0);
    }

    #[test]
    fn a_column_hits_its_tab_the_button_or_nothing() {
        let strip = layout(2, 100);
        assert_eq!(strip.hit(0), Some(Hit::Tab(0)));
        assert_eq!(strip.hit(TAB_MAX_WIDTH - 1), Some(Hit::Tab(0)));
        assert_eq!(strip.hit(TAB_MAX_WIDTH), Some(Hit::Tab(1)));
        assert_eq!(strip.hit(2 * TAB_MAX_WIDTH), Some(Hit::NewTab));
        assert_eq!(strip.hit(2 * TAB_MAX_WIDTH + 2), Some(Hit::NewTab));
        assert_eq!(strip.hit(2 * TAB_MAX_WIDTH + 3), None);
        assert_eq!(strip.hit(99), None);
    }

    #[test]
    fn a_scrolled_bar_hits_its_arrows_and_the_tabs_by_their_index() {
        let strip = scrolled(20, 83, 12, 4);
        assert_eq!(strip.hit(0), Some(Hit::ScrollLeft));
        assert_eq!(strip.hit(2), Some(Hit::ScrollLeft));
        assert_eq!(strip.hit(3), Some(Hit::Tab(4)));
        assert_eq!(strip.hit(74), Some(Hit::Tab(9)));
        assert_eq!(strip.hit(75), Some(Hit::ScrollRight));
        assert_eq!(strip.hit(78), Some(Hit::NewTab));
        assert_eq!(strip.hit(82), None);
        let shown: Vec<usize> = strip.shown().map(|(index, _)| index).collect();
        assert_eq!(shown, (4..10).collect::<Vec<_>>());
    }

    #[test]
    fn the_offset_moves_just_enough_to_show_a_tab() {
        let strip = scrolled(20, 83, 12, 4);
        assert_eq!(strip.offset_showing(6), 4, "already shown");
        assert_eq!(strip.offset_showing(2), 2);
        assert_eq!(strip.offset_showing(12), 7, "the last one shown");
        assert_eq!(strip.offset_showing(19), 14);
        let all = layout(3, 100);
        assert_eq!(all.offset_showing(2), 0);
    }
}
