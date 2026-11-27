//! How wide the sidebar is: from folded, a column of icons, to its full width, gliding
//! between the two and following the pointer while its edge is dragged.

use std::time::{Duration, Instant};

/// How far from the edge of the sidebar the pointer can grab it, in points.
pub const SIDEBAR_EDGE_GRAB_PT: f32 = 3.0;

/// Whether `x` is close enough to the edge of a sidebar `width` wide to drag it. In
/// pixels; `scale` is pixels per point.
pub fn on_sidebar_edge(x: f32, width: f32, scale: f32) -> bool {
    (x - width).abs() <= SIDEBAR_EDGE_GRAB_PT * scale
}

/// The width of the sidebar, in points, and where it is going.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SidebarWidth {
    min: f32,
    max: f32,
    /// Where a glide started, from what width and for how long.
    from: f32,
    start: Option<Instant>,
    duration: Duration,
    target: f32,
    /// The width unfolding goes back to: the maximum, or where the last drag of the edge
    /// left it above the minimum.
    expanded: f32,
}

impl SidebarWidth {
    /// A sidebar unfolded, at `max`, that folds down to `min`.
    pub fn new(min: f32, max: f32) -> Self {
        let min = min.min(max);
        Self {
            min,
            max,
            from: max,
            start: None,
            duration: Duration::ZERO,
            target: max,
            expanded: max,
        }
    }

    /// A sidebar folded, at `min`, that unfolds up to `max`: the way it starts.
    pub fn new_folded(min: f32, max: f32) -> Self {
        let mut width = Self::new(min, max);
        width.from = width.min;
        width.target = width.min;
        width
    }

    pub fn min(&self) -> f32 {
        self.min
    }

    pub fn max(&self) -> f32 {
        self.max
    }

    /// The width it is going to.
    pub fn target(&self) -> f32 {
        self.target
    }

    /// The width at `now`: between where it started and its target, slowing down at
    /// the end.
    pub fn value(&self, now: Instant) -> f32 {
        let Some(start) = self.start else {
            return self.target;
        };
        let t = now.duration_since(start).as_secs_f32() / self.duration.as_secs_f32();
        if t >= 1.0 || self.duration.is_zero() {
            return self.target;
        }
        let eased = 1.0 - (1.0 - t).powi(3);
        self.from + (self.target - self.from) * eased
    }

    /// Whether it is still gliding at `now`.
    pub fn animating(&self, now: Instant) -> bool {
        self.start
            .is_some_and(|start| now.duration_since(start) < self.duration)
    }

    /// Ends a glide that is over, so [`SidebarWidth::animating`] stays false. Returns
    /// whether one just ended.
    pub fn settle(&mut self, now: Instant) -> bool {
        if self.start.is_some() && !self.animating(now) {
            self.start = None;
            return true;
        }
        false
    }

    /// Whether it is folded, or folding.
    pub fn folded(&self) -> bool {
        self.target <= self.min
    }

    /// Glides from where it is at `now` to `width`, within the limits, in `duration`;
    /// with no duration it is there at once.
    pub fn animate_to(&mut self, width: f32, now: Instant, duration: Duration) {
        let width = width.clamp(self.min, self.max);
        self.from = self.value(now);
        self.target = width;
        self.duration = duration;
        self.start = (!duration.is_zero() && self.from != width).then_some(now);
    }

    /// Folds it if it is not, and unfolds it to its last width otherwise.
    pub fn toggle(&mut self, now: Instant, duration: Duration) {
        let width = if self.folded() {
            self.expanded
        } else {
            self.min
        };
        self.animate_to(width, now, duration);
    }

    /// Puts it at `width`, within the limits, at once: the edge being dragged.
    pub fn set(&mut self, width: f32) {
        self.animate_to(width, Instant::now(), Duration::ZERO);
    }

    /// The edge was let go: a width above the minimum is the one unfolding goes back to
    /// from now on. The widths it went through while dragged are not.
    pub fn release(&mut self) {
        if self.target > self.min {
            self.expanded = self.target;
        }
    }

    /// Changes the limits, as when the tab bar changes height; the width stays within.
    pub fn set_limits(&mut self, min: f32, max: f32) {
        let min = min.min(max);
        self.min = min;
        self.max = max;
        self.target = self.target.clamp(min, max);
        self.from = self.from.clamp(min, max);
        self.expanded = self.expanded.clamp(min, max);
        if self.expanded <= min {
            self.expanded = max;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: Duration = Duration::from_millis(1);

    #[test]
    fn it_starts_unfolded_and_folds_to_the_minimum_gliding() {
        let start = Instant::now();
        let mut width = SidebarWidth::new(36.0, 200.0);
        assert_eq!(width.value(start), 200.0);
        assert!(!width.folded());
        width.toggle(start, 150 * MS);
        assert!(width.folded());
        assert!(width.animating(start + 10 * MS));
        // Halfway in time it has done 1 − 0.5³ = 87.5 % of the way.
        assert_eq!(width.value(start + 75 * MS), 200.0 - 164.0 * 0.875);
        assert_eq!(width.value(start + 150 * MS), 36.0);
        assert!(!width.animating(start + 150 * MS));
        assert!(width.settle(start + 150 * MS));
        assert!(!width.settle(start + 151 * MS));
    }

    #[test]
    fn it_can_start_folded_and_then_unfolds_to_the_maximum() {
        let start = Instant::now();
        let mut width = SidebarWidth::new_folded(36.0, 200.0);
        assert_eq!(width.value(start), 36.0);
        assert!(width.folded());
        assert!(!width.animating(start));
        width.toggle(start, Duration::ZERO);
        assert_eq!(width.value(start), 200.0);
        assert!(!width.folded());
    }

    #[test]
    fn unfolding_goes_back_to_the_last_width_above_the_minimum() {
        let start = Instant::now();
        let mut width = SidebarWidth::new(36.0, 200.0);
        width.set(120.0);
        width.release();
        width.toggle(start, Duration::ZERO);
        assert_eq!(width.value(start), 36.0);
        width.toggle(start, Duration::ZERO);
        assert_eq!(width.value(start), 120.0);
        // Dragged down past the minimum, through widths above it: they do not count, only
        // where the edge is let go.
        for x in [100.0, 60.0, 40.0, 10.0] {
            width.set(x);
        }
        width.release();
        assert_eq!(width.value(start), 36.0);
        assert!(width.folded());
        width.toggle(start, Duration::ZERO);
        assert_eq!(width.value(start), 120.0);
    }

    #[test]
    fn a_toggle_while_gliding_turns_back_from_where_it_is() {
        let start = Instant::now();
        let mut width = SidebarWidth::new(36.0, 200.0);
        width.toggle(start, 100 * MS);
        let middle = start + 50 * MS;
        let there = width.value(middle);
        width.toggle(middle, 100 * MS);
        assert_eq!(width.value(middle), there);
        assert_eq!(width.target(), 200.0);
        assert_eq!(width.value(middle + 100 * MS), 200.0);
    }

    #[test]
    fn without_a_duration_it_jumps() {
        let start = Instant::now();
        let mut width = SidebarWidth::new(36.0, 200.0);
        width.toggle(start, Duration::ZERO);
        assert!(!width.animating(start));
        assert_eq!(width.value(start), 36.0);
    }

    #[test]
    fn the_width_stays_within_the_limits() {
        let mut width = SidebarWidth::new(36.0, 200.0);
        width.set(500.0);
        assert_eq!(width.target(), 200.0);
        width.set_limits(40.0, 100.0);
        assert_eq!(width.target(), 100.0);
        width.set(0.0);
        assert_eq!(width.target(), 40.0);
    }

    #[test]
    fn the_edge_is_grabbed_within_three_points() {
        // At a scale of 2, 6 pixels on each side of the edge.
        assert!(on_sidebar_edge(400.0, 400.0, 2.0));
        assert!(on_sidebar_edge(394.0, 400.0, 2.0));
        assert!(on_sidebar_edge(406.0, 400.0, 2.0));
        assert!(!on_sidebar_edge(407.0, 400.0, 2.0));
        assert!(!on_sidebar_edge(393.0, 400.0, 2.0));
    }
}
