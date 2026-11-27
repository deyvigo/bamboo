//! Items of the same size in a row that scrolls along one axis, with the ones that leave
//! it stacked at its ends and the active one held against an end.
//!
//! The tab bar uses it across and the sidebar down: an item that leaves the row on one
//! side stays at that end, under the next one, which slides over it with nothing sticking
//! out. The active item is in front of all of them, so it stays at the end too while the
//! others pass under it, and the ones that come to it stop at its other end.

/// A run of pixels along the axis, from `start` up to `end`.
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

/// The end of the row where an item is stacked: the left or the top (`Start`), the right
/// or the bottom (`End`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Start,
    End,
}

/// The row to place: `count` items every `size` pixels, `active` among them, in `room`
/// pixels that start at `origin`, scrolled by `scroll` pixels. Each item is drawn
/// `extent` pixels long: `size`, or less when there is a gap after it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Axis {
    pub origin: f32,
    pub room: f32,
    pub size: f32,
    pub extent: f32,
    pub count: usize,
    pub active: usize,
    pub scroll: f32,
}

/// Where an item is along the axis.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    /// The item, among all of them.
    pub index: usize,
    /// Its start, from the start of the axis (`origin` included).
    pub pos: f32,
    /// Where the scroll alone would put it, before the stacks hold it.
    pub natural: f32,
    /// The part of it not covered by the items in front.
    pub visible: Range,
    /// The end it is stacked at, if the scroll took it past one.
    pub stack: Option<End>,
}

/// The items of a row, placed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Placement {
    pub items: Vec<Placed>,
    /// The scroll, as the room limits it.
    pub scroll: f32,
    /// The most the row scrolls: `0` when every item fits.
    pub max_scroll: f32,
}

impl Axis {
    /// The most the row scrolls.
    pub fn max_scroll(&self) -> f32 {
        (self.count as f32 * self.size - self.room).max(0.0)
    }

    /// The scroll, limited to what the row has to scroll.
    fn limited_scroll(&self) -> f32 {
        self.scroll.clamp(0.0, self.max_scroll())
    }

    /// The first and last place of an item in the room: against the ends.
    fn edge_bounds(&self) -> (f32, f32) {
        (0.0, self.room - self.size)
    }

    /// The bounds of an item that is not the active one: the ends, or, when the active
    /// item is held at an end, its other end, where the items that come to it stop.
    fn stacked_bounds(&self, index: usize) -> (f32, f32) {
        let (mut low, mut high) = self.edge_bounds();
        if index > self.active {
            low = self.size;
        }
        if index < self.active {
            high = self.room - 2.0 * self.size;
        }
        (low, high.max(low))
    }

    /// The bounds of `index`: the whole room for the active item, so it stays at an end.
    fn bounds(&self, index: usize) -> (f32, f32) {
        if index == self.active {
            self.edge_bounds()
        } else {
            self.stacked_bounds(index)
        }
    }

    /// Places every item and works out the part of each that shows.
    pub fn place(&self) -> Placement {
        let scroll = self.limited_scroll();
        let place = |index: usize| {
            let (low, high) = self.bounds(index);
            let natural = index as f32 * self.size - scroll;
            let at = natural.max(low).min(high);
            // An item held by a stack is off its natural place by more than rounding.
            let stack = if at - natural > 0.01 {
                Some(End::Start)
            } else if natural - at > 0.01 {
                Some(End::End)
            } else {
                None
            };
            Placed {
                index,
                pos: self.origin + at,
                natural: self.origin + natural,
                visible: Range::default(),
                stack,
            }
        };
        let mut items: Vec<Placed> = (0..self.count).map(place).collect();
        cover(&mut items, self.extent, self.active);
        Placement {
            items,
            scroll,
            max_scroll: self.max_scroll(),
        }
    }

    /// The scroll closest to `self.scroll` with which the item `index` is in its place,
    /// out of the stacks.
    pub fn scroll_showing(&self, index: usize) -> f32 {
        let scroll = self.limited_scroll();
        if index >= self.count {
            return scroll;
        }
        let (low, high) = self.bounds(index);
        let at = index as f32 * self.size;
        // `natural = at − scroll` must be between `low` and `high`.
        let wanted = scroll.max(at - high).min(at - low);
        wanted.clamp(0.0, self.max_scroll())
    }
}

/// The order in which the items are drawn, from the back to the front: the stack at the
/// start with the last one in front, the stack at the end with the first one in front,
/// the items in their place, and the active item over everything.
pub fn back_to_front(items: &[Placed], active: usize) -> Vec<usize> {
    let in_stack = |stack| {
        items
            .iter()
            .filter(move |place| place.index != active && place.stack == stack)
            .map(|place| place.index)
    };
    let mut order: Vec<usize> = in_stack(Some(End::Start)).collect();
    order.extend(in_stack(Some(End::End)).rev());
    order.extend(in_stack(None));
    if active < items.len() {
        order.push(active);
    }
    order
}

/// Works out the part of each item that the items in front leave visible.
fn cover(items: &mut [Placed], size: f32, active: usize) {
    let order = back_to_front(items, active);
    let mut rank = vec![0; items.len()];
    for (place, &index) in order.iter().enumerate() {
        rank[index] = place;
    }
    let visible: Vec<Range> = items
        .iter()
        .map(|item| {
            let mut shown = Range::new(item.pos, item.pos + size);
            // The active item can be out of the order of the others, so every item closer
            // than a size is looked at.
            let near = items
                .iter()
                .filter(|other| other.index != item.index && (other.pos - item.pos).abs() < size);
            for other in near {
                if rank[other.index] < rank[item.index] {
                    continue;
                }
                if other.pos <= item.pos {
                    shown.start = shown.start.max(other.pos + size);
                } else {
                    shown.end = shown.end.min(other.pos);
                }
            }
            if shown.is_empty() {
                Range::new(shown.start, shown.start)
            } else {
                shown
            }
        })
        .collect();
    for (item, shown) in items.iter_mut().zip(visible) {
        item.visible = shown;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Items of 100 in 450 from 10.
    fn axis(count: usize, active: usize, scroll: f32) -> Axis {
        Axis {
            origin: 10.0,
            room: 450.0,
            size: 100.0,
            extent: 100.0,
            count,
            active,
            scroll,
        }
    }

    fn positions(placement: &Placement) -> Vec<f32> {
        placement.items.iter().map(|item| item.pos).collect()
    }

    #[test]
    fn items_that_fit_do_not_scroll() {
        let placement = axis(4, 0, 50.0).place();
        assert_eq!(placement.scroll, 0.0);
        assert_eq!(placement.max_scroll, 0.0);
        assert_eq!(positions(&placement), [10.0, 110.0, 210.0, 310.0]);
        assert!(placement.items.iter().all(|item| item.stack.is_none()));
        assert_eq!(placement.items[1].visible, Range::new(110.0, 210.0));
    }

    #[test]
    fn items_past_the_ends_stack_without_sticking_out() {
        // 10 items of 100 in 450: they scroll up to 550. Scrolled by 250, with the last one
        // active: items 0 to 2 are stacked at the start, and 6 to 8 at the other end of
        // the active item, which is held at the end.
        let placement = axis(10, 9, 250.0).place();
        assert_eq!(placement.max_scroll, 550.0);
        let items = &placement.items;
        for item in &items[..3] {
            assert_eq!(item.pos, 10.0, "{}", item.index);
            assert_eq!(item.stack, Some(End::Start));
        }
        assert_eq!(items[3].pos, 60.0, "on its way into the stack");
        assert_eq!(items[3].stack, None);
        assert_eq!(items[5].pos, 260.0, "in its place, against the active item");
        assert_eq!(items[5].stack, None);
        for item in &items[6..9] {
            assert_eq!(item.pos, 260.0, "{}", item.index);
            assert_eq!(item.stack, Some(End::End));
        }
        assert_eq!(items[9].pos, 360.0);
        assert_eq!(items[9].stack, Some(End::End));
        // Nothing of a stacked item sticks out: only the front one of each place shows.
        assert!(items[0].visible.is_empty());
        assert!(items[1].visible.is_empty());
        assert_eq!(items[2].visible, Range::new(10.0, 60.0));
        assert_eq!(items[5].visible, Range::new(260.0, 360.0));
        assert!(items[6..9].iter().all(|item| item.visible.is_empty()));
        assert_eq!(items[9].visible, Range::new(360.0, 460.0));
    }

    #[test]
    fn the_active_item_is_drawn_last_and_the_stacks_face_the_middle() {
        let placement = axis(10, 5, 250.0).place();
        let order = back_to_front(&placement.items, 5);
        assert_eq!(order.last(), Some(&5));
        let start: Vec<usize> = order
            .iter()
            .copied()
            .filter(|&index| placement.items[index].stack == Some(End::Start))
            .collect();
        assert!(start.windows(2).all(|pair| pair[0] < pair[1]));
        let end: Vec<usize> = order
            .iter()
            .copied()
            .filter(|&index| index != 5 && placement.items[index].stack == Some(End::End))
            .collect();
        assert!(end.windows(2).all(|pair| pair[0] > pair[1]));
    }

    #[test]
    fn scroll_showing_moves_as_little_as_it_can() {
        let row = axis(10, 0, 0.0);
        assert_eq!(row.scroll_showing(0), 0.0);
        assert_eq!(row.scroll_showing(2), 0.0, "already in its place");
        // Item 9 is in its place at its end, before which no item stops: 900 − 350.
        assert_eq!(row.scroll_showing(9), 550.0);
        let scrolled = axis(10, 0, 550.0);
        // Back at the start, past the active item 0 held there.
        assert_eq!(scrolled.scroll_showing(3), 200.0);
        assert_eq!(scrolled.scroll_showing(42), 550.0, "no such item");
    }

    #[test]
    fn no_items_place_nothing() {
        let placement = axis(0, 0, 10.0).place();
        assert!(placement.items.is_empty());
        assert_eq!(placement.scroll, 0.0);
    }
}
