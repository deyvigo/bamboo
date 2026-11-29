//! A tab (H13.1): its panes, each a session with its own shell, and what belongs to the
//! tab as a whole. It reads as the session of its focused pane, which is the one typed
//! into, so what acts on "the active tab" acts on the pane with the focus.

use std::ops::{Deref, DerefMut};
use std::path::Path;
use std::time::Instant;

use bamboo_ui::{PaneId, PaneTree, TitleFormat};

use crate::session::{Session, SessionId};

pub struct Tab {
    /// What tells it apart in the bar while tabs move or close: the id of its first
    /// session, kept when that pane closes.
    pub id: u64,
    /// The name given to it by hand, shown instead of the title.
    pub name: Option<String>,
    /// One of its panes wrote something while it was in the background: it has the line
    /// of activity.
    pub activity: bool,
    /// It was opened again in the background when Bamboo opened (H11.3) and has not
    /// been shown yet: its shell starting is not activity.
    pub restored: bool,
    /// When it last stopped being the active one.
    pub left_at: Option<Instant>,
    /// How its panes split it, and which one has the focus. The ids are the ones of the
    /// sessions.
    pub tree: PaneTree,
    /// The session of each pane, in no order.
    sessions: Vec<Session>,
}

impl Tab {
    /// A tab with one pane, `session`.
    pub fn new(session: Session) -> Self {
        Self {
            id: session.id,
            name: None,
            activity: false,
            restored: false,
            left_at: None,
            tree: PaneTree::new(session.id),
            sessions: vec![session],
        }
    }

    /// What its tab shows: the name given by hand, or the title of the focused pane.
    pub fn label(&self) -> &str {
        self.name.as_deref().unwrap_or(&self.focused().title)
    }

    pub fn focused(&self) -> &Session {
        let id = self.tree.focused();
        self.sessions
            .iter()
            .find(|session| session.id == id)
            .unwrap_or(&self.sessions[0])
    }

    pub fn focused_mut(&mut self) -> &mut Session {
        let id = self.tree.focused();
        let index = self
            .sessions
            .iter()
            .position(|session| session.id == id)
            .unwrap_or(0);
        &mut self.sessions[index]
    }

    /// Whether `id` is the session of one of its panes.
    pub fn contains(&self, id: SessionId) -> bool {
        self.sessions.iter().any(|session| session.id == id)
    }

    pub fn session(&self, id: SessionId) -> Option<&Session> {
        self.sessions.iter().find(|session| session.id == id)
    }

    pub fn session_mut(&mut self, id: SessionId) -> Option<&mut Session> {
        self.sessions.iter_mut().find(|session| session.id == id)
    }

    /// The sessions of its panes, in the order of the panes.
    pub fn sessions(&self) -> impl Iterator<Item = &Session> {
        self.tree
            .ids()
            .into_iter()
            .filter_map(|id| self.session(id))
    }

    /// What runs in the foreground of each pane where a program other than the shell
    /// does: closing the tab ends them.
    pub fn running(&self) -> Vec<bamboo_pty::ForegroundProcess> {
        self.sessions()
            .filter_map(|session| session.pty.foreground_process())
            .collect()
    }

    /// How many panes it has.
    pub fn panes(&self) -> usize {
        self.sessions.len()
    }

    /// Makes the title of each pane again, the tab being at `index`. Returns whether the
    /// title or the folder of any changed.
    pub fn update_titles(
        &mut self,
        format: &TitleFormat,
        index: usize,
        home: Option<&Path>,
    ) -> bool {
        let mut changed = false;
        for session in &mut self.sessions {
            changed |= session.update_title(format, index, home);
        }
        changed
    }

    /// Makes again the titles of the panes whose output has settled by `now`. Returns
    /// whether any changed, and when the next one is due.
    pub fn advance_titles(
        &mut self,
        format: &TitleFormat,
        index: usize,
        home: Option<&Path>,
        now: Instant,
    ) -> (bool, Option<Instant>) {
        let mut changed = false;
        let mut next: Option<Instant> = None;
        for session in &mut self.sessions {
            match session.title_due {
                Some(due) if due <= now => {
                    session.title_due = None;
                    changed |= session.update_title(format, index, home);
                }
                Some(due) => next = Some(next.map_or(due, |next| next.min(due))),
                None => {}
            }
        }
        (changed, next)
    }

    /// Adds `session` as a new pane; the tree must already have it.
    pub fn add(&mut self, session: Session) {
        self.sessions.push(session);
    }

    /// Takes out the pane `id` and gives its session back, for it to be dropped. `None`
    /// when it is the only pane, which closes with the tab.
    pub fn remove(&mut self, id: PaneId) -> Option<Session> {
        if !self.tree.close(id) {
            return None;
        }
        let index = self.sessions.iter().position(|session| session.id == id)?;
        Some(self.sessions.remove(index))
    }
}

impl Deref for Tab {
    type Target = Session;

    fn deref(&self) -> &Session {
        self.focused()
    }
}

impl DerefMut for Tab {
    fn deref_mut(&mut self) -> &mut Session {
        self.focused_mut()
    }
}
