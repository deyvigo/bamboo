//! The table of keybindings: a key with its modifiers stands for an action. It holds the
//! defaults of `atajos.md` and the user's bindings on top of them. The syntax of the
//! `keybind` setting is not here: whoever reads the configuration builds the [`Trigger`]s
//! and [`Action`]s and gives them to [`Keybinds::with_user`].

use std::collections::HashMap;

use crate::syntax::action_rank;
use crate::{Directive, Key, KeybindEntry, Modifiers, Steps};

/// What a keybinding does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Opens a tab with a shell of its own and makes it the active one.
    NewTab,
    /// Closes the active tab, asking first when a program other than the shell runs in
    /// it.
    CloseTab,
    /// Shows the tab on the right, or the first one after the last.
    NextTab,
    /// Shows the tab on the left, or the last one before the first.
    PreviousTab,
    /// Shows the tab at this position, counting from 1, or the last one if there are
    /// fewer.
    GotoTab(u16),
    /// Edits the name of the active tab in the bar.
    RenameTab,
    /// Splits the active pane along its longer side; the new pane gets the focus.
    Split,
    /// Splits the active pane with the new one on its right.
    SplitRight,
    /// Splits the active pane with the new one below.
    SplitDown,
    /// Closes the active pane, asking first when a program other than the shell runs in
    /// it; the last pane of a tab closes the tab.
    ClosePane,
    /// Gives the focus to the pane next to the active one on this side, if there is one.
    FocusPane(PaneSide),
    /// Opens a window of the sidebar with a tab of its own and makes it the active one.
    NewWorkspace,
    /// Closes the active window of the sidebar and its tabs, asking first when a program
    /// other than the shell runs in any of them.
    CloseWorkspace,
    /// Shows the window below in the sidebar, or the first one after the last.
    NextWorkspace,
    /// Shows the window above in the sidebar, or the last one before the first.
    PreviousWorkspace,
    /// Shows the window at this position in the sidebar, counting from 1, or the last one
    /// if there are fewer.
    GotoWorkspace(u16),
    /// Edits the name of the active window in the sidebar.
    RenameWorkspace,
    /// Folds the sidebar to its column of icons, or unfolds it.
    ToggleSidebar,
    /// Shows the folded sidebar over the terminal while the shortcut is held.
    PeekSidebar,
    Copy,
    Paste,
    /// One page towards older output.
    ScrollUp,
    /// One page towards the live screen.
    ScrollDown,
    ScrollToTop,
    ScrollToBottom,
    /// Scrolls so this many prompts back (negative) or forward is at the top of the view.
    /// Never 0.
    JumpToPrompt(i16),
    /// Selects the output of the command under the pointer, or of the last one.
    SelectCommandOutput,
    IncreaseFontSize,
    DecreaseFontSize,
    ResetFontSize,
    ClearScreen,
    Search,
    ReloadConfig,
    OpenConfig,
    /// Enters or leaves full screen (native on macOS).
    ToggleFullscreen,
    /// These bytes, written to the shell as if they were typed.
    SendText(Box<[u8]>),
}

impl Action {
    /// Whether the action only exists on the normal screen. On the alternate one the keys
    /// that stand for it belong to the program.
    pub fn main_screen_only(&self) -> bool {
        matches!(
            self,
            Self::ScrollUp
                | Self::ScrollDown
                | Self::ScrollToTop
                | Self::ScrollToBottom
                | Self::JumpToPrompt(_)
                | Self::SelectCommandOutput
        )
    }
}

/// A side of the active pane, for [`Action::FocusPane`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PaneSide {
    Left,
    Right,
    Up,
    Down,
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
    const CMD_ALT: Self = Self {
        cmd: true,
        alt: true,
        ..Self::NONE
    };
    const CTRL_ALT: Self = Self {
        ctrl: true,
        alt: true,
        ..Self::NONE
    };
    const CMD_CTRL: Self = Self {
        cmd: true,
        ctrl: true,
        ..Self::NONE
    };
    const CMD_SHIFT: Self = Self {
        cmd: true,
        shift: true,
        ..Self::NONE
    };
    const CTRL_ALT_SHIFT: Self = Self {
        ctrl: true,
        alt: true,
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

    /// The shortcut as the menus of macOS write it: `⌃⌥⇧⌘` and then the key, letters in
    /// capitals, as in `⌘1` or `⇧⌘T`.
    pub fn symbols(&self) -> String {
        let mut out = String::new();
        for (held, symbol) in [
            (self.mods.ctrl, '⌃'),
            (self.mods.alt, '⌥'),
            (self.mods.shift, '⇧'),
            (self.mods.cmd, '⌘'),
        ] {
            if held {
                out.push(symbol);
            }
        }
        let key = match self.key {
            BindKey::Char(ch) => {
                out.extend(ch.to_uppercase());
                return out;
            }
            BindKey::Function(number) => {
                out.push_str(&format!("F{number}"));
                return out;
            }
            BindKey::Space => "␣",
            BindKey::Enter => "↩",
            BindKey::Tab => "⇥",
            BindKey::Backspace => "⌫",
            BindKey::Escape => "⎋",
            BindKey::Up => "↑",
            BindKey::Down => "↓",
            BindKey::Left => "←",
            BindKey::Right => "→",
            BindKey::Home => "↖",
            BindKey::End => "↘",
            BindKey::Insert => "Ins",
            BindKey::Delete => "⌦",
            BindKey::PageUp => "⇞",
            BindKey::PageDown => "⇟",
        };
        out.push_str(key);
        out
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

/// The keybindings in force, as a trie of the steps of each shortcut. It is built once and
/// shared; it does not change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Keybinds {
    root: HashMap<Trigger, Node>,
}

/// A step of the trie of shortcuts: it ends in an action, or it is the start of longer
/// sequences. It cannot be both, so a shortcut cannot also be the start of another.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Node {
    Action(Action),
    Prefix(HashMap<Trigger, Node>),
}

/// What a key press finds in the table after the steps already pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lookup<'a> {
    /// The shortcut is complete: do this.
    Action(&'a Action),
    /// A longer sequence starts like this: wait for the next step.
    Prefix,
    /// Nothing.
    None,
}

impl Keybinds {
    /// The default keybindings of `atajos.md`. On Linux the platform key is `ctrl+shift`.
    pub fn defaults(platform: Platform) -> Self {
        use BindKey::{
            Backspace, Char, Down, End, Function, Home, Left, PageDown, PageUp, Right, Up,
        };
        use BindMods as M;
        let text = |bytes: &[u8]| Action::SendText(bytes.into());
        // Each row says what it is on macOS and what it is on Linux when that is not the
        // platform key made `ctrl+shift`: `cmd+,` and `cmd+shift+,` would both become
        // `ctrl+shift+,`, so opening the configuration is `ctrl+,` there.
        let rows: Vec<(Trigger, Option<Trigger>, Action)> = vec![
            (Trigger::new(Char('t'), M::CMD), None, Action::NewTab),
            (Trigger::new(Char('w'), M::CMD), None, Action::ClosePane),
            // `cmd+alt+w` would be `ctrl+alt+shift+w` on Linux, which closes the window.
            (
                Trigger::new(Char('w'), M::CMD_ALT),
                Some(Trigger::new(Char('w'), M::CTRL_ALT)),
                Action::CloseTab,
            ),
            (Trigger::new(Char('d'), M::CMD), None, Action::Split),
            // `cmd+shift+d` would be `ctrl+shift+d` on Linux, which is `split` there.
            (
                Trigger::new(Char('d'), M::CMD_SHIFT),
                Some(Trigger::new(Char('d'), M::CTRL_ALT)),
                Action::SplitDown,
            ),
            (
                Trigger::new(Char('d'), M::CMD_ALT),
                None,
                Action::SplitRight,
            ),
            (
                Trigger::new(Left, M::CMD_CTRL),
                Some(Trigger::new(Left, M::CTRL_ALT)),
                Action::FocusPane(PaneSide::Left),
            ),
            (
                Trigger::new(Right, M::CMD_CTRL),
                Some(Trigger::new(Right, M::CTRL_ALT)),
                Action::FocusPane(PaneSide::Right),
            ),
            (
                Trigger::new(Up, M::CMD_CTRL),
                Some(Trigger::new(Up, M::CTRL_ALT)),
                Action::FocusPane(PaneSide::Up),
            ),
            (
                Trigger::new(Down, M::CMD_CTRL),
                Some(Trigger::new(Down, M::CTRL_ALT)),
                Action::FocusPane(PaneSide::Down),
            ),
            (Trigger::new(Char(']'), M::CMD_SHIFT), None, Action::NextTab),
            (
                Trigger::new(Char('['), M::CMD_SHIFT),
                None,
                Action::PreviousTab,
            ),
            (
                Trigger::new(Char('r'), M::CMD_SHIFT),
                None,
                Action::RenameTab,
            ),
            (Trigger::new(Char('n'), M::CMD), None, Action::NewWorkspace),
            // `cmd+shift+w` would be `ctrl+shift+w` on Linux, which closes the tab there.
            (
                Trigger::new(Char('w'), M::CMD_SHIFT),
                Some(Trigger::new(Char('w'), M::CTRL_ALT_SHIFT)),
                Action::CloseWorkspace,
            ),
            (Trigger::new(Down, M::CMD_ALT), None, Action::NextWorkspace),
            (
                Trigger::new(Up, M::CMD_ALT),
                None,
                Action::PreviousWorkspace,
            ),
            (
                Trigger::new(Char('b'), M::CMD_SHIFT),
                None,
                Action::ToggleSidebar,
            ),
            (
                Trigger::new(Char('p'), M::CMD_SHIFT),
                None,
                Action::PeekSidebar,
            ),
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
                Trigger::new(Char('f'), M::CMD_CTRL),
                Some(Trigger::new(Function(11), M::NONE)),
                Action::ToggleFullscreen,
            ),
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
            (
                Trigger::new(Up, M::CMD_SHIFT),
                None,
                Action::JumpToPrompt(-1),
            ),
            (
                Trigger::new(Down, M::CMD_SHIFT),
                None,
                Action::JumpToPrompt(1),
            ),
            (
                Trigger::new(Char('a'), M::CMD_SHIFT),
                None,
                Action::SelectCommandOutput,
            ),
            (Trigger::new(Backspace, M::CMD), None, text(b"\x15")),
            (Trigger::new(Backspace, M::CTRL), None, text(b"\x17")),
            (Trigger::new(Backspace, M::ALT), None, text(b"\x1b\x7f")),
            (Trigger::new(Left, M::CMD), None, text(b"\x01")),
            (Trigger::new(Right, M::CMD), None, text(b"\x05")),
            (Trigger::new(Left, M::ALT), None, text(b"\x1bb")),
            (Trigger::new(Right, M::ALT), None, text(b"\x1bf")),
        ];
        let mut rows = rows;
        rows.extend((1..=9u16).map(|n| {
            let digit = char::from_digit(u32::from(n), 10).unwrap_or('1');
            (Trigger::new(Char(digit), M::CMD), None, Action::GotoTab(n))
        }));
        // `cmd+ctrl+N` would be `ctrl+shift+N` on Linux, which is `goto_tab` there.
        rows.extend((1..=9u16).map(|n| {
            let digit = char::from_digit(u32::from(n), 10).unwrap_or('1');
            (
                Trigger::new(Char(digit), M::CMD_CTRL),
                Some(Trigger::new(Char(digit), M::CTRL_ALT)),
                Action::GotoWorkspace(n),
            )
        }));
        let mut root = HashMap::with_capacity(rows.len());
        for (mac, linux, action) in rows {
            let trigger = match platform {
                Platform::MacOs => mac,
                Platform::Linux => linux.unwrap_or_else(|| cmd_as_ctrl_shift(mac)),
            };
            // Two rows can end up at the same trigger only with the same action.
            let previous = bind(&mut root, &[trigger], action.clone());
            assert!(
                previous.is_none_or(|old| old == Node::Action(action)),
                "two default keybindings for {trigger:?}"
            );
        }
        Self { root }
    }

    /// `base` with the lines of `keybind` applied in order: `clear` empties the table,
    /// a bind puts its action on a sequence (replacing what it had, or what starts with
    /// it) and `unbind` takes the sequence out, with everything that continues it.
    pub fn with_directives(mut base: Self, entries: &[KeybindEntry]) -> Self {
        for entry in entries {
            match entry {
                KeybindEntry::Clear => base.root.clear(),
                KeybindEntry::Directive(Directive::Bind(steps, action)) => {
                    bind(&mut base.root, steps, action.clone());
                }
                KeybindEntry::Directive(Directive::Unbind(steps)) => {
                    unbind(&mut base.root, steps);
                }
            }
        }
        base
    }

    /// What the key `trigger` finds after the steps `path` were pressed. An action of
    /// [`Action::main_screen_only`] is nothing on the alternate screen.
    pub fn lookup(
        &self,
        path: &[Trigger],
        trigger: &Trigger,
        alternate_screen: bool,
    ) -> Lookup<'_> {
        let mut level = &self.root;
        for step in path {
            match level.get(step) {
                Some(Node::Prefix(children)) => level = children,
                _ => return Lookup::None,
            }
        }
        match level.get(trigger) {
            Some(Node::Action(action)) if !(alternate_screen && action.main_screen_only()) => {
                Lookup::Action(action)
            }
            Some(Node::Prefix(_)) => Lookup::Prefix,
            _ => Lookup::None,
        }
    }

    /// The action of a shortcut of one step. `alternate_screen` says the program has the
    /// alternate screen, where the actions of [`Action::main_screen_only`] do not apply.
    pub fn get(&self, trigger: &Trigger, alternate_screen: bool) -> Option<&Action> {
        match self.lookup(&[], trigger, alternate_screen) {
            Lookup::Action(action) => Some(action),
            _ => None,
        }
    }

    /// Every shortcut with its action, the sequences too, grouped by action in the order
    /// of `atajos.md` (the texts of `send_text` last, by their bytes) and, within an
    /// action, by the text of the shortcut.
    pub fn entries(&self) -> Vec<(Vec<Trigger>, &Action)> {
        fn walk<'a>(
            level: &'a HashMap<Trigger, Node>,
            path: &mut Vec<Trigger>,
            out: &mut Vec<(Vec<Trigger>, &'a Action)>,
        ) {
            for (trigger, node) in level {
                path.push(*trigger);
                match node {
                    Node::Action(action) => out.push((path.clone(), action)),
                    Node::Prefix(children) => walk(children, path, out),
                }
                path.pop();
            }
        }
        let mut out = Vec::new();
        walk(&self.root, &mut Vec::new(), &mut out);
        out.sort_by_cached_key(|(steps, action)| {
            let text = match action {
                Action::SendText(bytes) => bytes.to_vec(),
                Action::GotoTab(n) | Action::GotoWorkspace(n) => n.to_be_bytes().to_vec(),
                Action::FocusPane(side) => vec![*side as u8],
                // Backwards before forwards.
                Action::JumpToPrompt(n) => (i32::from(*n) + 0x8000).to_be_bytes().to_vec(),
                _ => Vec::new(),
            };
            (action_rank(action), text, Steps(steps).to_string())
        });
        out
    }

    /// The shortcut of a single step that does `action`, if there is one. With several,
    /// the one with the shortest text, so the choice does not depend on the table's order.
    pub fn trigger_for(&self, action: &Action) -> Option<Trigger> {
        self.root
            .iter()
            .filter(|(_, node)| matches!(node, Node::Action(found) if found == action))
            .map(|(trigger, _)| *trigger)
            .min_by_key(|trigger| {
                let text = trigger.to_string();
                (text.len(), text)
            })
    }

    /// How many shortcuts (actions) the table has.
    pub fn len(&self) -> usize {
        fn count(level: &HashMap<Trigger, Node>) -> usize {
            level
                .values()
                .map(|node| match node {
                    Node::Action(_) => 1,
                    Node::Prefix(children) => count(children),
                })
                .sum()
        }
        count(&self.root)
    }

    pub fn is_empty(&self) -> bool {
        self.root.is_empty()
    }

    /// The bytes the table takes: its maps and the text of its actions.
    pub fn heap_bytes(&self) -> usize {
        fn bytes(level: &HashMap<Trigger, Node>) -> usize {
            let slot = std::mem::size_of::<(Trigger, Node)>() + 1;
            level.capacity() * slot
                + level
                    .values()
                    .map(|node| match node {
                        Node::Action(Action::SendText(text)) => text.len(),
                        Node::Action(_) => 0,
                        Node::Prefix(children) => bytes(children),
                    })
                    .sum::<usize>()
        }
        bytes(&self.root)
    }
}

/// Puts `action` at the end of `path`. A step that was an action becomes the start of a
/// sequence, and what was at the end (an action or a whole branch) is replaced. Gives
/// back what was at the end.
fn bind(level: &mut HashMap<Trigger, Node>, path: &[Trigger], action: Action) -> Option<Node> {
    let (first, rest) = path.split_first()?;
    if rest.is_empty() {
        return level.insert(*first, Node::Action(action));
    }
    let node = level
        .entry(*first)
        .or_insert_with(|| Node::Prefix(HashMap::new()));
    if matches!(node, Node::Action(_)) {
        *node = Node::Prefix(HashMap::new());
    }
    match node {
        Node::Prefix(children) => bind(children, rest, action),
        Node::Action(_) => None,
    }
}

/// Takes out the end of `path` with what continues it, and the steps that are left with
/// nothing after it.
fn unbind(level: &mut HashMap<Trigger, Node>, path: &[Trigger]) {
    let Some((first, rest)) = path.split_first() else {
        return;
    };
    if rest.is_empty() {
        level.remove(first);
    } else if let Some(Node::Prefix(children)) = level.get_mut(first) {
        unbind(children, rest);
        if children.is_empty() {
            level.remove(first);
        }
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
    use BindKey::{Backspace, Char, Down, End, Function, Home, Left, PageDown, PageUp, Right, Up};

    /// Every shortcut of the table, with its steps.
    fn leaves(binds: &Keybinds) -> Vec<(Vec<Trigger>, Action)> {
        fn walk(
            level: &HashMap<Trigger, Node>,
            path: &mut Vec<Trigger>,
            out: &mut Vec<(Vec<Trigger>, Action)>,
        ) {
            for (trigger, node) in level {
                path.push(*trigger);
                match node {
                    Node::Action(action) => out.push((path.clone(), action.clone())),
                    Node::Prefix(children) => walk(children, path, out),
                }
                path.pop();
            }
        }
        let mut out = Vec::new();
        walk(&binds.root, &mut Vec::new(), &mut out);
        out
    }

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
        assert_eq!(
            get(&binds, Char('f'), BindMods::CMD_CTRL),
            Some(Action::ToggleFullscreen)
        );
        assert_eq!(get(&binds, Function(11), BindMods::NONE), None);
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
        KeybindEntry::Directive(Directive::Bind(vec![trigger], action))
    }

    fn unbind(trigger: Trigger) -> KeybindEntry {
        KeybindEntry::Directive(Directive::Unbind(vec![trigger]))
    }

    #[test]
    fn a_trigger_is_written_with_the_symbols_of_macos() {
        let symbols = |key, mods| Trigger::new(key, mods).symbols();
        assert_eq!(symbols(Char('1'), BindMods::CMD), "⌘1");
        assert_eq!(symbols(Char('t'), BindMods::CMD_SHIFT), "⇧⌘T");
        let all = BindMods {
            shift: true,
            alt: true,
            ctrl: true,
            cmd: true,
        };
        assert_eq!(symbols(Left, all), "⌃⌥⇧⌘←");
        assert_eq!(symbols(Function(5), BindMods::NONE), "F5");
    }

    #[test]
    fn each_tab_finds_the_shortcut_that_goes_to_it() {
        let binds = mac();
        let goto = |n| binds.trigger_for(&Action::GotoTab(n)).map(|t| t.symbols());
        assert_eq!(goto(1).as_deref(), Some("⌘1"));
        assert_eq!(goto(9).as_deref(), Some("⌘9"));
        assert_eq!(goto(10), None);
        let binds = Keybinds::with_directives(
            mac(),
            &[
                unbind(Trigger::new(Char('3'), BindMods::CMD)),
                bind(Trigger::new(Char('3'), BindMods::CTRL), Action::GotoTab(3)),
            ],
        );
        assert_eq!(
            binds
                .trigger_for(&Action::GotoTab(3))
                .map(|t| t.symbols())
                .as_deref(),
            Some("⌃3")
        );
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
        assert!(
            leaves(&binds)
                .iter()
                .all(|(steps, _)| steps.iter().all(|t| !t.mods.cmd))
        );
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
        let mut mac_actions: Vec<_> = leaves(&mac()).into_iter().map(|(_, a)| a).collect();
        let mut linux_actions: Vec<_> = leaves(&Keybinds::defaults(Platform::Linux))
            .into_iter()
            .map(|(_, a)| a)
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
            // Under 8 KiB: the map of the first steps doubled its buckets with the
            // shortcuts of the panes (H13.1).
            assert!(binds.heap_bytes() <= 8192, "{}", binds.heap_bytes());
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

    // --- sequences (H7.3: R3 to R6) ---

    fn t(text: &str) -> Trigger {
        crate::parse_trigger(text).unwrap()
    }

    fn seq(text: &str) -> Vec<Trigger> {
        crate::parse_sequence(text).unwrap()
    }

    fn bind_seq(text: &str, action: Action) -> KeybindEntry {
        KeybindEntry::Directive(Directive::Bind(seq(text), action))
    }

    fn unbind_seq(text: &str) -> KeybindEntry {
        KeybindEntry::Directive(Directive::Unbind(seq(text)))
    }

    fn empty_with(entries: &[KeybindEntry]) -> Keybinds {
        Keybinds::with_directives(
            Keybinds::with_directives(mac(), &[KeybindEntry::Clear]),
            entries,
        )
    }

    #[test]
    fn a_sequence_is_a_prefix_and_then_an_action() {
        let binds = empty_with(&[bind_seq("ctrl+a>c", Action::Copy)]);
        assert_eq!(binds.len(), 1);
        assert_eq!(binds.lookup(&[], &t("ctrl+a"), false), Lookup::Prefix);
        assert_eq!(
            binds.lookup(&[t("ctrl+a")], &t("c"), false),
            Lookup::Action(&Action::Copy)
        );
        assert_eq!(binds.lookup(&[t("ctrl+a")], &t("x"), false), Lookup::None);
        assert_eq!(binds.lookup(&[], &t("c"), false), Lookup::None);
        // The prefix alone is not an action.
        assert_eq!(binds.get(&t("ctrl+a"), false), None);
    }

    #[test]
    fn sequences_can_be_longer_and_share_their_start() {
        let binds = empty_with(&[
            bind_seq("ctrl+a>b>c", Action::Copy),
            bind_seq("ctrl+a>b>d", Action::Paste),
            bind_seq("ctrl+a>e", Action::Search),
        ]);
        assert_eq!(binds.len(), 3);
        let a = t("ctrl+a");
        assert_eq!(binds.lookup(&[a], &t("b"), false), Lookup::Prefix);
        assert_eq!(
            binds.lookup(&[a, t("b")], &t("d"), false),
            Lookup::Action(&Action::Paste)
        );
        assert_eq!(
            binds.lookup(&[a], &t("e"), false),
            Lookup::Action(&Action::Search)
        );
        assert_eq!(binds.lookup(&[a, t("e")], &t("c"), false), Lookup::None);
    }

    #[test]
    fn a_node_is_an_action_or_a_prefix_and_the_last_line_wins() {
        // A sequence over a shortcut takes its place.
        let binds = empty_with(&[
            bind(t("ctrl+a"), Action::Copy),
            bind_seq("ctrl+a>c", Action::Paste),
        ]);
        assert_eq!(binds.get(&t("ctrl+a"), false), None);
        assert_eq!(binds.lookup(&[], &t("ctrl+a"), false), Lookup::Prefix);
        assert_eq!(binds.len(), 1);
        // A shortcut over a sequence drops everything that continued it.
        let binds = empty_with(&[
            bind_seq("ctrl+a>c", Action::Paste),
            bind_seq("ctrl+a>d>e", Action::Paste),
            bind(t("ctrl+a"), Action::Copy),
        ]);
        assert_eq!(binds.get(&t("ctrl+a"), false), Some(&Action::Copy));
        assert_eq!(binds.len(), 1);
    }

    #[test]
    fn unbind_takes_out_a_sequence_and_the_prefixes_left_empty() {
        let binds = empty_with(&[
            bind_seq("ctrl+a>b>c", Action::Copy),
            bind_seq("ctrl+a>e", Action::Search),
            unbind_seq("ctrl+a>b>c"),
        ]);
        assert_eq!(binds.len(), 1);
        assert_eq!(binds.lookup(&[t("ctrl+a")], &t("b"), false), Lookup::None);
        let binds = Keybinds::with_directives(binds, &[unbind_seq("ctrl+a>e")]);
        assert!(binds.is_empty(), "the empty prefix is gone too");
    }

    #[test]
    fn unbind_of_a_prefix_takes_out_everything_after_it() {
        let binds = empty_with(&[
            bind_seq("ctrl+a>b", Action::Copy),
            bind_seq("ctrl+a>c>d", Action::Paste),
            bind_seq("ctrl+b>x", Action::Search),
            unbind_seq("ctrl+a"),
        ]);
        assert_eq!(binds.len(), 1);
        assert_eq!(binds.lookup(&[], &t("ctrl+a"), false), Lookup::None);
        assert_eq!(binds.lookup(&[], &t("ctrl+b"), false), Lookup::Prefix);
        // An unbind of a sequence that is not there does nothing.
        let same = Keybinds::with_directives(
            binds.clone(),
            &[unbind_seq("ctrl+z>q"), unbind_seq("ctrl+b>x>y")],
        );
        assert_eq!(same, binds);
    }

    #[test]
    fn a_sequence_over_a_default_replaces_it() {
        let binds = Keybinds::with_directives(mac(), &[bind_seq("cmd+k>x", Action::Copy)]);
        assert_eq!(binds.lookup(&[], &t("cmd+k"), false), Lookup::Prefix);
        assert_eq!(binds.get(&t("cmd+k"), false), None, "clear_screen is gone");
        assert_eq!(binds.len(), mac().len());
    }

    #[test]
    fn the_scroll_actions_of_a_sequence_do_not_apply_on_the_alternate_screen() {
        let binds = empty_with(&[bind_seq("ctrl+a>u", Action::ScrollUp)]);
        assert_eq!(
            binds.lookup(&[t("ctrl+a")], &t("u"), false),
            Lookup::Action(&Action::ScrollUp)
        );
        assert_eq!(binds.lookup(&[t("ctrl+a")], &t("u"), true), Lookup::None);
    }

    #[test]
    fn the_table_with_sequences_counts_its_bytes() {
        let small = mac().heap_bytes();
        let binds = Keybinds::with_directives(
            mac(),
            &[
                bind_seq("ctrl+a>b>c", Action::Copy),
                bind_seq("ctrl+a>d", Action::Paste),
            ],
        );
        assert!(binds.heap_bytes() > small);
        assert!(binds.heap_bytes() <= 8192, "{}", binds.heap_bytes());
    }

    #[test]
    fn the_text_of_send_text_counts_in_the_bytes() {
        let small = mac().heap_bytes();
        let text = vec![b'x'; 1000];
        let binds = Keybinds::with_directives(
            mac(),
            &[bind_seq("cmd+j", Action::SendText(text.as_slice().into()))],
        );
        assert!(binds.heap_bytes() >= small + 1000, "{}", binds.heap_bytes());
    }

    // --- entries (H7.5: R3, R6) ---

    fn listed(binds: &Keybinds) -> Vec<String> {
        binds
            .entries()
            .into_iter()
            .map(|(steps, action)| format!("{}={action}", Steps(&steps)))
            .collect()
    }

    #[test]
    fn entries_group_by_action_and_then_by_shortcut() {
        let binds = empty_with(&[
            bind_seq("cmd+j", Action::SendText(b"b".as_slice().into())),
            bind_seq("ctrl+a>c", Action::Copy),
            bind_seq("cmd+v", Action::Paste),
            bind_seq("cmd+c", Action::Copy),
            bind_seq("cmd+k", Action::SendText(b"a".as_slice().into())),
            bind_seq("ctrl+a>b>x", Action::ReloadConfig),
        ]);
        assert_eq!(
            listed(&binds),
            [
                "cmd+c=copy",
                "ctrl+a>c=copy",
                "cmd+v=paste",
                "ctrl+a>b>x=reload_config",
                "cmd+k=send_text:a",
                "cmd+j=send_text:b",
            ]
        );
        assert_eq!(binds.entries().len(), binds.len());
    }

    #[test]
    fn entries_of_the_defaults_are_all_there_and_stable() {
        let binds = mac();
        let first = listed(&binds);
        assert_eq!(first.len(), binds.len());
        assert_eq!(first[0], "cmd+t=new_tab");
        assert_eq!(listed(&binds.clone()), first);
        assert!(listed(&Keybinds::with_directives(mac(), &[KeybindEntry::Clear])).is_empty());
    }

    // --- tabs (H8.1: R1) ---

    #[test]
    fn a_new_tab_is_cmd_t_on_macos_and_ctrl_shift_t_on_linux() {
        assert_eq!(get(&mac(), Char('t'), BindMods::CMD), Some(Action::NewTab));
        let linux = Keybinds::defaults(Platform::Linux);
        let ctrl_shift = BindMods {
            ctrl: true,
            shift: true,
            ..BindMods::NONE
        };
        assert_eq!(get(&linux, Char('t'), ctrl_shift), Some(Action::NewTab));
        assert!(!Action::NewTab.main_screen_only());
    }

    #[test]
    fn a_new_window_is_cmd_n_on_macos_and_ctrl_shift_n_on_linux() {
        assert_eq!(
            get(&mac(), Char('n'), BindMods::CMD),
            Some(Action::NewWorkspace)
        );
        let linux = Keybinds::defaults(Platform::Linux);
        let ctrl_shift = BindMods {
            ctrl: true,
            shift: true,
            ..BindMods::NONE
        };
        assert_eq!(
            get(&linux, Char('n'), ctrl_shift),
            Some(Action::NewWorkspace)
        );
        assert!(!Action::NewWorkspace.main_screen_only());
    }

    #[test]
    fn a_window_closes_with_cmd_shift_w_and_has_no_shortcut_to_rename() {
        assert_eq!(
            get(&mac(), Char('w'), BindMods::CMD_SHIFT),
            Some(Action::CloseWorkspace)
        );
        let linux = Keybinds::defaults(Platform::Linux);
        assert_eq!(
            get(&linux, Char('w'), BindMods::CTRL_ALT_SHIFT),
            Some(Action::CloseWorkspace)
        );
        let ctrl_shift = BindMods {
            ctrl: true,
            shift: true,
            ..BindMods::NONE
        };
        assert_eq!(get(&linux, Char('w'), ctrl_shift), Some(Action::ClosePane));
        for platform in [Platform::MacOs, Platform::Linux] {
            let binds = Keybinds::defaults(platform);
            assert!(
                leaves(&binds)
                    .iter()
                    .all(|(_, action)| *action != Action::RenameWorkspace),
                "{platform:?}"
            );
        }
        assert!(!Action::CloseWorkspace.main_screen_only());
        assert!(!Action::RenameWorkspace.main_screen_only());
    }

    #[test]
    fn the_focus_moves_between_panes_with_cmd_ctrl_arrows() {
        use BindKey::{Down, Left, Right, Up};
        let linux = Keybinds::defaults(Platform::Linux);
        for (key, side) in [
            (Left, PaneSide::Left),
            (Right, PaneSide::Right),
            (Up, PaneSide::Up),
            (Down, PaneSide::Down),
        ] {
            let wanted = Some(Action::FocusPane(side));
            assert_eq!(get(&mac(), key, BindMods::CMD_CTRL), wanted);
            assert_eq!(get(&linux, key, BindMods::CTRL_ALT), wanted);
        }
        assert!(!Action::FocusPane(PaneSide::Up).main_screen_only());
    }

    #[test]
    fn peeking_at_the_sidebar_is_cmd_shift_p_on_macos_and_ctrl_shift_p_on_linux() {
        assert_eq!(
            get(&mac(), Char('p'), BindMods::CMD_SHIFT),
            Some(Action::PeekSidebar)
        );
        let linux = Keybinds::defaults(Platform::Linux);
        let ctrl_shift = BindMods {
            ctrl: true,
            shift: true,
            ..BindMods::NONE
        };
        assert_eq!(
            get(&linux, Char('p'), ctrl_shift),
            Some(Action::PeekSidebar)
        );
        assert!(!Action::PeekSidebar.main_screen_only());
        assert_eq!(
            mac().get(&Trigger::new(Char('p'), BindMods::CMD_SHIFT), true),
            Some(&Action::PeekSidebar),
            "it works on the alternate screen too"
        );
    }

    #[test]
    fn the_sidebar_folds_with_cmd_shift_b_on_macos_and_ctrl_shift_b_on_linux() {
        assert_eq!(
            get(&mac(), Char('b'), BindMods::CMD_SHIFT),
            Some(Action::ToggleSidebar)
        );
        let linux = Keybinds::defaults(Platform::Linux);
        let ctrl_shift = BindMods {
            ctrl: true,
            shift: true,
            ..BindMods::NONE
        };
        assert_eq!(
            get(&linux, Char('b'), ctrl_shift),
            Some(Action::ToggleSidebar)
        );
        assert!(!Action::ToggleSidebar.main_screen_only());
        assert_eq!(
            get(&mac(), Char('w'), BindMods::CMD),
            Some(Action::ClosePane)
        );
        assert_eq!(get(&linux, Char('w'), ctrl_shift), Some(Action::ClosePane));
        assert!(!Action::CloseTab.main_screen_only());
    }

    #[test]
    fn switching_tabs_has_its_defaults_on_both_platforms() {
        let ctrl_shift = BindMods {
            ctrl: true,
            shift: true,
            ..BindMods::NONE
        };
        let linux = Keybinds::defaults(Platform::Linux);
        for (key, action) in [(']', Action::NextTab), ('[', Action::PreviousTab)] {
            assert_eq!(
                get(&mac(), Char(key), BindMods::CMD_SHIFT),
                Some(action.clone())
            );
            assert_eq!(get(&linux, Char(key), ctrl_shift), Some(action.clone()));
            assert!(!action.main_screen_only());
        }
        for n in 1..=9u16 {
            let digit = char::from_digit(u32::from(n), 10).unwrap();
            assert_eq!(
                get(&mac(), Char(digit), BindMods::CMD),
                Some(Action::GotoTab(n))
            );
            assert_eq!(
                get(&linux, Char(digit), ctrl_shift),
                Some(Action::GotoTab(n))
            );
        }
        assert_eq!(
            get(&mac(), Char('0'), BindMods::CMD),
            Some(Action::ResetFontSize)
        );
        assert!(!Action::GotoTab(1).main_screen_only());
        assert_eq!(
            mac().get(&Trigger::new(Char('2'), BindMods::CMD), true),
            Some(&Action::GotoTab(2)),
            "it works on the alternate screen too"
        );
    }

    #[test]
    fn switching_windows_has_its_defaults_on_both_platforms() {
        let linux = Keybinds::defaults(Platform::Linux);
        let ctrl_shift_alt = BindMods {
            ctrl: true,
            shift: true,
            alt: true,
            ..BindMods::NONE
        };
        for (key, action) in [
            (Down, Action::NextWorkspace),
            (Up, Action::PreviousWorkspace),
        ] {
            assert_eq!(get(&mac(), key, BindMods::CMD_ALT), Some(action.clone()));
            assert_eq!(get(&linux, key, ctrl_shift_alt), Some(action.clone()));
            assert!(!action.main_screen_only());
        }
        let ctrl_shift = BindMods {
            ctrl: true,
            shift: true,
            ..BindMods::NONE
        };
        for n in 1..=9u16 {
            let digit = char::from_digit(u32::from(n), 10).unwrap();
            assert_eq!(
                get(&mac(), Char(digit), BindMods::CMD_CTRL),
                Some(Action::GotoWorkspace(n))
            );
            assert_eq!(
                get(&linux, Char(digit), BindMods::CTRL_ALT),
                Some(Action::GotoWorkspace(n))
            );
            // On Linux `ctrl+shift+N` stays `goto_tab`.
            assert_eq!(
                get(&linux, Char(digit), ctrl_shift),
                Some(Action::GotoTab(n))
            );
        }
        assert!(!Action::GotoWorkspace(1).main_screen_only());
        assert_eq!(
            mac().get(&Trigger::new(Char('2'), BindMods::CMD_CTRL), true),
            Some(&Action::GotoWorkspace(2)),
            "it works on the alternate screen too"
        );
    }

    #[test]
    fn goto_workspace_is_listed_in_order_after_previous_workspace() {
        let listed: Vec<String> = mac()
            .entries()
            .into_iter()
            .map(|(_, action)| action.to_string())
            .collect();
        let at = |name: &str| listed.iter().position(|listed| listed == name).unwrap();
        assert_eq!(at("goto_workspace:1"), at("previous_workspace") + 1);
        for n in 1..9 {
            assert_eq!(
                at(&format!("goto_workspace:{}", n + 1)),
                at(&format!("goto_workspace:{n}")) + 1
            );
        }
    }

    #[test]
    fn rename_tab_is_cmd_shift_r_on_macos_and_ctrl_shift_r_on_linux() {
        let ctrl_shift = BindMods {
            ctrl: true,
            shift: true,
            ..BindMods::NONE
        };
        assert_eq!(
            get(&mac(), Char('r'), BindMods::CMD_SHIFT),
            Some(Action::RenameTab)
        );
        assert_eq!(
            get(&Keybinds::defaults(Platform::Linux), Char('r'), ctrl_shift),
            Some(Action::RenameTab)
        );
        assert!(!Action::RenameTab.main_screen_only());
    }

    #[test]
    fn the_tab_numbers_are_listed_in_order_after_previous_tab() {
        let listed = listed(&mac());
        let at = |entry: &str| listed.iter().position(|line| line == entry).unwrap();
        assert!(at("cmd+shift+bracket_left=previous_tab") < at("cmd+1=goto_tab:1"));
        for n in 1..9 {
            assert!(
                at(&format!("cmd+{n}=goto_tab:{n}"))
                    < at(&format!("cmd+{}=goto_tab:{}", n + 1, n + 1))
            );
        }
        assert!(at("cmd+9=goto_tab:9") < at("cmd+shift+r=rename_tab"));
        assert!(at("cmd+shift+r=rename_tab") < at("cmd+c=copy"));
        assert_eq!(
            mac().get(&Trigger::new(Char('t'), BindMods::CMD), true),
            Some(&Action::NewTab),
            "it works on the alternate screen too"
        );
    }

    // --- full screen (H7.7: R1, R2) ---

    #[test]
    fn full_screen_is_cmd_ctrl_f_on_macos_and_f11_on_linux() {
        let linux = Keybinds::defaults(Platform::Linux);
        assert_eq!(
            get(&linux, Function(11), BindMods::NONE),
            Some(Action::ToggleFullscreen)
        );
        assert_eq!(get(&linux, Char('f'), BindMods::CMD_CTRL), None);
        assert_eq!(
            get(
                &linux,
                Char('f'),
                BindMods {
                    ctrl: true,
                    shift: true,
                    ..BindMods::NONE
                }
            ),
            Some(Action::Search),
            "the platform key of linux is not involved"
        );
        assert!(!Action::ToggleFullscreen.main_screen_only());
        assert_eq!(
            mac().get(&Trigger::new(Char('f'), BindMods::CMD_CTRL), true),
            Some(&Action::ToggleFullscreen),
            "it works on the alternate screen too"
        );
    }
}
