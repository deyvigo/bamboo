//! The scroll of the tab bar and of the sidebar, which glides to where it is sent.

use std::time::{Duration, Instant};

/// How long the bar takes to get where it is sent.
pub const BAR_SCROLL_DURATION: Duration = Duration::from_millis(150);
/// How often the bar is drawn while it moves.
pub const BAR_SCROLL_FRAME: Duration = Duration::from_millis(8);

/// How far the row of tabs is scrolled, in pixels: a value on its way from `from` to
/// `to`, with a cubic ease out.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BarScroll {
    from: f32,
    to: f32,
    start: Option<Instant>,
}

impl Default for BarScroll {
    fn default() -> Self {
        Self::at(0.0)
    }
}

impl BarScroll {
    /// A scroll that stays at `value`.
    pub fn at(value: f32) -> Self {
        Self {
            from: value,
            to: value,
            start: None,
        }
    }

    /// Where the scroll is at `now`.
    pub fn value(&self, now: Instant) -> f32 {
        let Some(start) = self.start else {
            return self.to;
        };
        let t = now.duration_since(start).as_secs_f32() / BAR_SCROLL_DURATION.as_secs_f32();
        if t >= 1.0 {
            return self.to;
        }
        let eased = 1.0 - (1.0 - t).powi(3);
        self.from + (self.to - self.from) * eased
    }

    /// Where it is going.
    pub fn target(&self) -> f32 {
        self.to
    }

    /// Glides from where it is at `now` to `to`.
    pub fn animate_to(&mut self, to: f32, now: Instant) {
        if to == self.to {
            return;
        }
        self.from = self.value(now);
        self.to = to;
        self.start = Some(now);
    }

    /// Goes to `value` at once, stopping any glide.
    pub fn jump(&mut self, value: f32) {
        *self = Self::at(value);
    }

    /// Whether it is still on its way at `now`. Once there, it stays still.
    pub fn moving(&mut self, now: Instant) -> bool {
        match self.start {
            Some(start) if now.duration_since(start) < BAR_SCROLL_DURATION => true,
            Some(_) => {
                self.jump(self.to);
                false
            }
            None => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_glides_fast_then_slow_and_arrives() {
        let now = Instant::now();
        let mut scroll = BarScroll::at(0.0);
        scroll.animate_to(100.0, now);
        assert_eq!(scroll.value(now), 0.0);
        let half = scroll.value(now + BAR_SCROLL_DURATION / 2);
        assert!((87.0..88.0).contains(&half), "{half}: an ease out");
        assert_eq!(scroll.value(now + BAR_SCROLL_DURATION), 100.0);
        assert!(scroll.moving(now));
        assert!(!scroll.moving(now + BAR_SCROLL_DURATION));
        assert_eq!(scroll.value(now), 100.0, "it stays there");
    }

    #[test]
    fn a_new_target_starts_from_where_it_is() {
        let now = Instant::now();
        let mut scroll = BarScroll::at(0.0);
        scroll.animate_to(100.0, now);
        let later = now + BAR_SCROLL_DURATION / 2;
        let there = scroll.value(later);
        scroll.animate_to(0.0, later);
        assert_eq!(scroll.value(later), there);
        assert_eq!(scroll.target(), 0.0);
    }

    #[test]
    fn a_jump_stops_the_glide() {
        let now = Instant::now();
        let mut scroll = BarScroll::at(0.0);
        scroll.animate_to(100.0, now);
        scroll.jump(40.0);
        assert_eq!(scroll.value(now), 40.0);
        assert!(!scroll.moving(now));
    }
}
