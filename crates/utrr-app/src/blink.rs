use std::time::{Duration, Instant};

/// How long the cursor stays on and off while it blinks.
pub const BLINK_INTERVAL: Duration = Duration::from_millis(530);

/// The blink phase of the cursor and when it flips next.
///
/// It takes the current time as an argument instead of reading the clock, so it can be
/// tested without waiting. It only knows about time: whether the cursor should blink at
/// all (visible, blinking, window focused) is decided by the caller.
#[derive(Clone, Copy, Debug)]
pub struct Blink {
    interval: Duration,
    on: bool,
    next: Instant,
}

impl Blink {
    /// Starts in the "on" phase.
    pub fn new(interval: Duration, now: Instant) -> Self {
        Self {
            interval,
            on: true,
            next: now + interval,
        }
    }

    /// Whether the cursor is in the "on" phase.
    pub fn is_on(&self) -> bool {
        self.on
    }

    /// Goes back to the "on" phase and restarts the interval, so the cursor does not
    /// blink while the user types or the program writes.
    pub fn reset(&mut self, now: Instant) {
        self.on = true;
        self.next = now + self.interval;
    }

    /// Flips the phase if the interval has elapsed. Returns whether it flipped.
    ///
    /// A long gap (for example after the computer slept) flips it once, not once per
    /// missed interval.
    pub fn tick(&mut self, now: Instant) -> bool {
        if now < self.next {
            return false;
        }
        self.on = !self.on;
        self.next = now + self.interval;
        true
    }

    /// When the event loop must wake up next, or `None` when the cursor is not blinking
    /// (`active` is false) and nothing needs a timer.
    pub fn deadline(&self, active: bool) -> Option<Instant> {
        active.then_some(self.next)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INTERVAL: Duration = Duration::from_millis(500);

    fn blink() -> (Blink, Instant) {
        let start = Instant::now();
        (Blink::new(INTERVAL, start), start)
    }

    #[test]
    fn it_starts_on() {
        assert!(blink().0.is_on());
    }

    #[test]
    fn it_does_not_flip_before_the_interval() {
        let (mut blink, start) = blink();
        assert!(!blink.tick(start));
        assert!(!blink.tick(start + INTERVAL - Duration::from_millis(1)));
        assert!(blink.is_on());
    }

    #[test]
    fn it_flips_at_every_interval() {
        let (mut blink, start) = blink();
        assert!(blink.tick(start + INTERVAL));
        assert!(!blink.is_on());
        assert!(!blink.tick(start + INTERVAL + Duration::from_millis(10)));
        assert!(blink.tick(start + INTERVAL * 2));
        assert!(blink.is_on());
    }

    #[test]
    fn a_long_gap_flips_only_once() {
        let (mut blink, start) = blink();
        assert!(blink.tick(start + INTERVAL * 10 + Duration::from_millis(1)));
        assert!(!blink.is_on());
        assert!(!blink.tick(start + INTERVAL * 10 + Duration::from_millis(2)));
    }

    #[test]
    fn reset_turns_it_on_and_restarts_the_interval() {
        let (mut blink, start) = blink();
        assert!(blink.tick(start + INTERVAL));
        assert!(!blink.is_on());

        let later = start + INTERVAL + Duration::from_millis(300);
        blink.reset(later);
        assert!(blink.is_on());
        assert!(!blink.tick(later + INTERVAL - Duration::from_millis(1)));
        assert!(blink.tick(later + INTERVAL));
    }

    #[test]
    fn typing_keeps_the_cursor_on() {
        // A key every 200 ms never lets the 500 ms interval elapse.
        let (mut blink, start) = blink();
        for step in 1..=20u32 {
            let now = start + Duration::from_millis(200) * step;
            blink.reset(now);
            assert!(!blink.tick(now));
            assert!(blink.is_on());
        }
    }

    #[test]
    fn there_is_a_deadline_only_while_it_blinks() {
        let (blink, start) = blink();
        assert_eq!(blink.deadline(true), Some(start + INTERVAL));
        assert_eq!(blink.deadline(false), None);
    }

    #[test]
    fn the_deadline_follows_a_reset() {
        let (mut blink, start) = blink();
        let later = start + Duration::from_millis(300);
        blink.reset(later);
        assert_eq!(blink.deadline(true), Some(later + INTERVAL));
    }
}
