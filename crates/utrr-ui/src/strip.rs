//! Where the tabs and the `+` button go in the tab bar, in pixels.
//!
//! Every tab is as wide as the others. When they do not all fit, the row of tabs is wider
//! than the bar and scrolls; a tab that leaves the bar on one side stays at that edge, in
//! a stack, and the next one slides over it. The active tab is in front of all of them,
//! so it stays at the edge too while the others pass under it.

/// The narrowest a tab gets by default, in cells (`tab-min-width`). With less room the bar
/// scrolls.
pub const TAB_MIN_WIDTH: usize = 12;
/// The narrowest `tab-min-width` can make a tab: room for one character and `…`.
pub const TAB_MIN_WIDTH_FLOOR: usize = 4;
/// The most `tab-min-width` can ask for, in cells.
pub const TAB_MAX_WIDTH: usize = 24;
/// How far the zone of the tabs, the tabs and the circle of the `+` are from the top and
/// the bottom of the bar, in points: they are as tall as the bar less twice this.
pub const BAR_INSET_PT: f32 = 4.0;
/// The room between the tabs and the circle of the `+`, in points.
pub const NEW_TAB_GAP_PT: f32 = 2.0;
/// The room left on each side of the bar, in points.
pub const STRIP_MARGIN_PT: f32 = 6.0;
/// What a tab leaves blank inside it on each side, before its `×` and its shortcut, in
/// points: the radius of its round ends, so nothing touches the curve of its border.
pub const TAB_PADDING_PT: f32 = 12.0;

/// A run of pixels of the bar, from `start` up to `end`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Range {
    pub start: f32,
    pub end: f32,
}

impl Range {
    pub fn new(start: f32, end: f32) -> Self {
        Self { start, end }
    }

    pub fn width(self) -> f32 {
        (self.end - self.start).max(0.0)
    }

    pub fn contains(self, x: f32) -> bool {
        self.start <= x && x < self.end
    }

    pub fn is_empty(self) -> bool {
        self.end <= self.start
    }

    /// Whether `other` is all inside this one.
    pub fn covers(self, other: Range) -> bool {
        self.start <= other.start && other.end <= self.end
    }
}

/// The edge of the bar where a tab is stacked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stack {
    Left,
    Right,
}

/// Where a tab is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabPlace {
    /// The tab, among all of them.
    pub index: usize,
    /// The left edge of the tab, in pixels from the left of the bar.
    pub x: f32,
    /// Where the scroll alone would put it, before the stacks hold it.
    pub natural: f32,
    /// The part of it not covered by the tabs in front.
    pub visible: Range,
    /// The stack it is in, if the scroll took it past an edge.
    pub stack: Option<Stack>,
}

/// What a point of the bar is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    /// The tab at this index, among all of them.
    Tab(usize),
    /// The `×` of the tab at this index.
    Close(usize),
    /// The stack on the left: there are tabs to show on that side.
    ScrollLeft,
    /// The stack on the right.
    ScrollRight,
    /// The button that opens a tab.
    NewTab,
}

/// The size of the bar, in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StripBar {
    pub width: f32,
    /// The height of the bar: the `+` is a circle as tall as the tabs.
    pub height: f32,
    /// The width of a cell of the font.
    pub cell: f32,
    /// Pixels per point.
    pub scale: f32,
}

/// How the tabs are placed besides their number and the size of the bar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StripOptions {
    /// The narrowest a tab gets before the bar scrolls (`tab-min-width`), in cells.
    pub min_width: usize,
    /// How far the row of tabs is scrolled to the left, in pixels.
    pub scroll: f32,
}

impl Default for StripOptions {
    fn default() -> Self {
        Self {
            min_width: TAB_MIN_WIDTH,
            scroll: 0.0,
        }
    }
}

/// Where the tabs and the `+` button go in a bar.
///
/// The layout depends only on how many tabs there are, which is active, the size of the
/// bar and the options, never on their titles.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TabStrip {
    /// Every tab, in order.
    pub tabs: Vec<TabPlace>,
    /// The width of each tab.
    pub width: f32,
    /// The `+` button, at the right of the bar. `None` when the bar has no room for it.
    pub new_tab: Option<Range>,
    /// The scroll, as the layout limits it.
    pub scroll: f32,
    /// The most the row of tabs scrolls: `0` when they all fit.
    pub max_scroll: f32,
    pub active: usize,
    count: usize,
    /// Where the tabs go.
    zone: Range,
    /// What a tab leaves blank inside on each side, and the width of a cell.
    padding: f32,
    cell: f32,
}

impl TabStrip {
    /// Places `count` tabs, `active` among them, and the `+` in `bar`.
    pub fn layout(count: usize, active: usize, bar: StripBar, options: StripOptions) -> Self {
        let margin = STRIP_MARGIN_PT * bar.scale;
        // The circle of the `+`, and the room before it.
        let button =
            (bar.height - 2.0 * BAR_INSET_PT * bar.scale).max(0.0) + NEW_TAB_GAP_PT * bar.scale;
        let mut strip = Self {
            active,
            count,
            padding: TAB_PADDING_PT * bar.scale,
            cell: bar.cell,
            ..Self::default()
        };
        let right = bar.width - margin;
        if right - button < margin {
            return Self::default();
        }
        strip.new_tab = Some(Range::new(right - button, right));
        strip.zone = Range::new(margin, right - button);
        let room = strip.zone.width();
        let min_width =
            options.min_width.clamp(TAB_MIN_WIDTH_FLOOR, TAB_MAX_WIDTH) as f32 * bar.cell;
        if count == 0 || room < min_width {
            return strip;
        }
        // The tabs share the whole bar, down to the minimum.
        let width = (room / count as f32).max(min_width);
        strip.width = width;
        strip.max_scroll = (count as f32 * width - room).max(0.0);
        strip.scroll = options.scroll.clamp(0.0, strip.max_scroll);
        let place = |index: usize, (low, high): (f32, f32)| {
            let natural = index as f32 * width - strip.scroll;
            let x = natural.max(low).min(high);
            // A tab held by a stack is off its natural place by more than rounding.
            let stack = if x - natural > 0.01 {
                Some(Stack::Left)
            } else if natural - x > 0.01 {
                Some(Stack::Right)
            } else {
                None
            };
            TabPlace {
                index,
                x: strip.zone.start + x,
                natural: strip.zone.start + natural,
                visible: Range::default(),
                stack,
            }
        };
        let mut tabs: Vec<TabPlace> = (0..count)
            .map(|index| place(index, strip.stacked_bounds(index)))
            .collect();
        // The active tab is held against the edge it reaches, over the tabs before it,
        // and the ones that come after it stack beside it.
        if active < count {
            tabs[active] = place(active, strip.active_bounds());
        }
        strip.tabs = tabs;
        strip.cover();
        strip
    }

    /// The leftmost and rightmost place of a tab in the zone of the tabs: against the
    /// edges. Past them it is in a stack, under the tabs that come after it, with nothing
    /// sticking out (a tab with no background would only leave an empty strip).
    fn edge_bounds(&self) -> (f32, f32) {
        (0.0, self.zone.width() - self.width)
    }

    /// The bounds of the active tab: the whole zone, so it stays against an edge.
    fn active_bounds(&self) -> (f32, f32) {
        self.edge_bounds()
    }

    /// The bounds of a tab that is not the active one: the edges, or, when the active tab
    /// is held at an edge, its other end, where the tabs that come to it stop.
    fn stacked_bounds(&self, index: usize) -> (f32, f32) {
        let (mut low, mut high) = self.edge_bounds();
        if index > self.active {
            low = self.width;
        }
        if index < self.active {
            high = self.zone.width() - 2.0 * self.width;
        }
        (low, high.max(low))
    }

    /// How many tabs there are, placed or not.
    pub fn count(&self) -> usize {
        self.count
    }

    /// The order in which the tabs are drawn, from the back to the front: the stack on the
    /// left with the last one in front, the stack on the right with the first one in
    /// front, the tabs in their place, and the active tab over everything.
    pub fn back_to_front(&self) -> Vec<usize> {
        let in_stack = |stack| {
            self.tabs
                .iter()
                .filter(move |place| place.index != self.active && place.stack == stack)
                .map(|place| place.index)
        };
        let mut order: Vec<usize> = in_stack(Some(Stack::Left)).collect();
        order.extend(in_stack(Some(Stack::Right)).rev());
        order.extend(in_stack(None));
        if self.active < self.tabs.len() {
            order.push(self.active);
        }
        order
    }

    /// Works out the part of each tab that the tabs in front leave visible.
    fn cover(&mut self) {
        let order = self.back_to_front();
        let mut rank = vec![0; self.tabs.len()];
        for (place, &index) in order.iter().enumerate() {
            rank[index] = place;
        }
        let width = self.width;
        let visible: Vec<Range> =
            self.tabs
                .iter()
                .map(|tab| {
                    let mut shown = Range::new(tab.x, tab.x + width);
                    // The active tab can be out of the order of the others, so every tab
                    // closer than a width is looked at.
                    let near = self.tabs.iter().filter(|other| {
                        other.index != tab.index && (other.x - tab.x).abs() < width
                    });
                    for other in near {
                        if rank[other.index] < rank[tab.index] {
                            continue;
                        }
                        if other.x <= tab.x {
                            shown.start = shown.start.max(other.x + width);
                        } else {
                            shown.end = shown.end.min(other.x);
                        }
                    }
                    if shown.is_empty() {
                        Range::new(shown.start, shown.start)
                    } else {
                        shown
                    }
                })
                .collect();
        for (tab, shown) in self.tabs.iter_mut().zip(visible) {
            tab.visible = shown;
        }
    }

    /// The cell of the `×` of a tab.
    pub fn close_button(&self, place: &TabPlace) -> Range {
        let start = place.x + self.padding;
        Range::new(start, start + self.cell)
    }

    /// Where the tabs go: between the margin and the `+`.
    pub fn zone(&self) -> Range {
        self.zone
    }

    /// What a tab leaves blank inside on each side.
    pub fn padding(&self) -> f32 {
        self.padding
    }

    /// Whether some tab is out of its place on that side.
    pub fn stacked(&self, stack: Stack) -> bool {
        self.tabs.iter().any(|place| place.stack == Some(stack))
    }

    /// The scroll closest to the one shown with which the tab `index` is in its place,
    /// out of the stacks.
    pub fn scroll_showing(&self, index: usize) -> f32 {
        if index >= self.tabs.len() {
            return self.scroll;
        }
        let (low, high) = if index == self.active {
            self.active_bounds()
        } else {
            self.stacked_bounds(index)
        };
        let at = index as f32 * self.width;
        // `natural = at − scroll` must be between `low` and `high`.
        let wanted = self.scroll.max(at - high).min(at - low);
        wanted.clamp(0.0, self.max_scroll)
    }

    /// What is at the point `x` of the bar, if anything.
    pub fn hit(&self, x: f32) -> Option<Hit> {
        if self.new_tab.is_some_and(|button| button.contains(x)) {
            return Some(Hit::NewTab);
        }
        let place = self.tabs.iter().find(|place| place.visible.contains(x))?;
        if place.index != self.active && place.visible.width() < self.width / 2.0 {
            match place.stack {
                Some(Stack::Left) => return Some(Hit::ScrollLeft),
                Some(Stack::Right) => return Some(Hit::ScrollRight),
                None => {}
            }
        }
        let close = self.close_button(place);
        if place.visible.covers(close) && close.contains(x) {
            Some(Hit::Close(place.index))
        } else {
            Some(Hit::Tab(place.index))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cells of 10 pixels at a scale of 1: the margins are 6, the `+` 30 (a circle of 28 and a gap of 2), the padding 12
    /// and a stack 3 apart.
    fn bar(width: f32) -> StripBar {
        StripBar {
            width,
            height: 36.0,
            cell: 10.0,
            scale: 1.0,
        }
    }

    fn layout(count: usize, active: usize, width: f32, scroll: f32) -> TabStrip {
        TabStrip::layout(
            count,
            active,
            bar(width),
            StripOptions {
                min_width: 12,
                scroll,
            },
        )
    }

    fn xs(strip: &TabStrip) -> Vec<f32> {
        strip.tabs.iter().map(|place| place.x).collect()
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.001
    }

    #[test]
    fn few_tabs_share_the_whole_bar() {
        // 1000 − 12 − 30 = 958 for the tabs.
        assert_eq!(layout(1, 0, 1000.0, 0.0).width, 958.0);
        let strip = layout(2, 0, 1000.0, 0.0);
        assert_eq!(strip.width, 479.0);
        assert_eq!(xs(&strip), [6.0, 485.0]);
        assert_eq!(strip.tabs[1].visible, Range::new(485.0, 964.0));
        assert_eq!(strip.max_scroll, 0.0);
        assert!(strip.tabs.iter().all(|place| place.stack.is_none()));
    }

    #[test]
    fn the_button_is_at_the_right_of_the_bar_whatever_the_tabs() {
        for count in [0, 1, 30] {
            let strip = layout(count, 0, 1000.0, 0.0);
            assert_eq!(strip.new_tab, Some(Range::new(964.0, 994.0)), "{count}");
        }
    }

    #[test]
    fn more_tabs_share_the_bar() {
        // 1000 − 12 − 30 = 958 for the tabs.
        let strip = layout(5, 0, 1000.0, 0.0);
        assert!(close(strip.width, 958.0 / 5.0));
        assert_eq!(strip.max_scroll, 0.0);
        let last = strip.tabs[4];
        assert!(close(last.x + strip.width, 964.0));
    }

    #[test]
    fn past_the_minimum_the_row_scrolls_and_stacks_at_the_right() {
        // 20 tabs of 120 in 958: 2400 − 958 to scroll.
        let strip = layout(20, 0, 1000.0, 0.0);
        assert_eq!(strip.width, 120.0);
        assert!(close(strip.max_scroll, 1442.0));
        assert_eq!(strip.tabs[1].stack, None);
        // The active tab is against the left edge.
        assert!(close(strip.tabs[0].x, 6.0));
        assert_eq!(strip.tabs[19].stack, Some(Stack::Right));
        // The stack lies against the right edge, one tab on another: from tab 7, whose
        // place (6 + 840) is past it.
        let right = 964.0 - 120.0;
        assert_eq!(strip.tabs[6].stack, None);
        for place in &strip.tabs[7..] {
            assert!(close(place.x, right), "{}", place.index);
        }
    }

    #[test]
    fn the_scroll_is_limited_to_what_the_row_has_left() {
        assert_eq!(layout(20, 0, 1000.0, -5.0).scroll, 0.0);
        let strip = layout(20, 19, 1000.0, 1e6);
        assert!(close(strip.scroll, strip.max_scroll));
        assert_eq!(
            strip.tabs[18].stack, None,
            "the last but the active in its place"
        );
        assert_eq!(strip.tabs[0].stack, Some(Stack::Left));
        assert_eq!(strip.tabs[0].x, 6.0);
        assert_eq!(strip.tabs[2].x, 6.0, "one on another, against the edge");
    }

    #[test]
    fn a_tab_that_leaves_on_the_left_stays_and_the_next_slides_over_it() {
        // Scrolled 150: tab 1 would start at −30, so it is held at the edge, over tab 0.
        let strip = layout(20, 10, 1000.0, 150.0);
        let tab = |index: usize| strip.tabs[index];
        assert_eq!(tab(0).stack, Some(Stack::Left));
        assert_eq!(tab(1).stack, Some(Stack::Left));
        assert!(close(tab(1).x, 6.0));
        assert_eq!(tab(2).stack, None);
        assert!(close(tab(2).x, 6.0 + 90.0));
        // Tab 2 is in front: tab 1 shows up to where 2 starts, and tab 0 not at all.
        assert_eq!(tab(1).visible, Range::new(6.0, 96.0));
        assert!(tab(0).visible.is_empty());
    }

    #[test]
    fn on_the_right_the_first_of_the_stack_is_in_front() {
        let strip = layout(20, 0, 1000.0, 0.0);
        let tab = |index: usize| strip.tabs[index];
        // Tab 7 is in front of the stack, from where tab 6 ends to the edge.
        assert_eq!(tab(7).visible, Range::new(846.0, 964.0));
        assert!(tab(8).visible.is_empty());
        assert!(tab(19).visible.is_empty(), "deep in the stack");
    }

    #[test]
    fn the_active_tab_stays_against_the_edge_and_the_others_stack_beside_it() {
        // Tab 2 active and scrolled far: it is held at 6, against the edge, over the tabs
        // before it, and the ones after it stop at its other end, at 126, one on another.
        let strip = layout(20, 2, 1000.0, 800.0);
        let active = strip.tabs[2];
        assert_eq!(active.stack, Some(Stack::Left));
        assert!(close(active.x, 6.0));
        assert_eq!(active.visible, Range::new(6.0, 126.0));
        assert!(strip.tabs[1].visible.is_empty(), "under it");
        for place in &strip.tabs[3..7] {
            assert!(place.visible.is_empty(), "{} under 7", place.index);
        }
        // Tab 7 is on top of the stack, and tab 8 slides over it.
        assert!(close(strip.tabs[7].x, 126.0));
        assert_eq!(strip.tabs[7].visible, Range::new(126.0, 166.0));
        assert_eq!(strip.tabs[8].stack, None);
        assert_eq!(strip.back_to_front().last(), Some(&2));
        assert_eq!(strip.hit(50.0), Some(Hit::Tab(2)));
        assert_eq!(strip.hit(127.0), Some(Hit::ScrollLeft));
    }

    #[test]
    fn the_active_tab_does_not_move_while_the_others_pass_beside_it() {
        // Tab 0 active, held at the left: however far the row goes, it stays at 6.
        let places: Vec<f32> = [400.0, 500.0, 537.0, 600.0, 900.0, 1442.0]
            .iter()
            .map(|&scroll| layout(20, 0, 1000.0, scroll).tabs[0].x)
            .collect();
        assert!(places.iter().all(|&x| close(x, 6.0)), "{places:?}");
    }

    #[test]
    fn the_active_tab_stays_at_the_right_edge_too() {
        let strip = layout(20, 17, 1000.0, 0.0);
        let active = strip.tabs[17];
        assert_eq!(active.stack, Some(Stack::Right));
        assert!(close(active.x, 964.0 - 120.0), "against the edge");
        assert!(close(active.visible.width(), 120.0));
        // The tabs before it stop at its start, the first in front: tab 6, which tab 5
        // slides over.
        assert!(strip.tabs[16].visible.is_empty());
        assert_eq!(strip.tabs[6].visible, Range::new(726.0, 844.0));
    }

    #[test]
    fn a_column_hits_its_tab_its_close_button_or_the_button() {
        let strip = layout(2, 0, 1000.0, 0.0);
        assert_eq!(strip.hit(5.0), None, "the margin");
        assert_eq!(strip.hit(7.0), Some(Hit::Tab(0)));
        // The `×` of tab 0 is the cell after its 12 of padding.
        assert_eq!(strip.hit(18.0), Some(Hit::Close(0)));
        assert_eq!(strip.hit(27.9), Some(Hit::Close(0)));
        assert_eq!(strip.hit(28.0), Some(Hit::Tab(0)));
        assert_eq!(strip.hit(485.0 + 13.0), Some(Hit::Close(1)));
        assert_eq!(strip.hit(963.0), Some(Hit::Tab(1)));
        assert_eq!(strip.hit(970.0), Some(Hit::NewTab));
        assert_eq!(strip.hit(996.0), None, "the margin");
    }

    #[test]
    fn a_click_on_a_stack_scrolls_toward_it() {
        // Scrolled 700: tab 5 is in the stack on the left, showing 20 until tab 6.
        let strip = layout(20, 10, 1000.0, 700.0);
        assert_eq!(strip.hit(7.0), Some(Hit::ScrollLeft));
        assert_eq!(strip.hit(550.0), Some(Hit::Tab(10)));
        // Scrolled 650: tab 13 is in the stack on the right, showing 48 after tab 12.
        let strip = layout(20, 10, 1000.0, 650.0);
        assert_eq!(strip.hit(950.0), Some(Hit::ScrollRight));
    }

    #[test]
    fn the_scroll_moves_just_enough_to_put_a_tab_in_its_place() {
        let strip = layout(20, 0, 1000.0, 600.0);
        assert!(
            close(strip.scroll_showing(8), 600.0),
            "already in its place"
        );
        // Tab 2 at 240 needs to be past the active tab 0, held at the edge: natural ≥
        // 120, so scroll ≤ 120.
        assert!(close(strip.scroll_showing(2), 120.0));
        assert_eq!(strip.scroll_showing(0), 0.0);
        assert!(close(strip.scroll_showing(19), strip.max_scroll));
        let all = layout(3, 0, 1000.0, 0.0);
        assert_eq!(all.scroll_showing(2), 0.0);
    }

    #[test]
    fn a_bar_too_narrow_for_a_tab_has_only_the_button() {
        let strip = layout(3, 0, 100.0, 0.0);
        assert!(strip.tabs.is_empty());
        assert!(strip.new_tab.is_some());
        assert_eq!(layout(3, 0, 20.0, 0.0), TabStrip::default());
    }

    #[test]
    fn without_overflow_nothing_is_stacked_and_nothing_covers() {
        let strip = layout(7, 3, 1000.0, 0.0);
        for place in &strip.tabs {
            assert_eq!(place.stack, None);
            assert!(close(place.visible.width(), strip.width));
        }
    }
}
