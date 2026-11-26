//! Which notice the bottom right corner of the window shows: the steps of a pending
//! sequence of shortcuts, or a brief one (`Copied`) until it runs out. Only one shows,
//! and the sequence comes first: it waits for a key. The clock is an argument, so the
//! tests do not wait.

use std::time::{Duration, Instant};

#[derive(Debug, Default)]
pub struct Notices {
    /// The steps of the pending sequence, as `ctrl+a …`.
    sequence: Option<String>,
    /// A brief notice and when it goes away.
    flash: Option<(String, Instant)>,
}

impl Notices {
    /// Shows the pending sequence, or nothing for it.
    pub fn set_sequence(&mut self, text: Option<String>) {
        self.sequence = text;
    }

    /// Shows `text` until `now + duration`, in place of the brief notice there was.
    pub fn flash(&mut self, text: &str, now: Instant, duration: Duration) {
        self.flash = Some((text.to_string(), now + duration));
    }

    /// The notice to show now.
    pub fn current(&self) -> Option<&str> {
        self.sequence
            .as_deref()
            .or_else(|| self.flash.as_ref().map(|(text, _)| text.as_str()))
    }

    /// When the brief notice goes away, to wake the event loop then. `None` without one.
    pub fn deadline(&self) -> Option<Instant> {
        self.flash.as_ref().map(|(_, until)| *until)
    }

    /// Takes the brief notice away once `now` reaches its end. Says whether what shows
    /// changed.
    pub fn expire(&mut self, now: Instant) -> bool {
        match &self.flash {
            Some((_, until)) if now >= *until => {
                self.flash = None;
                self.sequence.is_none()
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HALF: Duration = Duration::from_millis(500);

    #[test]
    fn nothing_shows_and_nothing_wakes_by_default() {
        let mut notices = Notices::default();
        assert_eq!(notices.current(), None);
        assert_eq!(notices.deadline(), None);
        assert!(!notices.expire(Instant::now()));
    }

    #[test]
    fn a_brief_notice_shows_until_its_duration_runs_out() {
        let start = Instant::now();
        let mut notices = Notices::default();
        notices.flash("Copied", start, HALF);
        assert_eq!(notices.current(), Some("Copied"));
        assert_eq!(notices.deadline(), Some(start + HALF));
        assert!(!notices.expire(start + HALF - Duration::from_millis(1)));
        assert_eq!(notices.current(), Some("Copied"));
        assert!(notices.expire(start + HALF));
        assert_eq!(notices.current(), None);
        assert_eq!(notices.deadline(), None);
    }

    #[test]
    fn a_new_brief_notice_replaces_the_old_one_and_its_deadline() {
        let start = Instant::now();
        let mut notices = Notices::default();
        notices.flash("Copied", start, HALF);
        let later = start + Duration::from_millis(400);
        notices.flash("Again", later, HALF);
        assert_eq!(notices.current(), Some("Again"));
        assert_eq!(notices.deadline(), Some(later + HALF));
        assert!(!notices.expire(start + HALF));
    }

    #[test]
    fn the_sequence_comes_first_and_goes_away_when_it_ends() {
        let start = Instant::now();
        let mut notices = Notices::default();
        notices.flash("Copied", start, HALF);
        notices.set_sequence(Some("ctrl+a …".into()));
        assert_eq!(notices.current(), Some("ctrl+a …"));
        // The brief one runs out behind the sequence: nothing changes on the screen.
        assert!(!notices.expire(start + HALF));
        assert_eq!(notices.current(), Some("ctrl+a …"));
        notices.set_sequence(None);
        assert_eq!(notices.current(), None);
        assert_eq!(
            notices.deadline(),
            None,
            "the sequence has no deadline here"
        );
    }

    #[test]
    fn a_brief_notice_shows_again_when_the_sequence_ends_before_it() {
        let start = Instant::now();
        let mut notices = Notices::default();
        notices.set_sequence(Some("ctrl+a …".into()));
        notices.flash("Copied", start, HALF);
        assert_eq!(notices.current(), Some("ctrl+a …"));
        notices.set_sequence(None);
        assert_eq!(notices.current(), Some("Copied"));
    }
}
