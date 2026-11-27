//! Shortcuts of several steps (`ctrl+a>c`). The [`Sequencer`] remembers the steps pressed
//! so far and what each key would have sent to the program, so a sequence that does not
//! complete can give the keys back. It has no clock of its own: the time comes as an
//! argument, which makes the waits testable.

use std::time::{Duration, Instant};

use crate::keybinds::{Action, BindKey, BindMods, Keybinds, Lookup, Trigger};

/// What a key press does to the sequence in progress.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome<'a> {
    /// The key completes a shortcut (of one step or of several): do this.
    Action(&'a Action),
    /// The key starts or continues a sequence: nothing else happens yet.
    Pending,
    /// A sequence was in progress and the key does not continue it, or its time ran out.
    /// `replay` are the bytes of the keys that were waiting, to write to the program. With
    /// `consumed` the key is done (it was `escape`, which only aborts); without it, the key
    /// must be handled again as a new one: it can be a shortcut, the start of another
    /// sequence or a plain key.
    Cancelled { replay: Vec<u8>, consumed: bool },
    /// No sequence is in progress and the key is not a shortcut: handle it as usual.
    Unbound,
}

/// The steps of the sequence in progress.
#[derive(Debug, Default)]
pub struct Sequencer {
    steps: Vec<Trigger>,
    /// What each step would have sent to the program, in the same order.
    bytes: Vec<Option<Vec<u8>>>,
    deadline: Option<Instant>,
}

impl Sequencer {
    pub fn new() -> Self {
        Self::default()
    }

    /// Handles a key press. `bytes` gives what the key sends to the program when it is
    /// not a shortcut; it is only called when the key becomes a step that waits.
    /// `timeout` is how long to wait for the next step, `None` for ever.
    pub fn press<'a>(
        &mut self,
        binds: &'a Keybinds,
        trigger: Trigger,
        bytes: impl FnOnce() -> Option<Vec<u8>>,
        alternate_screen: bool,
        now: Instant,
        timeout: Option<Duration>,
    ) -> Outcome<'a> {
        // A sequence whose time ran out is cancelled before the key is looked at, even if
        // nobody called `expire` yet.
        if let Some(replay) = self.expire(now) {
            return Outcome::Cancelled {
                replay,
                consumed: false,
            };
        }
        match binds.lookup(&self.steps, &trigger, alternate_screen) {
            Lookup::Action(action) => {
                self.clear();
                Outcome::Action(action)
            }
            Lookup::Prefix => {
                self.steps.push(trigger);
                self.bytes.push(bytes());
                self.deadline = timeout.map(|timeout| now + timeout);
                Outcome::Pending
            }
            Lookup::None if self.steps.is_empty() => Outcome::Unbound,
            Lookup::None => {
                let escape = trigger == Trigger::new(BindKey::Escape, BindMods::default());
                let replay = if escape { Vec::new() } else { self.flush() };
                self.clear();
                Outcome::Cancelled {
                    replay,
                    consumed: escape,
                }
            }
        }
    }

    /// Cancels the sequence if its time ran out, giving back the bytes of its keys.
    pub fn expire(&mut self, now: Instant) -> Option<Vec<u8>> {
        match self.deadline {
            Some(deadline) if !self.steps.is_empty() && now >= deadline => Some(self.flush()),
            _ => None,
        }
    }

    /// Cancels the sequence and gives back the bytes of its keys, in order.
    pub fn flush(&mut self) -> Vec<u8> {
        let replay = self.bytes.iter().flatten().flatten().copied().collect();
        self.clear();
        replay
    }

    /// Cancels the sequence and forgets its keys: they are not sent anywhere.
    pub fn cancel(&mut self) {
        self.clear();
    }

    fn clear(&mut self) {
        self.steps.clear();
        self.bytes.clear();
        self.deadline = None;
    }

    /// When the sequence in progress runs out of time, if it has a limit.
    pub fn deadline(&self) -> Option<Instant> {
        self.deadline
    }

    /// The steps pressed so far.
    pub fn pending(&self) -> &[Trigger] {
        &self.steps
    }

    /// The steps pressed so far for the user to read: `ctrl+a …`, with a space between
    /// steps. `None` when there is no sequence in progress.
    pub fn pending_text(&self) -> Option<String> {
        if self.steps.is_empty() {
            return None;
        }
        let steps: Vec<String> = self.steps.iter().map(ToString::to_string).collect();
        Some(format!("{} …", steps.join(" ")))
    }

    /// Whether there is a sequence in progress.
    pub fn is_pending(&self) -> bool {
        !self.steps.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::syntax::{Directive, KeybindEntry, parse_sequence, parse_trigger};

    const SECOND: Duration = Duration::from_secs(1);

    fn t(text: &str) -> Trigger {
        parse_trigger(text).unwrap()
    }

    fn binds(lines: &[(&str, Action)]) -> Keybinds {
        let mut entries = vec![KeybindEntry::Clear];
        entries.extend(lines.iter().map(|(text, action)| {
            KeybindEntry::Directive(Directive::Bind(
                parse_sequence(text).unwrap(),
                action.clone(),
            ))
        }));
        Keybinds::with_directives(Keybinds::defaults(crate::Platform::MacOs), &entries)
    }

    /// The bytes a key would send: its name, to tell them apart in the tests.
    fn sends(text: &str) -> impl FnOnce() -> Option<Vec<u8>> {
        let bytes = text.as_bytes().to_vec();
        move || Some(bytes)
    }

    struct Rig {
        binds: Keybinds,
        sequencer: Sequencer,
        start: Instant,
        timeout: Option<Duration>,
    }

    impl Rig {
        fn new(lines: &[(&str, Action)]) -> Self {
            Self {
                binds: binds(lines),
                sequencer: Sequencer::new(),
                start: Instant::now(),
                timeout: Some(SECOND),
            }
        }

        fn press(&mut self, key: &str, after_ms: u64) -> Outcome<'_> {
            let now = self.start + Duration::from_millis(after_ms);
            self.sequencer
                .press(&self.binds, t(key), sends(key), false, now, self.timeout)
        }
    }

    #[test]
    fn a_key_with_no_shortcut_and_no_sequence_is_unbound() {
        let mut rig = Rig::new(&[("ctrl+a>c", Action::Copy)]);
        assert_eq!(rig.press("x", 0), Outcome::Unbound);
        assert!(!rig.sequencer.is_pending());
    }

    #[test]
    fn a_single_step_shortcut_is_an_action_right_away() {
        let mut rig = Rig::new(&[("cmd+j", Action::Paste)]);
        assert_eq!(rig.press("cmd+j", 0), Outcome::Action(&Action::Paste));
        assert!(!rig.sequencer.is_pending());
        assert_eq!(rig.sequencer.deadline(), None);
    }

    #[test]
    fn two_steps_make_an_action() {
        let mut rig = Rig::new(&[("ctrl+a>c", Action::Copy)]);
        assert_eq!(rig.press("ctrl+a", 0), Outcome::Pending);
        assert!(rig.sequencer.is_pending());
        assert_eq!(rig.sequencer.pending(), [t("ctrl+a")]);
        assert_eq!(rig.press("c", 100), Outcome::Action(&Action::Copy));
        assert!(!rig.sequencer.is_pending());
        assert_eq!(rig.sequencer.deadline(), None);
    }

    #[test]
    fn three_steps_keep_waiting_and_then_the_sequence_is_over() {
        let mut rig = Rig::new(&[("ctrl+a>b>c", Action::Search)]);
        assert_eq!(rig.press("ctrl+a", 0), Outcome::Pending);
        assert_eq!(rig.press("b", 10), Outcome::Pending);
        assert_eq!(rig.sequencer.pending().len(), 2);
        assert_eq!(rig.press("c", 20), Outcome::Action(&Action::Search));
        // And a new one can start again.
        assert_eq!(rig.press("ctrl+a", 30), Outcome::Pending);
    }

    #[test]
    fn a_key_that_does_not_continue_gives_back_what_was_waiting() {
        let mut rig = Rig::new(&[("ctrl+a>c", Action::Copy)]);
        assert_eq!(rig.press("ctrl+a", 0), Outcome::Pending);
        assert_eq!(
            rig.press("x", 10),
            Outcome::Cancelled {
                replay: b"ctrl+a".to_vec(),
                consumed: false
            }
        );
        assert!(!rig.sequencer.is_pending());
        // The caller handles the same key again: with nothing pending it is a plain key.
        assert_eq!(rig.press("x", 10), Outcome::Unbound);
    }

    #[test]
    fn the_replay_keeps_the_order_of_the_keys() {
        let mut rig = Rig::new(&[("ctrl+a>b>c", Action::Copy)]);
        rig.press("ctrl+a", 0);
        rig.press("b", 10);
        assert_eq!(
            rig.press("z", 20),
            Outcome::Cancelled {
                replay: b"ctrl+ab".to_vec(),
                consumed: false
            }
        );
    }

    #[test]
    fn the_key_that_breaks_a_sequence_can_be_a_shortcut_or_start_another() {
        let mut rig = Rig::new(&[
            ("ctrl+a>c", Action::Copy),
            ("cmd+j", Action::Paste),
            ("ctrl+b>d", Action::Search),
        ]);
        rig.press("ctrl+a", 0);
        assert!(matches!(
            rig.press("cmd+j", 5),
            Outcome::Cancelled {
                consumed: false,
                ..
            }
        ));
        assert_eq!(rig.press("cmd+j", 5), Outcome::Action(&Action::Paste));
        rig.press("ctrl+a", 10);
        assert!(matches!(
            rig.press("ctrl+b", 15),
            Outcome::Cancelled {
                consumed: false,
                ..
            }
        ));
        assert_eq!(rig.press("ctrl+b", 15), Outcome::Pending);
        assert_eq!(rig.sequencer.pending(), [t("ctrl+b")]);
    }

    #[test]
    fn escape_aborts_without_sending_anything() {
        let mut rig = Rig::new(&[("ctrl+a>c", Action::Copy)]);
        rig.press("ctrl+a", 0);
        assert_eq!(
            rig.press("escape", 10),
            Outcome::Cancelled {
                replay: Vec::new(),
                consumed: true
            }
        );
        assert!(!rig.sequencer.is_pending());
        // Without a sequence in progress, escape is a plain key.
        assert_eq!(rig.press("escape", 20), Outcome::Unbound);
    }

    #[test]
    fn escape_is_a_normal_step_when_a_shortcut_continues_with_it() {
        let mut rig = Rig::new(&[("ctrl+a>escape", Action::Copy)]);
        rig.press("ctrl+a", 0);
        assert_eq!(rig.press("escape", 10), Outcome::Action(&Action::Copy));
    }

    #[test]
    fn a_key_that_sends_nothing_adds_nothing_to_the_replay() {
        let mut rig = Rig::new(&[("cmd+a>c", Action::Copy)]);
        let now = rig.start;
        let outcome =
            rig.sequencer
                .press(&rig.binds, t("cmd+a"), || None, false, now, Some(SECOND));
        assert_eq!(outcome, Outcome::Pending);
        assert_eq!(
            rig.press("x", 10),
            Outcome::Cancelled {
                replay: Vec::new(),
                consumed: false
            }
        );
    }

    #[test]
    fn the_wait_is_between_steps_and_each_step_renews_it() {
        let mut rig = Rig::new(&[("ctrl+a>b>c", Action::Copy)]);
        rig.press("ctrl+a", 0);
        assert_eq!(rig.sequencer.deadline(), Some(rig.start + SECOND));
        rig.press("b", 900);
        assert_eq!(
            rig.sequencer.deadline(),
            Some(rig.start + Duration::from_millis(1900))
        );
        // 1.5 s after the first step, but 0.6 s after the last: still in time.
        assert_eq!(rig.press("c", 1500), Outcome::Action(&Action::Copy));
    }

    #[test]
    fn the_time_running_out_gives_back_the_keys() {
        let mut rig = Rig::new(&[("ctrl+a>c", Action::Copy)]);
        rig.press("ctrl+a", 0);
        let almost = rig.start + Duration::from_millis(999);
        assert_eq!(rig.sequencer.expire(almost), None);
        assert!(rig.sequencer.is_pending());
        let due = rig.start + SECOND;
        assert_eq!(rig.sequencer.expire(due), Some(b"ctrl+a".to_vec()));
        assert!(!rig.sequencer.is_pending());
        assert_eq!(rig.sequencer.deadline(), None);
        assert_eq!(rig.sequencer.expire(due), None, "nothing left to give");
    }

    #[test]
    fn a_key_after_the_time_is_up_cancels_first_even_if_nobody_expired_it() {
        let mut rig = Rig::new(&[("ctrl+a>c", Action::Copy)]);
        rig.press("ctrl+a", 0);
        // `c` would complete the sequence, but 2 s have passed.
        assert_eq!(
            rig.press("c", 2000),
            Outcome::Cancelled {
                replay: b"ctrl+a".to_vec(),
                consumed: false
            }
        );
        assert_eq!(rig.press("c", 2000), Outcome::Unbound);
    }

    #[test]
    fn without_a_timeout_the_sequence_waits_for_ever() {
        let mut rig = Rig::new(&[("ctrl+a>c", Action::Copy)]);
        rig.timeout = None;
        rig.press("ctrl+a", 0);
        assert_eq!(rig.sequencer.deadline(), None);
        let much_later = rig.start + Duration::from_secs(3600);
        assert_eq!(rig.sequencer.expire(much_later), None);
        assert_eq!(rig.press("c", 3_600_000), Outcome::Action(&Action::Copy));
    }

    #[test]
    fn cancel_forgets_the_keys_and_flush_gives_them_back() {
        let mut rig = Rig::new(&[("ctrl+a>c", Action::Copy)]);
        rig.press("ctrl+a", 0);
        rig.sequencer.cancel();
        assert!(!rig.sequencer.is_pending());
        assert_eq!(rig.sequencer.deadline(), None);
        assert_eq!(rig.sequencer.flush(), Vec::<u8>::new());
        rig.press("ctrl+a", 0);
        assert_eq!(rig.sequencer.flush(), b"ctrl+a".to_vec());
        assert!(!rig.sequencer.is_pending());
    }

    #[test]
    fn the_pending_steps_are_written_for_the_user() {
        let mut rig = Rig::new(&[("ctrl+a>ctrl+b>x", Action::Copy)]);
        assert_eq!(rig.sequencer.pending_text(), None);
        rig.press("ctrl+a", 0);
        assert_eq!(rig.sequencer.pending_text().as_deref(), Some("ctrl+a …"));
        rig.press("ctrl+b", 1);
        assert_eq!(
            rig.sequencer.pending_text().as_deref(),
            Some("ctrl+a ctrl+b …")
        );
    }

    #[test]
    fn the_scroll_actions_of_a_sequence_do_not_complete_on_the_alternate_screen() {
        let mut rig = Rig::new(&[("ctrl+a>u", Action::ScrollUp)]);
        let now = rig.start;
        rig.sequencer.press(
            &rig.binds,
            t("ctrl+a"),
            sends("ctrl+a"),
            true,
            now,
            Some(SECOND),
        );
        let outcome = rig
            .sequencer
            .press(&rig.binds, t("u"), sends("u"), true, now, Some(SECOND));
        assert!(matches!(
            outcome,
            Outcome::Cancelled {
                consumed: false,
                ..
            }
        ));
    }

    #[test]
    fn a_key_without_a_sequence_does_not_ask_for_its_bytes() {
        let mut rig = Rig::new(&[("ctrl+a>c", Action::Copy)]);
        let now = rig.start;
        let outcome = rig.sequencer.press(
            &rig.binds,
            t("x"),
            || panic!("the bytes are only needed for a step that waits"),
            false,
            now,
            Some(SECOND),
        );
        assert_eq!(outcome, Outcome::Unbound);
    }
}
