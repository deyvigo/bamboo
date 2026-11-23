use std::time::{Duration, Instant};

/// How long the cursor stays on and off while it blinks.
pub const BLINK_INTERVAL: Duration = Duration::from_millis(530);

/// How long without activity (keys, output, focus) before the cursor stops blinking and
/// stays on. `None` blinks forever. Presenting a frame every interval keeps the GPU's
/// working memory resident (about 42 MB), so the configuration file will let the user
/// set a timeout (`cursor-blink-timeout`).
pub const BLINK_TIMEOUT: Option<Duration> = None;

/// The blink phase of the cursor, when it flips next and, optionally, when it gives up.
///
/// It takes the current time as an argument instead of reading the clock, so it can be
/// tested without waiting. It only knows about time: whether the cursor should blink at
/// all (visible, blinking, window focused) is decided by the caller.
#[derive(Clone, Copy, Debug)]
pub struct Blink {
    interval: Duration,
    timeout: Option<Duration>,
    on: bool,
    next: Instant,
    last_activity: Instant,
}

impl Blink {
    /// Starts in the "on" phase, with activity just now.
    pub fn new(interval: Duration, timeout: Option<Duration>, now: Instant) -> Self {
        Self {
            interval,
            timeout,
            on: true,
            next: now + interval,
            last_activity: now,
        }
    }

    /// Whether the cursor is in the "on" phase.
    pub fn is_on(&self) -> bool {
        self.on
    }

    /// Registers activity: goes back to the "on" phase and restarts both the interval
    /// and the inactivity timeout, so the cursor does not blink while the user types or
    /// the program writes, and blinks again after it had stopped.
    pub fn reset(&mut self, now: Instant) {
        self.on = true;
        self.next = now + self.interval;
        self.last_activity = now;
    }

    /// Whether the cursor has gone without activity for the whole timeout. Never true
    /// without a timeout.
    pub fn expired(&self, now: Instant) -> bool {
        self.timeout
            .is_some_and(|timeout| now >= self.last_activity + timeout)
    }

    /// Leaves the cursor on without registering activity. Returns whether the phase
    /// changed, which means the cursor must be redrawn.
    pub fn settle(&mut self) -> bool {
        !std::mem::replace(&mut self.on, true)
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

    /// When the event loop must wake up next: the next flip or the end of the timeout,
    /// whichever comes first. `None` when the cursor does not blink (`active` is false)
    /// or has already timed out, so nothing needs a timer.
    pub fn deadline(&self, active: bool, now: Instant) -> Option<Instant> {
        if !active || self.expired(now) {
            return None;
        }
        Some(match self.timeout {
            Some(timeout) => self.next.min(self.last_activity + timeout),
            None => self.next,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INTERVAL: Duration = Duration::from_millis(500);
    const TIMEOUT: Duration = Duration::from_secs(5);

    fn blink() -> (Blink, Instant) {
        let start = Instant::now();
        (Blink::new(INTERVAL, Some(TIMEOUT), start), start)
    }

    fn forever() -> (Blink, Instant) {
        let start = Instant::now();
        (Blink::new(INTERVAL, None, start), start)
    }

    fn ms(value: u64) -> Duration {
        Duration::from_millis(value)
    }

    #[test]
    fn it_starts_on_and_not_expired() {
        let (blink, start) = blink();
        assert!(blink.is_on());
        assert!(!blink.expired(start));
    }

    #[test]
    fn it_does_not_flip_before_the_interval() {
        let (mut blink, start) = blink();
        assert!(!blink.tick(start));
        assert!(!blink.tick(start + INTERVAL - ms(1)));
        assert!(blink.is_on());
    }

    #[test]
    fn it_flips_at_every_interval() {
        let (mut blink, start) = blink();
        assert!(blink.tick(start + INTERVAL));
        assert!(!blink.is_on());
        assert!(!blink.tick(start + INTERVAL + ms(10)));
        assert!(blink.tick(start + INTERVAL * 2));
        assert!(blink.is_on());
    }

    #[test]
    fn a_long_gap_flips_only_once() {
        let (mut blink, start) = blink();
        assert!(blink.tick(start + INTERVAL * 10 + ms(1)));
        assert!(!blink.is_on());
        assert!(!blink.tick(start + INTERVAL * 10 + ms(2)));
    }

    #[test]
    fn reset_turns_it_on_and_restarts_the_interval() {
        let (mut blink, start) = blink();
        assert!(blink.tick(start + INTERVAL));
        assert!(!blink.is_on());

        let later = start + INTERVAL + ms(300);
        blink.reset(later);
        assert!(blink.is_on());
        assert!(!blink.tick(later + INTERVAL - ms(1)));
        assert!(blink.tick(later + INTERVAL));
    }

    #[test]
    fn typing_keeps_the_cursor_on_and_never_lets_it_expire() {
        // A key every 200 ms never lets the 500 ms interval elapse, nor the timeout.
        let (mut blink, start) = blink();
        for step in 1..=100u32 {
            let now = start + ms(200) * step;
            blink.reset(now);
            assert!(!blink.tick(now));
            assert!(blink.is_on());
            assert!(!blink.expired(now));
        }
    }

    #[test]
    fn it_expires_after_the_timeout_without_activity() {
        let (blink, start) = blink();
        assert!(!blink.expired(start + TIMEOUT - ms(1)));
        assert!(blink.expired(start + TIMEOUT));
        assert!(blink.expired(start + TIMEOUT * 3));
    }

    #[test]
    fn activity_restarts_the_timeout() {
        let (mut blink, start) = blink();
        let activity = start + TIMEOUT - ms(1);
        blink.reset(activity);
        assert!(!blink.expired(start + TIMEOUT));
        assert!(!blink.expired(activity + TIMEOUT - ms(1)));
        assert!(blink.expired(activity + TIMEOUT));
    }

    #[test]
    fn activity_after_expiring_blinks_again() {
        let (mut blink, start) = blink();
        let late = start + TIMEOUT * 2;
        assert!(blink.expired(late));
        assert_eq!(blink.deadline(true, late), None);
        blink.reset(late);
        assert!(!blink.expired(late));
        assert_eq!(blink.deadline(true, late), Some(late + INTERVAL));
    }

    #[test]
    fn settle_turns_it_on_without_counting_as_activity() {
        let (mut blink, start) = blink();
        assert!(blink.tick(start + INTERVAL));
        assert!(!blink.is_on());
        assert!(blink.settle(), "the phase changed, so a redraw is needed");
        assert!(blink.is_on());
        assert!(!blink.settle(), "already on");
        assert!(blink.expired(start + TIMEOUT), "settling is not activity");
    }

    #[test]
    fn there_is_a_deadline_only_while_it_blinks() {
        let (blink, start) = blink();
        assert_eq!(blink.deadline(true, start), Some(start + INTERVAL));
        assert_eq!(blink.deadline(false, start), None);
    }

    #[test]
    fn the_deadline_follows_a_reset() {
        let (mut blink, start) = blink();
        let later = start + ms(300);
        blink.reset(later);
        assert_eq!(blink.deadline(true, later), Some(later + INTERVAL));
    }

    #[test]
    fn the_deadline_is_the_end_of_the_timeout_when_it_comes_first() {
        // The next flip would be at 5300 ms but the timeout ends at 5000 ms.
        let (mut blink, start) = blink();
        assert!(blink.tick(start + ms(4800)));
        assert_eq!(
            blink.deadline(true, start + ms(4800)),
            Some(start + TIMEOUT)
        );
    }

    #[test]
    fn there_is_no_deadline_once_it_expired() {
        let (blink, start) = blink();
        assert_eq!(blink.deadline(true, start + TIMEOUT), None);
    }

    #[test]
    fn without_a_timeout_it_blinks_forever() {
        let (mut blink, start) = forever();
        let far = start + Duration::from_secs(86_400);
        assert!(!blink.expired(far));
        let flips = (1..=1000u32)
            .filter(|step| blink.tick(start + INTERVAL * *step))
            .count();
        assert_eq!(flips, 1000);
        let now = start + INTERVAL * 1000;
        assert_eq!(blink.deadline(true, now), Some(now + INTERVAL));
    }

    #[test]
    fn the_app_blinks_forever_by_default() {
        assert_eq!(BLINK_TIMEOUT, None);
    }
}
