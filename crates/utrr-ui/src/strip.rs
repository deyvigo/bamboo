/// The narrowest a tab gets, in cells. With less room the tabs that do not fit are not
/// placed (H8.7 will scroll them).
pub const TAB_MIN_WIDTH: usize = 8;
/// The widest a tab gets, in cells.
pub const TAB_MAX_WIDTH: usize = 24;
/// The cells of the button that opens a tab: ` + `.
pub const NEW_TAB_WIDTH: usize = 3;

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
    /// The tab at this index.
    Tab(usize),
    /// The button that opens a tab.
    NewTab,
}

/// Where the tabs and the `+` button go in a bar of cells.
///
/// Every tab is as wide as the others: the layout depends only on how many there are and
/// how wide the bar is, never on their titles.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TabStrip {
    /// The tabs that fit, from the first one; a tab past them is not placed.
    pub tabs: Vec<Span>,
    /// The `+` button, right after the last placed tab. `None` when the bar has no room
    /// for it.
    pub new_tab: Option<Span>,
}

impl TabStrip {
    /// Places `count` tabs and the `+` in a bar `columns` cells wide.
    pub fn layout(count: usize, columns: usize) -> Self {
        let Some(room) = columns.checked_sub(NEW_TAB_WIDTH) else {
            return Self::default();
        };
        // Without tabs only the button is placed; the width does not matter.
        let width = room
            .checked_div(count)
            .unwrap_or(TAB_MAX_WIDTH)
            .clamp(TAB_MIN_WIDTH, TAB_MAX_WIDTH);
        let placed = count.min(room / width);
        let tabs = (0..placed)
            .map(|index| Span {
                start: index * width,
                width,
            })
            .collect();
        Self {
            tabs,
            new_tab: Some(Span {
                start: placed * width,
                width: NEW_TAB_WIDTH,
            }),
        }
    }

    /// What is at the column `col` of the bar, if anything.
    pub fn hit(&self, col: usize) -> Option<Hit> {
        if let Some(index) = self.tabs.iter().position(|span| span.contains(col)) {
            return Some(Hit::Tab(index));
        }
        self.new_tab
            .filter(|span| span.contains(col))
            .map(|_| Hit::NewTab)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn widths(strip: &TabStrip) -> Vec<usize> {
        strip.tabs.iter().map(|span| span.width).collect()
    }

    #[test]
    fn few_tabs_are_as_wide_as_the_maximum() {
        let strip = TabStrip::layout(2, 100);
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
    }

    #[test]
    fn more_tabs_share_the_bar() {
        // 83 columns: 80 for the tabs, 16 each.
        let strip = TabStrip::layout(5, 83);
        assert_eq!(widths(&strip), [16; 5]);
        assert_eq!(strip.new_tab.unwrap().start, 80);
        assert!(strip.new_tab.unwrap().end() <= 83);
    }

    #[test]
    fn tabs_never_get_narrower_than_the_minimum_and_the_rest_are_not_placed() {
        let strip = TabStrip::layout(20, 83);
        assert_eq!(widths(&strip), [TAB_MIN_WIDTH; 10]);
        assert_eq!(strip.new_tab.unwrap().start, 80);
    }

    #[test]
    fn without_tabs_there_is_only_the_button() {
        let strip = TabStrip::layout(0, 80);
        assert!(strip.tabs.is_empty());
        assert_eq!(strip.new_tab.unwrap().start, 0);
    }

    #[test]
    fn a_bar_too_narrow_for_the_button_has_nothing() {
        assert_eq!(TabStrip::layout(3, 2), TabStrip::default());
        let strip = TabStrip::layout(1, NEW_TAB_WIDTH + 5);
        assert!(strip.tabs.is_empty(), "a tab narrower than the minimum");
        assert_eq!(strip.new_tab.unwrap().start, 0);
    }

    #[test]
    fn a_column_hits_its_tab_the_button_or_nothing() {
        let strip = TabStrip::layout(2, 100);
        assert_eq!(strip.hit(0), Some(Hit::Tab(0)));
        assert_eq!(strip.hit(TAB_MAX_WIDTH - 1), Some(Hit::Tab(0)));
        assert_eq!(strip.hit(TAB_MAX_WIDTH), Some(Hit::Tab(1)));
        assert_eq!(strip.hit(2 * TAB_MAX_WIDTH), Some(Hit::NewTab));
        assert_eq!(strip.hit(2 * TAB_MAX_WIDTH + 2), Some(Hit::NewTab));
        assert_eq!(strip.hit(2 * TAB_MAX_WIDTH + 3), None);
        assert_eq!(strip.hit(99), None);
    }

    #[test]
    fn a_tab_that_is_not_placed_takes_no_click() {
        let strip = TabStrip::layout(20, 83);
        assert_eq!(strip.hit(79), Some(Hit::Tab(9)));
        assert_eq!(strip.hit(80), Some(Hit::NewTab));
        assert!((0..83).all(|col| !matches!(strip.hit(col), Some(Hit::Tab(index)) if index >= 10)));
    }
}
