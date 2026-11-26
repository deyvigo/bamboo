//! The table of keybindings: a key with its modifiers stands for an action. It holds the
//! defaults of `atajos.md` and the user's bindings on top of them. The syntax of the
//! `keybind` setting is not here: whoever reads the configuration builds the [`Trigger`]s
//! and [`Action`]s and gives them to [`Keybinds::with_user`].

use std::collections::HashMap;

use crate::{Directive, Key, KeybindEntry, Modifiers};

/// What a keybinding does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Copy,
    Paste,
    /// One page towards older output.
    ScrollUp,
    /// One page towards the live screen.
    ScrollDown,
    ScrollToTop,
    ScrollToBottom,
    IncreaseFontSize,
    DecreaseFontSize,
    ResetFontSize,
    ClearScreen,
    Search,
    ReloadConfig,
    OpenConfig,
    /// These bytes, written to the shell as if they were typed.
    SendText(Box<[u8]>),
}

impl Action {
    /// Whether the action only exists on the normal screen. On the alternate one the keys
    /// that stand for it belong to the program.
    pub fn main_screen_only(&self) -> bool {
        matches!(
            self,
            Self::ScrollUp | Self::ScrollDown | Self::ScrollToTop | Self::ScrollToBottom
        )
    }
}

/// A key that can be part of a keybinding.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BindKey {
    /// A letter, digit or sign, in lowercase and without the effect of `shift`.
    Char(char),
    Space,
    Enter,
    Tab,
    Backspace,
    Escape,
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    Insert,
    Delete,
    PageUp,
    PageDown,
    /// `F1` to `F12`.
    Function(u8),
}

impl BindKey {
    /// The key for the text a key press gives: one character, in lowercase. Anything else
    /// (several characters, none) is not a key a binding can name.
    pub fn from_text(text: &str) -> Option<Self> {
        if text == " " {
            return Some(Self::Space);
        }
        let mut chars = text.chars();
        let ch = chars.next()?;
        if chars.next().is_some() || ch.is_control() {
            return None;
        }
        let mut lower = ch.to_lowercase();
        match (lower.next(), lower.next()) {
            (Some(one), None) => Some(Self::Char(one)),
            _ => Some(Self::Char(ch)),
        }
    }

    /// The key of a key press, if a binding can name it. The keys of the numeric keypad
    /// cannot.
    pub fn from_key(key: Key<'_>) -> Option<Self> {
        Some(match key {
            Key::Text(text) => return Self::from_text(text),
            Key::Enter => Self::Enter,
            Key::Backspace => Self::Backspace,
            Key::Tab => Self::Tab,
            Key::Escape => Self::Escape,
            Key::ArrowUp => Self::Up,
            Key::ArrowDown => Self::Down,
            Key::ArrowLeft => Self::Left,
            Key::ArrowRight => Self::Right,
            Key::Home => Self::Home,
            Key::End => Self::End,
            Key::Insert => Self::Insert,
            Key::Delete => Self::Delete,
            Key::PageUp => Self::PageUp,
            Key::PageDown => Self::PageDown,
            Key::Function(number @ 1..=12) => Self::Function(number),
            Key::Function(_) | Key::Keypad(_) => return None,
        })
    }
}

/// The modifiers of a keybinding. `macos-option-as-alt` is not one: it changes what `option`
/// types, not which combination the user pressed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct BindMods {
    pub shift: bool,
    pub alt: bool,
    pub ctrl: bool,
    /// The platform key (`cmd` on macOS).
    pub cmd: bool,
}

impl BindMods {
    const NONE: Self = Self {
        shift: false,
        alt: false,
        ctrl: false,
        cmd: false,
    };
    const SHIFT: Self = Self {
        shift: true,
        ..Self::NONE
    };
    const ALT: Self = Self {
        alt: true,
        ..Self::NONE
    };
    const CTRL: Self = Self {
        ctrl: true,
        ..Self::NONE
    };
    const CMD: Self = Self {
        cmd: true,
        ..Self::NONE
    };
    const CMD_SHIFT: Self = Self {
        cmd: true,
        shift: true,
        ..Self::NONE
    };
}

impl From<Modifiers> for BindMods {
    fn from(mods: Modifiers) -> Self {
        Self {
            shift: mods.shift,
            alt: mods.alt,
            ctrl: mods.ctrl,
            cmd: mods.logo,
        }
    }
}

/// A key with the modifiers held: the modifiers must be exactly these.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Trigger {
    pub key: BindKey,
    pub mods: BindMods,
}

impl Trigger {
    pub fn new(key: BindKey, mods: BindMods) -> Self {
        Self { key, mods }
    }

    /// The trigger of a key press, if a binding can name its key.
    pub fn from_key(key: Key<'_>, mods: Modifiers) -> Option<Self> {
        Some(Self::new(BindKey::from_key(key)?, mods.into()))
    }
}

/// Which system the defaults are for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform {
    MacOs,
    Linux,
}

impl Platform {
    pub fn current() -> Self {
        if cfg!(target_os = "macos") {
            Self::MacOs
        } else {
            Self::Linux
        }
    }
}

/// The keybindings in force. It is built once and shared; it does not change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keybinds {
    map: HashMap<Trigger, Action>,
}

impl Keybinds {
    /// The default keybindings of `atajos.md`. On Linux the platform key is `ctrl+shift`.
    pub fn defaults(platform: Platform) -> Self {
        use BindKey::{Backspace, Char, End, Home, Left, PageDown, PageUp, Right};
        use BindMods as M;
        let text = |bytes: &[u8]| Action::SendText(bytes.into());
        // Each row says what it is on macOS and what it is on Linux when that is not the
        // platform key made `ctrl+shift`: `cmd+,` and `cmd+shift+,` would both become
        // `ctrl+shift+,`, so opening the configuration is `ctrl+,` there.
        let rows: Vec<(Trigger, Option<Trigger>, Action)> = vec![
            (Trigger::new(Char('c'), M::CMD), None, Action::Copy),
            (Trigger::new(Char('v'), M::CMD), None, Action::Paste),
            (
                Trigger::new(Char('+'), M::CMD),
                None,
                Action::IncreaseFontSize,
            ),
            (
                Trigger::new(Char('='), M::CMD),
                None,
                Action::IncreaseFontSize,
            ),
            (
                Trigger::new(Char('='), M::CMD_SHIFT),
                None,
                Action::IncreaseFontSize,
            ),
            (
                Trigger::new(Char('-'), M::CMD),
                None,
                Action::DecreaseFontSize,
            ),
            (Trigger::new(Char('0'), M::CMD), None, Action::ResetFontSize),
            (Trigger::new(Char('k'), M::CMD), None, Action::ClearScreen),
            (Trigger::new(Char('f'), M::CMD), None, Action::Search),
            (
                Trigger::new(Char(','), M::CMD),
                Some(Trigger::new(Char(','), M::CTRL)),
                Action::OpenConfig,
            ),
            (
                Trigger::new(Char(','), M::CMD_SHIFT),
                None,
                Action::ReloadConfig,
            ),
            (Trigger::new(PageUp, M::SHIFT), None, Action::ScrollUp),
            (Trigger::new(PageDown, M::SHIFT), None, Action::ScrollDown),
            (Trigger::new(Home, M::CMD), None, Action::ScrollToTop),
            (Trigger::new(End, M::CMD), None, Action::ScrollToBottom),
            (Trigger::new(Backspace, M::CMD), None, text(b"\x15")),
            (Trigger::new(Backspace, M::CTRL), None, text(b"\x17")),
            (Trigger::new(Backspace, M::ALT), None, text(b"\x1b\x7f")),
            (Trigger::new(Left, M::CMD), None, text(b"\x01")),
            (Trigger::new(Right, M::CMD), None, text(b"\x05")),
            (Trigger::new(Left, M::ALT), None, text(b"\x1bb")),
            (Trigger::new(Right, M::ALT), None, text(b"\x1bf")),
        ];
        let mut map = HashMap::with_capacity(rows.len());
        for (mac, linux, action) in rows {
            let trigger = match platform {
                Platform::MacOs => mac,
                Platform::Linux => linux.unwrap_or_else(|| cmd_as_ctrl_shift(mac)),
            };
            // Two rows can end up at the same trigger only with the same action.
            let previous = map.insert(trigger, action.clone());
            assert!(
                previous.is_none_or(|old| old == action),
                "two default keybindings for {trigger:?}"
            );
        }
        Self { map }
    }

    /// `base` with the lines of `keybind` applied in order: `clear` empties the table,
    /// a bind puts its action on a combination (replacing the one it had) and `unbind`
    /// takes the combination out.
    pub fn with_directives(mut base: Self, entries: &[KeybindEntry]) -> Self {
        for entry in entries {
            match entry {
                KeybindEntry::Clear => base.map.clear(),
                KeybindEntry::Directive(Directive::Bind(trigger, action)) => {
                    base.map.insert(*trigger, action.clone());
                }
                KeybindEntry::Directive(Directive::Unbind(trigger)) => {
                    base.map.remove(trigger);
                }
            }
        }
        base
    }

    /// The action of a combination. `alternate_screen` says the program has the alternate
    /// screen, where the actions of [`Action::main_screen_only`] do not apply.
    pub fn get(&self, trigger: &Trigger, alternate_screen: bool) -> Option<&Action> {
        self.map
            .get(trigger)
            .filter(|action| !(alternate_screen && action.main_screen_only()))
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    /// The bytes the table takes, with the table of the map and the text of its actions.
    pub fn heap_bytes(&self) -> usize {
        let slot = std::mem::size_of::<(Trigger, Action)>() + 1;
        let text: usize = self
            .map
            .values()
            .map(|action| match action {
                Action::SendText(bytes) => bytes.len(),
                _ => 0,
            })
            .sum();
        self.map.capacity() * slot + text
    }
}

/// `cmd` as it is on Linux: `ctrl+shift`.
fn cmd_as_ctrl_shift(trigger: Trigger) -> Trigger {
    let mut mods = trigger.mods;
    if mods.cmd {
        mods.cmd = false;
        mods.ctrl = true;
        mods.shift = true;
    }
    Trigger::new(trigger.key, mods)
}

#[cfg(test)]
mod tests {
    use super::*;
    use BindKey::{Backspace, Char, End, Home, Left, PageDown, PageUp, Right};

    fn mac() -> Keybinds {
        Keybinds::defaults(Platform::MacOs)
    }

    fn get(binds: &Keybinds, key: BindKey, mods: BindMods) -> Option<Action> {
        binds.get(&Trigger::new(key, mods), false).cloned()
    }

    fn text(bytes: &[u8]) -> Option<Action> {
        Some(Action::SendText(bytes.into()))
    }

    #[test]
    fn the_defaults_give_the_actions_of_the_table() {
        let binds = mac();
        let cmd = BindMods::CMD;
        assert_eq!(get(&binds, Char('c'), cmd), Some(Action::Copy));
        assert_eq!(get(&binds, Char('v'), cmd), Some(Action::Paste));
        for (key, mods) in [
            (Char('+'), cmd),
            (Char('='), cmd),
            (Char('='), BindMods::CMD_SHIFT),
        ] {
            assert_eq!(get(&binds, key, mods), Some(Action::IncreaseFontSize));
        }
        assert_eq!(get(&binds, Char('-'), cmd), Some(Action::DecreaseFontSize));
        assert_eq!(get(&binds, Char('0'), cmd), Some(Action::ResetFontSize));
        assert_eq!(get(&binds, Char('k'), cmd), Some(Action::ClearScreen));
        assert_eq!(get(&binds, Char('f'), cmd), Some(Action::Search));
        assert_eq!(get(&binds, Char(','), cmd), Some(Action::OpenConfig));
        assert_eq!(
            get(&binds, Char(','), BindMods::CMD_SHIFT),
            Some(Action::ReloadConfig)
        );
        assert_eq!(get(&binds, PageUp, BindMods::SHIFT), Some(Action::ScrollUp));
        assert_eq!(
            get(&binds, PageDown, BindMods::SHIFT),
            Some(Action::ScrollDown)
        );
        assert_eq!(get(&binds, Home, cmd), Some(Action::ScrollToTop));
        assert_eq!(get(&binds, End, cmd), Some(Action::ScrollToBottom));
    }

    #[test]
    fn the_text_editing_keys_of_macos_send_text() {
        let binds = mac();
        assert_eq!(get(&binds, Backspace, BindMods::CMD), text(b"\x15"));
        assert_eq!(get(&binds, Backspace, BindMods::CTRL), text(b"\x17"));
        assert_eq!(get(&binds, Backspace, BindMods::ALT), text(b"\x1b\x7f"));
        assert_eq!(get(&binds, Left, BindMods::CMD), text(b"\x01"));
        assert_eq!(get(&binds, Right, BindMods::CMD), text(b"\x05"));
        assert_eq!(get(&binds, Left, BindMods::ALT), text(b"\x1bb"));
        assert_eq!(get(&binds, Right, BindMods::ALT), text(b"\x1bf"));
    }

    #[test]
    fn the_modifiers_must_match_exactly() {
        let binds = mac();
        assert_eq!(get(&binds, Char('c'), BindMods::NONE), None);
        assert_eq!(
            get(&binds, Char('c'), BindMods::CTRL),
            None,
            "^C is not copy"
        );
        assert_eq!(get(&binds, Char('c'), BindMods::CMD_SHIFT), None);
        assert_eq!(get(&binds, Backspace, BindMods::SHIFT), None);
        assert_eq!(get(&binds, Backspace, BindMods::NONE), None);
        assert_eq!(get(&binds, Char('x'), BindMods::CMD), None);
    }

    fn bind(trigger: Trigger, action: Action) -> KeybindEntry {
        KeybindEntry::Directive(Directive::Bind(trigger, action))
    }

    fn unbind(trigger: Trigger) -> KeybindEntry {
        KeybindEntry::Directive(Directive::Unbind(trigger))
    }

    #[test]
    fn a_user_binding_replaces_the_default_for_the_same_combination() {
        let user = [
            bind(Trigger::new(Char('c'), BindMods::CMD), Action::Paste),
            bind(
                Trigger::new(Backspace, BindMods::CMD),
                Action::SendText(b"\x17".as_slice().into()),
            ),
            bind(Trigger::new(Char('j'), BindMods::CMD), Action::Copy),
        ];
        let binds = Keybinds::with_directives(mac(), &user);
        assert_eq!(get(&binds, Char('c'), BindMods::CMD), Some(Action::Paste));
        assert_eq!(get(&binds, Backspace, BindMods::CMD), text(b"\x17"));
        assert_eq!(get(&binds, Char('j'), BindMods::CMD), Some(Action::Copy));
        // The rest stays.
        assert_eq!(get(&binds, Char('v'), BindMods::CMD), Some(Action::Paste));
        assert_eq!(binds.len(), mac().len() + 1);
    }

    #[test]
    fn a_later_line_wins_over_an_earlier_one() {
        let trigger = Trigger::new(Char('j'), BindMods::CMD);
        let binds = Keybinds::with_directives(
            mac(),
            &[
                bind(trigger, Action::Copy),
                bind(trigger, Action::ClearScreen),
            ],
        );
        assert_eq!(binds.get(&trigger, false), Some(&Action::ClearScreen));
    }

    #[test]
    fn unbind_takes_out_a_default_and_a_user_binding() {
        let k = Trigger::new(Char('k'), BindMods::CMD);
        let j = Trigger::new(Char('j'), BindMods::CMD);
        let binds = Keybinds::with_directives(
            mac(),
            &[unbind(k), bind(j, Action::Copy), unbind(j), unbind(j)],
        );
        assert_eq!(binds.get(&k, false), None);
        assert_eq!(binds.get(&j, false), None, "unbind of a user binding");
        assert_eq!(binds.len(), mac().len() - 1);
        // An unbind of a combination that is not there does nothing.
        let none = Trigger::new(Char('q'), BindMods::CMD);
        assert_eq!(Keybinds::with_directives(mac(), &[unbind(none)]), mac());
    }

    #[test]
    fn clear_empties_the_table_and_what_comes_after_applies() {
        let j = Trigger::new(Char('j'), BindMods::CMD);
        let c = Trigger::new(Char('c'), BindMods::CMD);
        let binds = Keybinds::with_directives(mac(), &[KeybindEntry::Clear]);
        assert!(binds.is_empty());
        let binds = Keybinds::with_directives(
            mac(),
            &[
                bind(j, Action::Paste),
                KeybindEntry::Clear,
                bind(c, Action::Copy),
            ],
        );
        assert_eq!(binds.len(), 1, "what came before the clear is gone too");
        assert_eq!(binds.get(&c, false), Some(&Action::Copy));
        assert_eq!(binds.get(&j, false), None);
    }

    #[test]
    fn no_lines_is_the_defaults() {
        assert_eq!(Keybinds::with_directives(mac(), &[]), mac());
    }

    #[test]
    fn on_linux_cmd_is_ctrl_shift() {
        let binds = Keybinds::defaults(Platform::Linux);
        assert!(binds.map.keys().all(|trigger| !trigger.mods.cmd));
        let ctrl_shift = BindMods {
            ctrl: true,
            shift: true,
            ..BindMods::NONE
        };
        assert_eq!(get(&binds, Char('c'), ctrl_shift), Some(Action::Copy));
        assert_eq!(get(&binds, Char('v'), ctrl_shift), Some(Action::Paste));
        assert_eq!(
            get(&binds, Char('='), ctrl_shift),
            Some(Action::IncreaseFontSize)
        );
        assert_eq!(get(&binds, Backspace, ctrl_shift), text(b"\x15"));
        assert_eq!(get(&binds, Left, ctrl_shift), text(b"\x01"));
        assert_eq!(get(&binds, End, ctrl_shift), Some(Action::ScrollToBottom));
        // The rows without the platform key do not change.
        assert_eq!(get(&binds, PageUp, BindMods::SHIFT), Some(Action::ScrollUp));
        assert_eq!(get(&binds, Backspace, BindMods::CTRL), text(b"\x17"));
        assert_eq!(get(&binds, Left, BindMods::ALT), text(b"\x1bb"));
        // `cmd+,` and `cmd+shift+,` would meet at `ctrl+shift+,`.
        assert_eq!(
            get(&binds, Char(','), BindMods::CTRL),
            Some(Action::OpenConfig)
        );
        assert_eq!(
            get(&binds, Char(','), ctrl_shift),
            Some(Action::ReloadConfig)
        );
    }

    #[test]
    fn both_platforms_bind_the_same_actions() {
        let mut mac_actions: Vec<_> = mac().map.values().cloned().collect();
        let mut linux_actions: Vec<_> = Keybinds::defaults(Platform::Linux)
            .map
            .values()
            .cloned()
            .collect();
        let key = |a: &Action| format!("{a:?}");
        mac_actions.sort_by_key(key);
        mac_actions.dedup();
        linux_actions.sort_by_key(key);
        linux_actions.dedup();
        assert_eq!(mac_actions, linux_actions);
    }

    #[test]
    fn the_scroll_actions_do_not_apply_on_the_alternate_screen() {
        let binds = mac();
        let page_up = Trigger::new(PageUp, BindMods::SHIFT);
        let end = Trigger::new(End, BindMods::CMD);
        let copy = Trigger::new(Char('c'), BindMods::CMD);
        let edit = Trigger::new(Left, BindMods::CMD);
        assert_eq!(binds.get(&page_up, false), Some(&Action::ScrollUp));
        assert_eq!(binds.get(&page_up, true), None);
        assert_eq!(binds.get(&end, true), None);
        assert_eq!(binds.get(&copy, true), Some(&Action::Copy));
        assert!(binds.get(&edit, true).is_some());
    }

    #[test]
    fn a_trigger_comes_from_a_key_press() {
        let cmd = Modifiers {
            logo: true,
            meta: true,
            ..Modifiers::default()
        };
        assert_eq!(
            Trigger::from_key(Key::Text("C"), cmd),
            Some(Trigger::new(Char('c'), BindMods::CMD)),
            "case and meta do not matter"
        );
        assert_eq!(
            Trigger::from_key(Key::Text(" "), Modifiers::default()),
            Some(Trigger::new(BindKey::Space, BindMods::NONE))
        );
        assert_eq!(BindKey::from_text("cc"), None);
        assert_eq!(BindKey::from_text(""), None);
        assert_eq!(BindKey::from_text("\u{15}"), None);
        assert_eq!(
            BindKey::from_key(Key::Function(12)),
            Some(BindKey::Function(12))
        );
        assert_eq!(BindKey::from_key(Key::Function(13)), None);
        assert_eq!(
            BindKey::from_key(Key::Keypad(crate::KeypadKey::Digit(1))),
            None
        );
    }

    #[test]
    fn the_table_is_small() {
        for platform in [Platform::MacOs, Platform::Linux] {
            let binds = Keybinds::defaults(platform);
            assert!(!binds.is_empty());
            assert!(binds.heap_bytes() <= 4096, "{}", binds.heap_bytes());
        }
    }

    #[test]
    fn every_default_encodes_the_same_bytes_as_before() {
        // The editing keys of macOS gave these bytes when `encode` knew them.
        let binds = mac();
        let expected: [(BindKey, BindMods, &[u8]); 7] = [
            (Backspace, BindMods::CMD, b"\x15"),
            (Backspace, BindMods::CTRL, b"\x17"),
            (Backspace, BindMods::ALT, b"\x1b\x7f"),
            (Left, BindMods::CMD, b"\x01"),
            (Right, BindMods::CMD, b"\x05"),
            (Left, BindMods::ALT, b"\x1bb"),
            (Right, BindMods::ALT, b"\x1bf"),
        ];
        for (key, mods, bytes) in expected {
            assert_eq!(get(&binds, key, mods), text(bytes), "{key:?} {mods:?}");
        }
    }
}
