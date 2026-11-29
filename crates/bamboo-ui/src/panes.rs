//! The panes of a tab (H13.1): a binary tree whose leaves are panes and whose nodes
//! split their rectangle in two. Splitting cuts the focused pane along its longer side
//! by default, as the dwindle layout of Hyprland, so splitting again and again makes a
//! spiral of smaller panes.

/// Which pane, as the application numbers them.
pub type PaneId = u64;

pub use crate::sidebar::Rect;

impl Rect {
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// The rectangle with `by` less on each side, never negative.
    pub fn inset(&self, by: f32) -> Self {
        let left = by.min(self.width / 2.0);
        let top = by.min(self.height / 2.0);
        Self::new(
            self.x + left,
            self.y + top,
            self.width - 2.0 * left,
            self.height - 2.0 * top,
        )
    }

    /// The rectangle `t` of the way from `self` to `to`, `t` from 0 to 1.
    pub fn lerp(&self, to: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        let mix = |a: f32, b: f32| a + (b - a) * t;
        Self::new(
            mix(self.x, to.x),
            mix(self.y, to.y),
            mix(self.width, to.width),
            mix(self.height, to.height),
        )
    }

    /// The rectangle squeezed to nothing along `direction` at its left or top edge: where
    /// the new pane of a split grows from (H13.1).
    pub fn collapsed(&self, direction: Direction) -> Self {
        match direction {
            Direction::Right => Self::new(self.x, self.y, 0.0, self.height),
            Direction::Down => Self::new(self.x, self.y, self.width, 0.0),
        }
    }

    /// The rectangle squeezed to nothing at its center: where a closed pane shrinks to.
    pub fn shrunk(&self) -> Self {
        Self::new(
            self.x + self.width / 2.0,
            self.y + self.height / 2.0,
            0.0,
            0.0,
        )
    }

    /// The two parts of the rectangle cut at `ratio` in `direction`, on a whole pixel.
    fn cut(&self, direction: Direction, ratio: f32) -> (Self, Self) {
        match direction {
            Direction::Right => {
                let first = (self.width * ratio).round();
                (
                    Self::new(self.x, self.y, first, self.height),
                    Self::new(self.x + first, self.y, self.width - first, self.height),
                )
            }
            Direction::Down => {
                let first = (self.height * ratio).round();
                (
                    Self::new(self.x, self.y, self.width, first),
                    Self::new(self.x, self.y + first, self.width, self.height - first),
                )
            }
        }
    }
}

/// Where the new pane of a split goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    /// To the right: the two panes side by side.
    Right,
    /// Below: one over the other.
    Down,
}

impl Direction {
    /// The direction `split` takes for a pane `rect`: along its longer side.
    pub fn along_longer_side(rect: Rect) -> Self {
        if rect.width > rect.height {
            Self::Right
        } else {
            Self::Down
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Node {
    Leaf(PaneId),
    Split {
        direction: Direction,
        /// The part of the rectangle the first child takes.
        ratio: f32,
        first: Box<Node>,
        second: Box<Node>,
    },
}

impl Node {
    fn leaves(&self, out: &mut Vec<PaneId>) {
        match self {
            Self::Leaf(id) => out.push(*id),
            Self::Split { first, second, .. } => {
                first.leaves(out);
                second.leaves(out);
            }
        }
    }

    fn first_leaf(&self) -> PaneId {
        match self {
            Self::Leaf(id) => *id,
            Self::Split { first, .. } => first.first_leaf(),
        }
    }

    fn last_leaf(&self) -> PaneId {
        match self {
            Self::Leaf(id) => *id,
            Self::Split { second, .. } => second.last_leaf(),
        }
    }

    /// The rectangle of each leaf when the node takes `rect`, before the gap.
    fn layout(&self, rect: Rect, out: &mut Vec<(PaneId, Rect)>) {
        match self {
            Self::Leaf(id) => out.push((*id, rect)),
            Self::Split {
                direction,
                ratio,
                first,
                second,
            } => {
                let (a, b) = rect.cut(*direction, *ratio);
                first.layout(a, out);
                second.layout(b, out);
            }
        }
    }

    /// Replaces the leaf `id` with `with`; whether it was found.
    fn replace(&mut self, id: PaneId, with: &mut Option<Node>) -> bool {
        match self {
            Self::Leaf(leaf) if *leaf == id => {
                if let Some(node) = with.take() {
                    *self = node;
                }
                true
            }
            Self::Leaf(_) => false,
            Self::Split { first, second, .. } => {
                first.replace(id, with) || second.replace(id, with)
            }
        }
    }

    /// Takes the leaf `id` out: its sibling takes the place of their split. Returns the
    /// pane that is nearest to where it was, `None` if it is not below this node.
    fn remove(&mut self, id: PaneId) -> Option<PaneId> {
        let Self::Split { first, second, .. } = self else {
            return None;
        };
        if **first == Node::Leaf(id) {
            let sibling = std::mem::replace(second.as_mut(), Node::Leaf(id));
            let nearest = sibling.first_leaf();
            *self = sibling;
            return Some(nearest);
        }
        if **second == Node::Leaf(id) {
            let sibling = std::mem::replace(first.as_mut(), Node::Leaf(id));
            let nearest = sibling.last_leaf();
            *self = sibling;
            return Some(nearest);
        }
        first.remove(id).or_else(|| second.remove(id))
    }
}

/// A side of a pane, where the focus moves to (H13.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
    Up,
    Down,
}

/// The line of a split, which is dragged to resize the panes on its two sides (H13.2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Divider {
    /// From the root down to the split: `false` the first child, `true` the second.
    path: Vec<bool>,
    direction: Direction,
}

impl Divider {
    /// How the split cuts: `Right` is a vertical line, `Down` a horizontal one.
    pub fn direction(&self) -> Direction {
        self.direction
    }
}

impl Node {
    /// The split at `path` below this node and its rectangle, this one taking `rect`.
    fn find(&self, path: &[bool], rect: Rect) -> Option<(&Node, Rect)> {
        let Some((&second_side, rest)) = path.split_first() else {
            return Some((self, rect));
        };
        let Self::Split {
            direction,
            ratio,
            first,
            second,
        } = self
        else {
            return None;
        };
        let (a, b) = rect.cut(*direction, *ratio);
        if second_side {
            second.find(rest, b)
        } else {
            first.find(rest, a)
        }
    }

    /// The way down to the leaf `id`: `false` the first child, `true` the second.
    fn path_to(&self, id: PaneId, path: &mut Vec<bool>) -> bool {
        match self {
            Self::Leaf(leaf) => *leaf == id,
            Self::Split { first, second, .. } => {
                for (second_side, child) in [(false, first), (true, second)] {
                    path.push(second_side);
                    if child.path_to(id, path) {
                        return true;
                    }
                    path.pop();
                }
                false
            }
        }
    }

    fn find_mut(&mut self, path: &[bool]) -> Option<&mut Node> {
        let Some((&second_side, rest)) = path.split_first() else {
            return Some(self);
        };
        let Self::Split { first, second, .. } = self else {
            return None;
        };
        if second_side {
            second.find_mut(rest)
        } else {
            first.find_mut(rest)
        }
    }

    /// The deepest split below this node, which takes `rect`, whose line is at most
    /// `reach` from `point` and runs past it.
    fn divider_at(
        &self,
        rect: Rect,
        point: (f32, f32),
        reach: f32,
        path: &mut Vec<bool>,
    ) -> Option<Divider> {
        let Self::Split {
            direction,
            ratio,
            first,
            second,
        } = self
        else {
            return None;
        };
        let (a, b) = rect.cut(*direction, *ratio);
        for (second_side, (child, child_rect)) in [(false, (first, a)), (true, (second, b))] {
            path.push(second_side);
            let found = child.divider_at(child_rect, point, reach, path);
            path.pop();
            if found.is_some() {
                return found;
            }
        }
        let (along, across, start, length) = match direction {
            Direction::Right => (point.1, point.0, rect.y, rect.height),
            Direction::Down => (point.0, point.1, rect.x, rect.width),
        };
        let line = match direction {
            Direction::Right => b.x,
            Direction::Down => b.y,
        };
        let runs_past = start - reach <= along && along < start + length + reach;
        (runs_past && (across - line).abs() <= reach).then(|| Divider {
            path: path.clone(),
            direction: *direction,
        })
    }
}

/// Why a pane was not split.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitError {
    /// One of the two halves would be smaller than the least a pane can be.
    TooSmall,
}

/// The panes of a tab and which one has the focus.
#[derive(Clone, Debug, PartialEq)]
pub struct PaneTree {
    root: Node,
    focused: PaneId,
}

impl PaneTree {
    /// A tab with one pane.
    pub fn new(id: PaneId) -> Self {
        Self {
            root: Node::Leaf(id),
            focused: id,
        }
    }

    pub fn focused(&self) -> PaneId {
        self.focused
    }

    /// Gives `id` the focus; `false` if it is not a pane of the tab.
    pub fn focus(&mut self, id: PaneId) -> bool {
        let found = self.ids().contains(&id);
        if found {
            self.focused = id;
        }
        found
    }

    /// The panes, left to right and top to bottom as they were split.
    pub fn ids(&self) -> Vec<PaneId> {
        let mut out = Vec::new();
        self.root.leaves(&mut out);
        out
    }

    pub fn len(&self) -> usize {
        self.ids().len()
    }

    pub fn is_empty(&self) -> bool {
        false
    }

    /// Where each pane goes in `area`, with `gap` around each one: as much between two
    /// panes as between a pane and the edge of `area`. In the order of [`Self::ids`].
    pub fn rects(&self, area: Rect, gap: f32) -> Vec<(PaneId, Rect)> {
        let mut out = Vec::new();
        self.root.layout(area.inset(gap / 2.0), &mut out);
        for (_, rect) in &mut out {
            *rect = rect.inset(gap / 2.0);
        }
        out
    }

    /// The pane at `point` of `area`: the gap around a pane counts as its own, so a
    /// click between two panes goes to one of them.
    pub fn pane_at(&self, area: Rect, gap: f32, point: (f32, f32)) -> Option<PaneId> {
        if !area.contains(point.0, point.1) {
            return None;
        }
        // The parts the tree gives touch each other; a point in the margin around them
        // all is brought onto the nearest one.
        let inner = area.inset(gap / 2.0);
        let x = point.0.clamp(inner.x, inner.x + inner.width - 0.5);
        let y = point.1.clamp(inner.y, inner.y + inner.height - 0.5);
        let mut out = Vec::new();
        self.root.layout(inner, &mut out);
        out.iter()
            .find(|(_, rect)| rect.contains(x, y))
            .map(|(id, _)| *id)
    }

    /// The pane next to the focused one on `side`, with the layout of [`Self::rects`]:
    /// of those whose facing edge is across the gap from it, the one that shares the
    /// most of that edge; the first in the order of [`Self::ids`] when two share as much.
    pub fn neighbor(&self, area: Rect, gap: f32, side: Side) -> Option<PaneId> {
        let rects = self.rects(area, gap);
        let (_, from) = rects.iter().find(|(id, _)| *id == self.focused)?;
        // Cuts are rounded to the pixel: a pixel more of room.
        let reach = gap + 1.0;
        let overlap = |a0: f32, a1: f32, b0: f32, b1: f32| a1.min(b1) - a0.max(b0);
        let mut best: Option<(PaneId, f32)> = None;
        for (id, rect) in &rects {
            if *id == self.focused {
                continue;
            }
            let (distance, shared) = match side {
                Side::Right => (
                    rect.x - (from.x + from.width),
                    overlap(from.y, from.y + from.height, rect.y, rect.y + rect.height),
                ),
                Side::Left => (
                    from.x - (rect.x + rect.width),
                    overlap(from.y, from.y + from.height, rect.y, rect.y + rect.height),
                ),
                Side::Down => (
                    rect.y - (from.y + from.height),
                    overlap(from.x, from.x + from.width, rect.x, rect.x + rect.width),
                ),
                Side::Up => (
                    from.y - (rect.y + rect.height),
                    overlap(from.x, from.x + from.width, rect.x, rect.x + rect.width),
                ),
            };
            let touches = (-0.5..=reach).contains(&distance);
            if touches && shared > 0.0 && best.is_none_or(|(_, most)| shared > most) {
                best = Some((*id, shared));
            }
        }
        best.map(|(id, _)| id)
    }

    /// The line of a split at `point` of `area`: in the gap between its two sides or at
    /// most `grab` from its middle. Where two lines meet, the one of the inner split.
    pub fn divider_at(
        &self,
        area: Rect,
        gap: f32,
        point: (f32, f32),
        grab: f32,
    ) -> Option<Divider> {
        let reach = (gap / 2.0).max(grab);
        self.root
            .divider_at(area.inset(gap / 2.0), point, reach, &mut Vec::new())
    }

    /// Where the line of `divider` is: an `x` for a vertical line, a `y` for a horizontal
    /// one. `None` when the split is no longer there.
    pub fn divider_position(&self, divider: &Divider, area: Rect, gap: f32) -> Option<f32> {
        let (node, rect) = self.root.find(&divider.path, area.inset(gap / 2.0))?;
        let Node::Split {
            direction, ratio, ..
        } = node
        else {
            return None;
        };
        // Not rounded to the pixel, so that small moves add up.
        Some(match direction {
            Direction::Right => rect.x + rect.width * ratio,
            Direction::Down => rect.y + rect.height * ratio,
        })
    }

    /// The lines on the edges of the pane `id` nearest to `point`: the vertical one (its
    /// left or right edge) and the horizontal one (its top or bottom edge). An edge on
    /// the border of `area` has no line: the other edge of that axis is taken (H13.2).
    pub fn edge_dividers(
        &self,
        id: PaneId,
        area: Rect,
        gap: f32,
        point: (f32, f32),
    ) -> [Option<Divider>; 2] {
        let mut path = Vec::new();
        if !self.root.path_to(id, &mut path) {
            return [None, None];
        }
        // For each axis, the innermost split with the pane in its first part (the line
        // is on its right or bottom edge) and in its second part (left or top edge).
        let mut lines: [[Option<Divider>; 2]; 2] = Default::default();
        let mut node = &self.root;
        for (depth, &second_side) in path.iter().enumerate() {
            let Node::Split {
                direction,
                first,
                second,
                ..
            } = node
            else {
                break;
            };
            let axis = usize::from(*direction == Direction::Down);
            lines[axis][usize::from(second_side)] = Some(Divider {
                path: path[..depth].to_vec(),
                direction: *direction,
            });
            node = if second_side { second } else { first };
        }
        let rect = self
            .rects(area, gap)
            .into_iter()
            .find(|(pane, _)| *pane == id)
            .map(|(_, rect)| rect);
        let Some(rect) = rect else {
            return [None, None];
        };
        let pick = |[after, before]: [Option<Divider>; 2], at: f32, start: f32, length: f32| {
            // `after` is the line past the end of the pane, `before` the one at its start.
            let near_end = at - start > length / 2.0;
            match (after, before) {
                (Some(after), Some(before)) => Some(if near_end { after } else { before }),
                (after, before) => after.or(before),
            }
        };
        let [vertical, horizontal] = lines;
        [
            pick(vertical, point.0, rect.x, rect.width),
            pick(horizontal, point.1, rect.y, rect.height),
        ]
    }

    /// Moves the line of `divider` to `position` (an `x` for a vertical line, a `y` for
    /// a horizontal one), or as close to it as the panes on both sides still `fits`
    /// (each after the gap). Returns whether it moved.
    pub fn drag(
        &mut self,
        divider: &Divider,
        area: Rect,
        gap: f32,
        position: f32,
        fits: impl Fn(Rect) -> bool,
    ) -> bool {
        let Some((node, rect)) = self.root.find(&divider.path, area.inset(gap / 2.0)) else {
            return false;
        };
        let Node::Split {
            direction, ratio, ..
        } = node
        else {
            return false;
        };
        let (start, length) = match direction {
            Direction::Right => (rect.x, rect.width),
            Direction::Down => (rect.y, rect.height),
        };
        if length <= 0.0 {
            return false;
        }
        let old = *ratio;
        let wanted = ((position - start) / length).clamp(0.0, 1.0);
        let mut probe = node.clone();
        let mut all_fit = |value: f32| {
            if let Node::Split { ratio, .. } = &mut probe {
                *ratio = value;
            }
            let mut out = Vec::new();
            probe.layout(rect, &mut out);
            out.iter().all(|(_, leaf)| fits(leaf.inset(gap / 2.0)))
        };
        let new = if all_fit(wanted) {
            wanted
        } else if !all_fit(old) {
            old
        } else {
            // The closest to `wanted` that fits, between it and where it was.
            let (mut good, mut bad) = (old, wanted);
            for _ in 0..20 {
                let middle = (good + bad) / 2.0;
                if all_fit(middle) {
                    good = middle;
                } else {
                    bad = middle;
                }
            }
            good
        };
        if new == old {
            return false;
        }
        if let Some(Node::Split { ratio, .. }) = self.root.find_mut(&divider.path) {
            *ratio = new;
        }
        true
    }

    /// Splits the focused pane in two: it keeps the left or top half and `new` takes the
    /// other, with the focus. `direction` `None` cuts along the longer side of the pane
    /// in `area`. `fits` says whether a pane of a rectangle (after the gap) is big enough.
    pub fn split(
        &mut self,
        new: PaneId,
        direction: Option<Direction>,
        area: Rect,
        gap: f32,
        fits: impl Fn(Rect) -> bool,
    ) -> Result<Direction, SplitError> {
        let focused = self.focused;
        let mut layout = Vec::new();
        self.root.layout(area.inset(gap / 2.0), &mut layout);
        let rect = layout
            .iter()
            .find(|(id, _)| *id == focused)
            .map(|(_, rect)| *rect)
            .unwrap_or(area);
        let direction = direction.unwrap_or_else(|| Direction::along_longer_side(rect));
        let (a, b) = rect.cut(direction, 0.5);
        if !fits(a.inset(gap / 2.0)) || !fits(b.inset(gap / 2.0)) {
            return Err(SplitError::TooSmall);
        }
        let mut node = Some(Node::Split {
            direction,
            ratio: 0.5,
            first: Box::new(Node::Leaf(focused)),
            second: Box::new(Node::Leaf(new)),
        });
        self.root.replace(focused, &mut node);
        self.focused = new;
        Ok(direction)
    }

    /// Takes the pane `id` out: the pane next to it grows into its place. When it had
    /// the focus, the focus goes to the pane nearest to where it was. `false` when it is
    /// the only pane (the tab closes instead) or not a pane of the tab.
    pub fn close(&mut self, id: PaneId) -> bool {
        let Some(nearest) = self.root.remove(id) else {
            return false;
        };
        if self.focused == id {
            self.focused = nearest;
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDE: Rect = Rect {
        x: 0.0,
        y: 0.0,
        width: 1600.0,
        height: 1000.0,
    };

    fn any(_: Rect) -> bool {
        true
    }

    fn rects(tree: &PaneTree) -> Vec<(PaneId, Rect)> {
        tree.rects(WIDE, 0.0)
    }

    #[test]
    fn one_pane_takes_the_whole_area_less_the_gap() {
        let tree = PaneTree::new(1);
        assert_eq!(tree.rects(WIDE, 0.0), vec![(1, WIDE)]);
        assert_eq!(
            tree.rects(WIDE, 8.0),
            vec![(1, Rect::new(8.0, 8.0, 1584.0, 984.0))]
        );
    }

    #[test]
    fn splitting_cuts_along_the_longer_side_in_a_spiral() {
        let mut tree = PaneTree::new(1);
        // 1600 × 1000: wider, so side by side.
        assert_eq!(tree.split(2, None, WIDE, 0.0, any), Ok(Direction::Right));
        // The new pane, 800 × 1000, is taller: one over the other.
        assert_eq!(tree.split(3, None, WIDE, 0.0, any), Ok(Direction::Down));
        // 800 × 500: wider again.
        assert_eq!(tree.split(4, None, WIDE, 0.0, any), Ok(Direction::Right));
        assert_eq!(tree.focused(), 4);
        assert_eq!(
            rects(&tree),
            vec![
                (1, Rect::new(0.0, 0.0, 800.0, 1000.0)),
                (2, Rect::new(800.0, 0.0, 800.0, 500.0)),
                (3, Rect::new(800.0, 500.0, 400.0, 500.0)),
                (4, Rect::new(1200.0, 500.0, 400.0, 500.0)),
            ]
        );
    }

    #[test]
    fn a_direction_can_be_forced() {
        let mut tree = PaneTree::new(1);
        assert_eq!(
            tree.split(2, Some(Direction::Down), WIDE, 0.0, any),
            Ok(Direction::Down)
        );
        assert_eq!(
            rects(&tree),
            vec![
                (1, Rect::new(0.0, 0.0, 1600.0, 500.0)),
                (2, Rect::new(0.0, 500.0, 1600.0, 500.0)),
            ]
        );
    }

    #[test]
    fn the_focused_pane_is_the_one_split() {
        let mut tree = PaneTree::new(1);
        tree.split(2, Some(Direction::Right), WIDE, 0.0, any)
            .unwrap();
        assert!(tree.focus(1));
        tree.split(3, Some(Direction::Down), WIDE, 0.0, any)
            .unwrap();
        assert_eq!(tree.ids(), vec![1, 3, 2]);
        assert!(!tree.focus(9));
        assert_eq!(tree.focused(), 3);
    }

    #[test]
    fn the_gap_is_the_same_between_panes_and_at_the_edges() {
        let mut tree = PaneTree::new(1);
        tree.split(2, Some(Direction::Right), WIDE, 8.0, any)
            .unwrap();
        let rects = tree.rects(WIDE, 8.0);
        let (left, right) = (rects[0].1, rects[1].1);
        assert_eq!(left.x, 8.0);
        assert_eq!(right.x - (left.x + left.width), 8.0);
        assert_eq!(WIDE.width - (right.x + right.width), 8.0);
        assert_eq!(left.y, 8.0);
    }

    #[test]
    fn a_pane_too_small_is_not_split() {
        let mut tree = PaneTree::new(1);
        let wide_enough = |rect: Rect| rect.width >= 600.0;
        assert_eq!(
            tree.split(2, None, WIDE, 0.0, wide_enough),
            Ok(Direction::Right)
        );
        assert_eq!(
            tree.split(3, Some(Direction::Right), WIDE, 0.0, wide_enough),
            Err(SplitError::TooSmall)
        );
        assert_eq!(tree.ids(), vec![1, 2]);
        assert_eq!(tree.focused(), 2);
    }

    #[test]
    fn closing_a_pane_gives_its_place_to_its_sibling() {
        let mut tree = PaneTree::new(1);
        tree.split(2, None, WIDE, 0.0, any).unwrap();
        tree.split(3, None, WIDE, 0.0, any).unwrap();
        // 1 | (2 / 3): closing 3 gives the right half back to 2, which gets the focus.
        assert!(tree.close(3));
        assert_eq!(tree.focused(), 2);
        assert_eq!(
            rects(&tree),
            vec![
                (1, Rect::new(0.0, 0.0, 800.0, 1000.0)),
                (2, Rect::new(800.0, 0.0, 800.0, 1000.0)),
            ]
        );
    }

    #[test]
    fn closing_the_first_pane_focuses_the_nearest_of_the_rest() {
        let mut tree = PaneTree::new(1);
        tree.split(2, None, WIDE, 0.0, any).unwrap();
        tree.split(3, None, WIDE, 0.0, any).unwrap();
        tree.focus(1);
        // 1 | (2 / 3): without 1, 2 and 3 take the whole width; 2 is next to where 1 was.
        assert!(tree.close(1));
        assert_eq!(tree.focused(), 2);
        assert_eq!(
            rects(&tree),
            vec![
                (2, Rect::new(0.0, 0.0, 1600.0, 500.0)),
                (3, Rect::new(0.0, 500.0, 1600.0, 500.0)),
            ]
        );
    }

    #[test]
    fn closing_a_pane_without_the_focus_keeps_it() {
        let mut tree = PaneTree::new(1);
        tree.split(2, None, WIDE, 0.0, any).unwrap();
        tree.split(3, None, WIDE, 0.0, any).unwrap();
        assert!(tree.close(1));
        assert_eq!(tree.focused(), 3);
    }

    #[test]
    fn the_only_pane_is_not_closed() {
        let mut tree = PaneTree::new(1);
        assert!(!tree.close(1));
        tree.split(2, None, WIDE, 0.0, any).unwrap();
        assert!(!tree.close(7));
        assert_eq!(tree.len(), 2);
    }

    #[test]
    fn a_point_in_the_gap_belongs_to_the_nearest_pane() {
        let mut tree = PaneTree::new(1);
        tree.split(2, Some(Direction::Right), WIDE, 8.0, any)
            .unwrap();
        assert_eq!(tree.pane_at(WIDE, 8.0, (10.0, 10.0)), Some(1));
        assert_eq!(tree.pane_at(WIDE, 8.0, (799.0, 500.0)), Some(1));
        assert_eq!(tree.pane_at(WIDE, 8.0, (801.0, 500.0)), Some(2));
        assert_eq!(tree.pane_at(WIDE, 8.0, (1.0, 1.0)), Some(1));
        assert_eq!(tree.pane_at(WIDE, 8.0, (2000.0, 1.0)), None);
    }

    #[test]
    fn a_rectangle_glides_from_one_place_to_another() {
        let from = Rect::new(0.0, 0.0, 100.0, 50.0);
        let to = Rect::new(100.0, 0.0, 50.0, 50.0);
        assert_eq!(from.lerp(to, 0.0), from);
        assert_eq!(from.lerp(to, 1.0), to);
        assert_eq!(from.lerp(to, 0.5), Rect::new(50.0, 0.0, 75.0, 50.0));
        assert_eq!(from.lerp(to, 2.0), to);
    }

    #[test]
    fn a_new_pane_grows_from_the_line_of_the_split() {
        let rect = Rect::new(800.0, 0.0, 800.0, 1000.0);
        assert_eq!(
            rect.collapsed(Direction::Right),
            Rect::new(800.0, 0.0, 0.0, 1000.0)
        );
        assert_eq!(
            rect.collapsed(Direction::Down),
            Rect::new(800.0, 0.0, 800.0, 0.0)
        );
        assert_eq!(rect.shrunk(), Rect::new(1200.0, 500.0, 0.0, 0.0));
    }

    /// 1 | (2 / (3 | 4)), as four splits along the longer side leave `WIDE`.
    fn spiral(gap: f32) -> PaneTree {
        let mut tree = PaneTree::new(1);
        for id in 2..=4 {
            tree.split(id, None, WIDE, gap, any).unwrap();
        }
        tree
    }

    #[test]
    fn the_focus_moves_to_the_pane_next_to_it() {
        let mut tree = spiral(8.0);
        let next = |tree: &PaneTree, side| tree.neighbor(WIDE, 8.0, side);
        // 4 is at the bottom right: 3 on its left, 2 above it, nothing right or below.
        assert_eq!(next(&tree, Side::Left), Some(3));
        assert_eq!(next(&tree, Side::Up), Some(2));
        assert_eq!(next(&tree, Side::Right), None);
        assert_eq!(next(&tree, Side::Down), None);
        tree.focus(3);
        assert_eq!(next(&tree, Side::Left), Some(1));
        assert_eq!(next(&tree, Side::Right), Some(4));
        assert_eq!(next(&tree, Side::Up), Some(2));
        tree.focus(1);
        assert_eq!(next(&tree, Side::Left), None);
        // 2, 3 and 4 touch its right edge; 2 shares the most of it (half of its height).
        assert_eq!(next(&tree, Side::Right), Some(2));
    }

    #[test]
    fn with_as_much_shared_the_focus_goes_to_the_first_pane() {
        let mut tree = PaneTree::new(1);
        tree.split(2, Some(Direction::Right), WIDE, 0.0, any)
            .unwrap();
        tree.split(3, Some(Direction::Down), WIDE, 0.0, any)
            .unwrap();
        tree.focus(1);
        assert_eq!(tree.neighbor(WIDE, 0.0, Side::Right), Some(2));
    }

    #[test]
    fn the_line_between_two_panes_is_grabbed_in_the_gap_or_near_it() {
        let mut tree = PaneTree::new(1);
        tree.split(2, Some(Direction::Right), WIDE, 8.0, any)
            .unwrap();
        let at = |x, y, gap| tree.divider_at(WIDE, gap, (x, y), 3.0);
        // The line is at x = 800, in the middle of the gap from 796 to 804.
        let line = at(800.0, 500.0, 8.0).unwrap();
        assert_eq!(line.direction(), Direction::Right);
        assert!(at(796.0, 500.0, 8.0).is_some());
        assert!(at(804.0, 500.0, 8.0).is_some());
        assert!(at(806.0, 500.0, 8.0).is_none());
        assert!(at(400.0, 500.0, 8.0).is_none());
        // Without a gap, 3 points either side.
        assert!(at(797.0, 500.0, 0.0).is_some());
        assert!(at(795.0, 500.0, 0.0).is_none());
    }

    #[test]
    fn where_two_lines_meet_the_inner_one_is_grabbed() {
        let tree = spiral(0.0);
        // 1 | (2 / (3 | 4)): the line under 2 is at y = 500 from x = 800.
        let inner = tree.divider_at(WIDE, 0.0, (801.0, 500.0), 3.0).unwrap();
        assert_eq!(inner.direction(), Direction::Down);
        let outer = tree.divider_at(WIDE, 0.0, (800.0, 200.0), 3.0).unwrap();
        assert_eq!(outer.direction(), Direction::Right);
        // The line between 3 and 4 runs only in the bottom half.
        assert!(tree.divider_at(WIDE, 0.0, (1200.0, 200.0), 3.0).is_none());
        assert_eq!(
            tree.divider_at(WIDE, 0.0, (1200.0, 700.0), 3.0)
                .map(|line| line.direction()),
            Some(Direction::Right)
        );
    }

    #[test]
    fn dragging_a_line_resizes_the_panes_on_both_sides() {
        let mut tree = spiral(0.0);
        let line = tree.divider_at(WIDE, 0.0, (800.0, 200.0), 3.0).unwrap();
        assert!(tree.drag(&line, WIDE, 0.0, 600.0, any));
        assert_eq!(
            rects(&tree),
            vec![
                (1, Rect::new(0.0, 0.0, 600.0, 1000.0)),
                (2, Rect::new(600.0, 0.0, 1000.0, 500.0)),
                (3, Rect::new(600.0, 500.0, 500.0, 500.0)),
                (4, Rect::new(1100.0, 500.0, 500.0, 500.0)),
            ]
        );
        // The same place again changes nothing.
        assert!(!tree.drag(&line, WIDE, 0.0, 600.0, any));
        // The proportion stays when the area changes.
        let half = Rect::new(0.0, 0.0, 800.0, 500.0);
        assert_eq!(
            tree.rects(half, 0.0)[0].1,
            Rect::new(0.0, 0.0, 300.0, 500.0)
        );
    }

    #[test]
    fn a_line_stops_where_a_pane_would_be_too_small() {
        let mut tree = spiral(0.0);
        let wide_enough = |rect: Rect| rect.width >= 200.0;
        let line = tree.divider_at(WIDE, 0.0, (800.0, 200.0), 3.0).unwrap();
        // 3 and 4 share the right part: it cannot be less than 400 wide.
        assert!(tree.drag(&line, WIDE, 0.0, 1500.0, wide_enough));
        let left = rects(&tree)[0].1.width;
        assert!((1199.0..=1200.0).contains(&left), "{left}");
        // And 1 not less than 200.
        assert!(tree.drag(&line, WIDE, 0.0, 10.0, wide_enough));
        let left = rects(&tree)[0].1.width;
        assert!((200.0..=201.0).contains(&left), "{left}");
    }

    #[test]
    fn the_lines_of_a_pane_are_those_of_its_edges_nearest_the_pointer() {
        let tree = spiral(0.0);
        let line = |id, point| {
            tree.edge_dividers(id, WIDE, 0.0, point).map(|divider| {
                divider.and_then(|divider| tree.divider_position(&divider, WIDE, 0.0))
            })
        };
        // 3 is at 800..1200 × 500..1000: near its left edge and its top one.
        assert_eq!(line(3, (850.0, 550.0)), [Some(800.0), Some(500.0)]);
        // Near its right edge; its bottom is the edge of the area: the top one.
        assert_eq!(line(3, (1150.0, 950.0)), [Some(1200.0), Some(500.0)]);
        // 1 takes the whole height and only has a line on its right.
        assert_eq!(line(1, (10.0, 10.0)), [Some(800.0), None]);
        assert_eq!(
            PaneTree::new(1).edge_dividers(1, WIDE, 0.0, (1.0, 1.0)),
            [None, None]
        );
    }
}
