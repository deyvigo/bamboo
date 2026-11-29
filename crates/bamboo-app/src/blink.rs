use std::time::{Duration, Instant};

/// How long the cursor stays on and off while it blinks.
pub const BLINK_INTERVAL: Duration = Duration::from_millis(530);

/// How long a change of phase takes with the expand style: the cursor shrinks or grows
/// during it and stays still the rest of the phase.
pub const EXPAND_TRANSITION: Duration = Duration::from_millis(150);

/// How often the loop wakes up to draw a frame while the cursor is animating.
pub const FRAME_INTERVAL: Duration = Duration::from_millis(16);

/// How long without activity (keys, output, focus) before the cursor stops blinking and
/// stays on. `None` blinks forever. On macOS an idle cursor blinks in a layer of its own
/// without frames (H12.6); elsewhere presenting a frame every interval keeps the GPU's
/// working memory resident, which a timeout (`cursor-blink-timeout`) would release.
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
    /// How long a flip takes to show; zero flips at once.
    transition: Duration,
    on: bool,
    next: Instant,
    last_activity: Instant,
    /// When the phase last flipped, while its transition may still be running.
    last_flip: Option<Instant>,
}

impl Blink {
    /// Starts in the "on" phase, with activity just now.
    pub fn new(
        interval: Duration,
        timeout: Option<Duration>,
        transition: Duration,
        now: Instant,
    ) -> Self {
        Self {
            interval,
            timeout,
            transition,
            on: true,
            next: now + interval,
            last_activity: now,
            last_flip: None,
        }
    }

    /// Whether the cursor is in the "on" phase. The app draws [`Self::level`]; it reads
    /// this to hand the cursor to its layer when it goes off (H12.6).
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
        // Full size at once, without a transition.
        self.last_flip = None;
    }

    /// Whether the cursor has gone without activity for the whole timeout. Never true
    /// without a timeout.
    pub fn expired(&self, now: Instant) -> bool {
        self.timeout
            .is_some_and(|timeout| now >= self.last_activity + timeout)
    }

    /// Changes how long a flip takes to show, for a new blink style. The caller resets
    /// the blink afterwards, so a transition of the old style does not run on.
    pub fn set_transition(&mut self, transition: Duration) {
        self.transition = transition;
    }

    /// Leaves the cursor on without registering activity. Returns whether the phase
    /// changed, which means the cursor must be redrawn.
    pub fn settle(&mut self) -> bool {
        self.last_flip = None;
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
        self.last_flip = Some(now);
        true
    }

    /// How much of the cursor shows, from 0 (hidden) to 1 (full size). Without a
    /// transition it is 1 while on and 0 while off. With one, it follows a smooth curve
    /// during the transition that starts at each flip.
    pub fn level(&self, now: Instant) -> f32 {
        let target = if self.on { 1.0 } else { 0.0 };
        let Some(flip) = self.last_flip else {
            return target;
        };
        if self.transition.is_zero() {
            return target;
        }
        let progress = (now.saturating_duration_since(flip).as_secs_f32()
            / self.transition.as_secs_f32())
        .min(1.0);
        // Smoothstep: slow at both ends.
        let eased = progress * progress * (3.0 - 2.0 * progress);
        if self.on { eased } else { 1.0 - eased }
    }

    /// Whether a transition is still running.
    pub fn animating(&self, now: Instant) -> bool {
        self.last_flip
            .is_some_and(|flip| now.saturating_duration_since(flip) < self.transition)
    }

    /// When the event loop must wake up next: the next flip or the end of the timeout,
    /// whichever comes first, or the next frame while a transition is running. `None` when the cursor does not blink (`active` is false)
    /// or has already timed out, so nothing needs a timer.
    pub fn deadline(&self, active: bool, now: Instant) -> Option<Instant> {
        if !active || self.expired(now) {
            return None;
        }
        let wake = match self.timeout {
            Some(timeout) => self.next.min(self.last_activity + timeout),
            None => self.next,
        };
        Some(if self.animating(now) {
            wake.min(now + FRAME_INTERVAL)
        } else {
            wake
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
        (
            Blink::new(INTERVAL, Some(TIMEOUT), Duration::ZERO, start),
            start,
        )
    }

    fn forever() -> (Blink, Instant) {
        let start = Instant::now();
        (Blink::new(INTERVAL, None, Duration::ZERO, start), start)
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

    const TRANSITION: Duration = Duration::from_millis(100);

    fn expanding() -> (Blink, Instant) {
        let start = Instant::now();
        (Blink::new(INTERVAL, None, TRANSITION, start), start)
    }

    #[test]
    fn without_a_transition_the_level_is_on_or_off() {
        let (mut blink, start) = blink();
        assert_eq!(blink.level(start), 1.0);
        assert!(blink.tick(start + INTERVAL));
        assert_eq!(blink.level(start + INTERVAL), 0.0);
        assert!(!blink.animating(start + INTERVAL));
    }

    #[test]
    fn the_level_is_full_before_the_first_flip() {
        let (blink, start) = expanding();
        assert_eq!(blink.level(start), 1.0);
        assert!(!blink.animating(start));
    }

    #[test]
    fn a_flip_off_shrinks_the_cursor_during_the_transition() {
        let (mut blink, start) = expanding();
        let flip = start + INTERVAL;
        assert!(blink.tick(flip));
        assert_eq!(blink.level(flip), 1.0, "it starts at full size");
        assert!(blink.animating(flip));
        let middle = blink.level(flip + TRANSITION / 2);
        assert!((middle - 0.5).abs() < 1e-6, "{middle}");
        assert_eq!(blink.level(flip + TRANSITION), 0.0);
        assert!(!blink.animating(flip + TRANSITION));
        assert_eq!(blink.level(flip + INTERVAL / 2), 0.0, "still while off");
    }

    #[test]
    fn a_flip_on_grows_the_cursor_during_the_transition() {
        let (mut blink, start) = expanding();
        assert!(blink.tick(start + INTERVAL));
        let flip = start + INTERVAL * 2;
        assert!(blink.tick(flip));
        assert_eq!(blink.level(flip), 0.0, "it starts hidden");
        let middle = blink.level(flip + TRANSITION / 2);
        assert!((middle - 0.5).abs() < 1e-6, "{middle}");
        assert_eq!(blink.level(flip + TRANSITION), 1.0);
    }

    #[test]
    fn the_level_never_goes_backwards_during_a_transition() {
        let (mut blink, start) = expanding();
        assert!(blink.tick(start + INTERVAL));
        let flip = start + INTERVAL * 2;
        assert!(blink.tick(flip));
        let mut previous = -1.0;
        for step in 0..=20u32 {
            let level = blink.level(flip + TRANSITION * step / 20);
            assert!(level >= previous, "step {step}");
            assert!((0.0..=1.0).contains(&level));
            previous = level;
        }
    }

    #[test]
    fn activity_cancels_the_transition() {
        let (mut blink, start) = expanding();
        let flip = start + INTERVAL;
        assert!(blink.tick(flip));
        let now = flip + TRANSITION / 2;
        blink.reset(now);
        assert_eq!(blink.level(now), 1.0);
        assert!(!blink.animating(now));
    }

    #[test]
    fn it_wakes_up_every_frame_during_a_transition_and_only_at_the_flip_after_it() {
        let (mut blink, start) = expanding();
        let flip = start + INTERVAL;
        assert!(blink.tick(flip));
        assert_eq!(blink.deadline(true, flip), Some(flip + FRAME_INTERVAL));
        let after = flip + TRANSITION;
        assert_eq!(blink.deadline(true, after), Some(flip + INTERVAL));
        assert_eq!(blink.deadline(false, flip), None);
    }

    #[test]
    fn a_new_transition_takes_effect_after_a_reset() {
        let (mut blink, start) = blink();
        let flip = start + INTERVAL;
        assert!(blink.tick(flip));
        assert_eq!(blink.level(flip + TRANSITION / 2), 0.0, "blink is abrupt");
        blink.set_transition(TRANSITION);
        let restarted = flip + TRANSITION / 2;
        blink.reset(restarted);
        let now = restarted + INTERVAL;
        assert!(blink.tick(now));
        let halfway = blink.level(now + TRANSITION / 2);
        assert!(
            halfway > 0.0 && halfway < 1.0,
            "expand is gradual: {halfway}"
        );
        // And back: the old style has no transition at all.
        blink.set_transition(Duration::ZERO);
        blink.reset(now);
        assert!(!blink.animating(now));
        assert_eq!(blink.level(now), 1.0);
    }

    #[test]
    fn a_steady_cursor_has_no_timer_whatever_the_style() {
        let (mut blink, start) = expanding();
        let flip = start + INTERVAL;
        assert!(blink.tick(flip));
        assert_eq!(blink.deadline(false, flip), None);
        assert_eq!(blink.deadline(false, flip + TRANSITION), None);
    }

    #[test]
    fn the_expand_transition_fits_in_the_blink_interval() {
        assert!(EXPAND_TRANSITION < BLINK_INTERVAL);
        assert!(FRAME_INTERVAL < EXPAND_TRANSITION);
    }
}
