//! When a tab in the background counts as active: it wrote something, except right after
//! it was left, when the program may answer the focus report or draw itself again. A
//! window of the sidebar that is not shown is active when any of its tabs is.

use std::time::{Duration, Instant};

/// How long after a tab is left its output is not activity.
pub const ACTIVITY_GRACE: Duration = Duration::from_millis(300);

/// Whether output at `now` marks a tab in the background that was left at `left`, if it
/// was ever shown.
pub fn marks(now: Instant, left: Option<Instant>) -> bool {
    left.is_none_or(|left| now.saturating_duration_since(left) >= ACTIVITY_GRACE)
}

/// Whether a window of the sidebar shows the line of activity: never the one shown, and
/// the others when any of their tabs has it.
pub fn window_marked(shown: bool, tabs: impl IntoIterator<Item = bool>) -> bool {
    !shown && tabs.into_iter().any(|marked| marked)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_is_marked_by_its_tabs_unless_it_is_shown() {
        assert!(window_marked(false, [false, true, false]));
        assert!(!window_marked(false, [false, false]));
        assert!(!window_marked(true, [true, true]));
        assert!(!window_marked(false, []));
    }

    #[test]
    fn output_right_after_leaving_a_tab_does_not_mark_it() {
        let left = Instant::now();
        assert!(!marks(left, Some(left)));
        assert!(!marks(left + Duration::from_millis(299), Some(left)));
    }

    #[test]
    fn output_after_the_grace_marks_it() {
        let left = Instant::now();
        assert!(marks(left + ACTIVITY_GRACE, Some(left)));
        assert!(marks(left + Duration::from_secs(5), Some(left)));
    }

    #[test]
    fn a_tab_never_shown_is_marked_at_once() {
        assert!(marks(Instant::now(), None));
    }
}
