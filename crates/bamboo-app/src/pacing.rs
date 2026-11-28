//! At most one frame per refresh of the screen (H12.1 R9). The surface presents without
//! waiting for vsync, so Bamboo paces itself: a frame asked for sooner waits until its
//! time, unless it is urgent (the echo of a typed key, a new size).

use std::time::{Duration, Instant};

/// The refresh of a screen that does not tell its own.
pub const DEFAULT_INTERVAL: Duration = Duration::from_nanos(16_666_667);

/// The time between two refreshes of a screen of `millihertz`.
pub fn interval(millihertz: Option<u32>) -> Duration {
    match millihertz {
        Some(rate) if rate >= 1000 => Duration::from_nanos(1_000_000_000_000 / u64::from(rate)),
        _ => DEFAULT_INTERVAL,
    }
}

/// When the last frame was presented, and the frame waiting for its time.
#[derive(Debug)]
pub struct FramePacer {
    interval: Duration,
    last: Option<Instant>,
    due: Option<Instant>,
}

impl Default for FramePacer {
    fn default() -> Self {
        Self {
            interval: DEFAULT_INTERVAL,
            last: None,
            due: None,
        }
    }
}

impl FramePacer {
    pub fn set_interval(&mut self, interval: Duration) {
        self.interval = interval;
    }

    /// Whether a frame may be drawn at `now`. If not, it is due when one refresh has
    /// passed since the last one.
    pub fn may_draw(&mut self, now: Instant, urgent: bool) -> bool {
        match self.last {
            Some(last) if !urgent && now < last + self.interval => {
                self.due = Some(last + self.interval);
                false
            }
            _ => {
                self.due = None;
                true
            }
        }
    }

    /// A frame was presented at `now`.
    pub fn presented(&mut self, now: Instant) {
        self.last = Some(now);
        self.due = None;
    }

    /// When the frame waiting is due, for the event loop to wake up.
    pub fn deadline(&self) -> Option<Instant> {
        self.due
    }

    /// Whether the frame waiting is due at `now`; it is then no longer waiting.
    pub fn take_due(&mut self, now: Instant) -> bool {
        if self.due.is_some_and(|due| now >= due) {
            self.due = None;
            true
        } else {
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: Duration = Duration::from_millis(1);

    #[test]
    fn the_interval_follows_the_screen() {
        assert_eq!(interval(Some(120_000)), Duration::from_nanos(8_333_333));
        assert_eq!(interval(Some(60_000)), Duration::from_nanos(16_666_666));
        assert_eq!(interval(None), DEFAULT_INTERVAL);
        assert_eq!(interval(Some(0)), DEFAULT_INTERVAL);
    }

    #[test]
    fn a_frame_sooner_than_a_refresh_waits_for_its_time() {
        let start = Instant::now();
        let mut pacer = FramePacer::default();
        pacer.set_interval(16 * MS);
        assert!(pacer.may_draw(start, false), "the first frame draws");
        pacer.presented(start);
        assert!(!pacer.may_draw(start + 5 * MS, false));
        assert_eq!(pacer.deadline(), Some(start + 16 * MS));
        assert!(!pacer.take_due(start + 10 * MS));
        assert!(pacer.take_due(start + 16 * MS));
        assert_eq!(pacer.deadline(), None);
        assert!(pacer.may_draw(start + 16 * MS, false));
    }

    #[test]
    fn an_urgent_frame_draws_at_once() {
        let start = Instant::now();
        let mut pacer = FramePacer::default();
        pacer.presented(start);
        assert!(!pacer.may_draw(start + MS, false));
        assert!(pacer.may_draw(start + 2 * MS, true));
        assert_eq!(pacer.deadline(), None, "nothing is left waiting");
    }
}
