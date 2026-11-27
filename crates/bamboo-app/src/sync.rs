//! Synchronized output (`?2026`): while a program is in the middle of an update, the
//! content of its terminal is not drawn, so a screen half written is never shown.
//!
//! The terminal only says whether an update is going on; the gate notes when it saw it
//! start and lets the content through after [`LIMIT`], in case the program hangs or dies
//! inside one.

use std::time::{Duration, Instant};

/// The longest a synchronized update holds the content back.
pub const LIMIT: Duration = Duration::from_secs(1);

#[derive(Debug, Default)]
pub struct SyncGate {
    /// When the update in course was first seen.
    since: Option<Instant>,
}

impl SyncGate {
    /// Notes whether the terminal is in a synchronized update. Called before each draw.
    pub fn observe(&mut self, synchronized: bool, now: Instant) {
        if !synchronized {
            self.since = None;
        } else if self.since.is_none() {
            self.since = Some(now);
        }
    }

    /// Whether the content of the terminal may be drawn now.
    pub fn may_draw(&self, now: Instant) -> bool {
        self.since.is_none_or(|since| now >= since + LIMIT)
    }

    /// When to draw anyway, while the content is held back.
    pub fn deadline(&self, now: Instant) -> Option<Instant> {
        let deadline = self.since? + LIMIT;
        (now < deadline).then_some(deadline)
    }

    /// Forgets the update: another terminal is shown.
    pub fn reset(&mut self) {
        self.since = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(value: u64) -> Duration {
        Duration::from_millis(value)
    }

    #[test]
    fn without_an_update_the_content_is_drawn() {
        let now = Instant::now();
        let mut gate = SyncGate::default();
        gate.observe(false, now);
        assert!(gate.may_draw(now));
        assert_eq!(gate.deadline(now), None);
    }

    #[test]
    fn during_an_update_the_content_is_held_until_it_ends() {
        let start = Instant::now();
        let mut gate = SyncGate::default();
        gate.observe(true, start);
        assert!(!gate.may_draw(start));
        assert_eq!(gate.deadline(start), Some(start + LIMIT));
        gate.observe(true, start + ms(300));
        assert!(!gate.may_draw(start + ms(300)));
        gate.observe(false, start + ms(400));
        assert!(gate.may_draw(start + ms(400)));
        assert_eq!(gate.deadline(start + ms(400)), None);
    }

    #[test]
    fn an_update_that_lasts_too_long_is_drawn_anyway_until_a_new_one() {
        let start = Instant::now();
        let mut gate = SyncGate::default();
        gate.observe(true, start);
        // Seeing it again does not push the limit further.
        gate.observe(true, start + ms(900));
        assert!(gate.may_draw(start + LIMIT));
        assert_eq!(gate.deadline(start + LIMIT), None);
        gate.observe(true, start + ms(1500));
        assert!(gate.may_draw(start + ms(1500)));
        // Once it ends, the next update holds again.
        gate.observe(false, start + ms(1600));
        gate.observe(true, start + ms(1700));
        assert!(!gate.may_draw(start + ms(1700)));
    }

    #[test]
    fn another_terminal_starts_without_holding() {
        let start = Instant::now();
        let mut gate = SyncGate::default();
        gate.observe(true, start);
        gate.reset();
        assert!(gate.may_draw(start));
        assert_eq!(gate.deadline(start), None);
    }
}
