//! When the folded sidebar peeks over the terminal: from the press of the shortcut of
//! `peek_sidebar` until its key or one of its modifiers goes up, or something else ends
//! it (a window is chosen or opened, the window loses the focus, the sidebar unfolds).
//!
//! It knows nothing of winit: the key is whatever identifies a physical key.

use bamboo_input::BindMods;

/// Whether the sidebar peeks, and what holds it there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Peek<K> {
    held: Option<Held<K>>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Held<K> {
    key: K,
    mods: BindMods,
}

impl<K> Default for Peek<K> {
    fn default() -> Self {
        Self { held: None }
    }
}

impl<K: Copy + PartialEq> Peek<K> {
    /// The shortcut went down with `key` and `mods`: the sidebar peeks while they are
    /// held. Returns `false` when it already peeked.
    pub fn start(&mut self, key: K, mods: BindMods) -> bool {
        if self.held.is_some() {
            return false;
        }
        self.held = Some(Held { key, mods });
        true
    }

    /// Whether `key` is the one that holds the sidebar: its repeats do nothing.
    pub fn holds(&self, key: K) -> bool {
        self.held.is_some_and(|held| held.key == key)
    }

    /// `key` went up. Returns `true` when that ends the peek.
    pub fn key_released(&mut self, key: K) -> bool {
        if self.holds(key) {
            self.held = None;
            return true;
        }
        false
    }

    /// The modifiers held are `now`. Returns `true` when one of the shortcut went up,
    /// which ends the peek; pressing more does not.
    pub fn modifiers_changed(&mut self, now: BindMods) -> bool {
        let Some(held) = self.held else {
            return false;
        };
        let wanted = held.mods;
        let missing = (wanted.shift && !now.shift)
            || (wanted.alt && !now.alt)
            || (wanted.ctrl && !now.ctrl)
            || (wanted.cmd && !now.cmd);
        if missing {
            self.held = None;
        }
        missing
    }

    /// Something else ends the peek. Returns whether it peeked.
    pub fn end(&mut self) -> bool {
        self.held.take().is_some()
    }

    pub fn is_active(&self) -> bool {
        self.held.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const P: u32 = 35;
    const CMD_SHIFT: BindMods = BindMods {
        shift: true,
        alt: false,
        ctrl: false,
        cmd: true,
    };
    const CMD: BindMods = BindMods {
        shift: false,
        alt: false,
        ctrl: false,
        cmd: true,
    };

    fn peeking() -> Peek<u32> {
        let mut peek = Peek::default();
        assert!(peek.start(P, CMD_SHIFT));
        peek
    }

    #[test]
    fn it_peeks_from_the_press_until_its_key_goes_up() {
        let mut peek = peeking();
        assert!(peek.is_active());
        assert!(
            !peek.start(P, CMD_SHIFT),
            "a repeat does not start it again"
        );
        assert!(peek.holds(P));
        assert!(!peek.key_released(12), "another key");
        assert!(peek.is_active());
        assert!(peek.key_released(P));
        assert!(!peek.is_active());
        assert!(!peek.key_released(P), "already over");
    }

    #[test]
    fn letting_go_of_a_modifier_of_the_shortcut_ends_it() {
        let mut peek = peeking();
        let more = BindMods {
            alt: true,
            ..CMD_SHIFT
        };
        assert!(!peek.modifiers_changed(more), "pressing one more does not");
        assert!(!peek.modifiers_changed(CMD_SHIFT));
        assert!(peek.modifiers_changed(CMD), "shift went up");
        assert!(!peek.is_active());
        assert!(!peek.modifiers_changed(BindMods::default()));
    }

    #[test]
    fn choosing_a_window_or_losing_the_focus_ends_it() {
        let mut peek = peeking();
        assert!(peek.end());
        assert!(!peek.is_active());
        assert!(!peek.end(), "nothing to end");
        assert!(!peek.holds(P));
        assert!(peek.start(P, CMD_SHIFT), "it can peek again");
    }
}
