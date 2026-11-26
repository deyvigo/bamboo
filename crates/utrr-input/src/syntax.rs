//! The text of the `keybind` setting: `shortcut=action`, `shortcut=unbind` and `clear`.
//! [`parse_keybind`] reads one value and `Display` writes the canonical form back, from
//! the same tables, so what is shown can always be read again.

use std::fmt;

use crate::keybinds::{Action, BindKey, BindMods, Trigger};

/// What a `keybind` line does to the table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Directive {
    /// The sequence of keys (one or more steps) does this action from now on.
    Bind(Vec<Trigger>, Action),
    /// The sequence does nothing, and neither does what continues it.
    Unbind(Vec<Trigger>),
}

/// One line of `keybind`, in the order of the file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeybindEntry {
    /// `keybind = clear`: forget every shortcut so far, the defaults included.
    Clear,
    Directive(Directive),
}

/// Why a `keybind` value is not understood.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeybindError {
    /// There is no `=`, or nothing on one side of it.
    Expected,
    /// No key after the modifiers (`cmd+`).
    MissingKey,
    UnknownKey(String),
    UnknownModifier(String),
    DuplicateModifier(String),
    UnknownAction {
        name: String,
        suggestion: Option<&'static str>,
    },
    UnexpectedArgument(&'static str),
    /// An action that exists in the design and has not been built yet.
    NotAvailableYet(&'static str),
}

impl fmt::Display for KeybindError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Expected => f.write_str("expected `shortcut=action`"),
            Self::MissingKey => f.write_str("no key after the modifiers"),
            Self::UnknownKey(key) => write!(f, "unknown key `{key}`"),
            Self::UnknownModifier(modifier) => write!(f, "unknown modifier `{modifier}`"),
            Self::DuplicateModifier(modifier) => write!(f, "modifier `{modifier}` is repeated"),
            Self::UnknownAction { name, suggestion } => {
                write!(f, "unknown action `{name}`")?;
                match suggestion {
                    Some(close) => write!(f, "; did you mean `{close}`?"),
                    None => Ok(()),
                }
            }
            Self::UnexpectedArgument(name) => write!(f, "`{name}` takes no argument"),
            Self::NotAvailableYet(name) => write!(f, "`{name}` is not available yet"),
        }
    }
}

impl std::error::Error for KeybindError {}

/// The names of the keys that are not a single character, and the signs that have a name
/// because the syntax uses them (`+`, `=`) or because they are easy to mistake. The first
/// name of a key is the one that is written.
const KEY_NAMES: &[(&str, BindKey)] = &[
    ("enter", BindKey::Enter),
    ("tab", BindKey::Tab),
    ("backspace", BindKey::Backspace),
    ("escape", BindKey::Escape),
    ("space", BindKey::Space),
    ("up", BindKey::Up),
    ("down", BindKey::Down),
    ("left", BindKey::Left),
    ("right", BindKey::Right),
    ("home", BindKey::Home),
    ("end", BindKey::End),
    ("insert", BindKey::Insert),
    ("delete", BindKey::Delete),
    ("pageup", BindKey::PageUp),
    ("pagedown", BindKey::PageDown),
    ("plus", BindKey::Char('+')),
    ("equal", BindKey::Char('=')),
    ("minus", BindKey::Char('-')),
    ("comma", BindKey::Char(',')),
    ("period", BindKey::Char('.')),
    ("slash", BindKey::Char('/')),
    ("backslash", BindKey::Char('\\')),
    ("semicolon", BindKey::Char(';')),
    ("quote", BindKey::Char('\'')),
    ("grave", BindKey::Char('`')),
    ("bracket_left", BindKey::Char('[')),
    ("bracket_right", BindKey::Char(']')),
    // Other ways to write the same key, only read.
    ("return", BindKey::Enter),
    ("esc", BindKey::Escape),
];

/// The actions that take no argument, with their names.
const ACTIONS: &[(&str, Action)] = &[
    ("copy", Action::Copy),
    ("paste", Action::Paste),
    ("scroll_up", Action::ScrollUp),
    ("scroll_down", Action::ScrollDown),
    ("scroll_to_top", Action::ScrollToTop),
    ("scroll_to_bottom", Action::ScrollToBottom),
    ("increase_font_size", Action::IncreaseFontSize),
    ("decrease_font_size", Action::DecreaseFontSize),
    ("reset_font_size", Action::ResetFontSize),
    ("clear_screen", Action::ClearScreen),
    ("search", Action::Search),
    ("reload_config", Action::ReloadConfig),
    ("open_config", Action::OpenConfig),
];

/// Actions of the design that come with later increments. A line that names one is
/// accepted and does nothing, so a file written for the whole design does not warn.
const LATER_ACTIONS: &[&str] = &[
    "new_tab",
    "close_tab",
    "next_tab",
    "previous_tab",
    "goto_tab",
    "rename_tab",
    "new_workspace",
    "close_workspace",
    "rename_workspace",
    "next_workspace",
    "previous_workspace",
    "goto_workspace",
    "toggle_sidebar",
    "peek_sidebar",
    "move_sidebar",
    "resize_sidebar",
    "select_all",
    "jump_to_prompt",
    "toggle_fullscreen",
    "toggle_background_opacity",
    "quit",
];

/// Reads the value of a `keybind` line. `Ok(None)` is a line that is accepted and changes
/// nothing: an action of a later increment, or a sequence of keys (`ctrl+a>c`).
pub fn parse_keybind(value: &str) -> Result<Option<KeybindEntry>, KeybindError> {
    let value = value.trim();
    if value.eq_ignore_ascii_case("clear") {
        return Ok(Some(KeybindEntry::Clear));
    }
    let (shortcut, action) = value.split_once('=').ok_or(KeybindError::Expected)?;
    let (shortcut, action) = (shortcut.trim(), action.trim());
    if shortcut.is_empty() || action.is_empty() {
        return Err(KeybindError::Expected);
    }
    let steps = parse_sequence(shortcut)?;
    let (name, argument) = match action.split_once(':') {
        Some((name, argument)) => (name.trim(), Some(argument)),
        None => (action, None),
    };
    let lower = name.to_ascii_lowercase();
    if lower == "unbind" {
        return no_argument("unbind", argument)
            .map(|()| Some(KeybindEntry::Directive(Directive::Unbind(steps))));
    }
    if lower == "send_text" {
        return Err(KeybindError::NotAvailableYet("send_text"));
    }
    if LATER_ACTIONS.contains(&lower.as_str()) {
        return Ok(None);
    }
    let Some((known, action)) = ACTIONS.iter().find(|(known, _)| *known == lower) else {
        return Err(KeybindError::UnknownAction {
            suggestion: suggest(&lower),
            name: name.to_string(),
        });
    };
    no_argument(known, argument)?;
    Ok(Some(KeybindEntry::Directive(Directive::Bind(
        steps,
        action.clone(),
    ))))
}

fn no_argument(name: &'static str, argument: Option<&str>) -> Result<(), KeybindError> {
    match argument {
        Some(_) => Err(KeybindError::UnexpectedArgument(name)),
        None => Ok(()),
    }
}

/// The known action closest to `name`, if one is close enough to be a typing mistake.
fn suggest(name: &str) -> Option<&'static str> {
    ACTIONS
        .iter()
        .map(|(known, _)| (*known, distance(name, known)))
        .filter(|(_, distance)| *distance <= 2)
        .min_by_key(|(_, distance)| *distance)
        .map(|(known, _)| known)
}

/// How many characters have to be inserted, removed or changed to get from `a` to `b`.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let above = row[j + 1];
            row[j + 1] = (diagonal + usize::from(x != *y))
                .min(row[j] + 1)
                .min(above + 1);
            diagonal = above;
        }
    }
    row[b.len()]
}

/// Reads the steps of a shortcut, `ctrl+a>c`: one or more triggers separated by `>`.
pub fn parse_sequence(text: &str) -> Result<Vec<Trigger>, KeybindError> {
    text.split('>')
        .map(|step| parse_trigger(step.trim()))
        .collect()
}

/// Reads `cmd+shift+,`: modifiers, then the key.
pub fn parse_trigger(text: &str) -> Result<Trigger, KeybindError> {
    // The key is what follows the last `+`, except when the text ends in `+` itself:
    // that one is the key `plus` written as a sign, which is not allowed.
    let mut parts: Vec<&str> = text.split('+').map(str::trim).collect();
    let key = parts.pop().unwrap_or_default();
    if key.is_empty() {
        return Err(KeybindError::MissingKey);
    }
    let mut mods = BindMods::default();
    for part in parts {
        let lower = part.to_ascii_lowercase();
        let (slot, name) = match lower.as_str() {
            "cmd" | "super" => (&mut mods.cmd, "cmd"),
            "ctrl" | "control" => (&mut mods.ctrl, "ctrl"),
            "alt" | "opt" | "option" => (&mut mods.alt, "alt"),
            "shift" => (&mut mods.shift, "shift"),
            _ => return Err(KeybindError::UnknownModifier(part.to_string())),
        };
        if std::mem::replace(slot, true) {
            return Err(KeybindError::DuplicateModifier(name.to_string()));
        }
    }
    Ok(Trigger::new(parse_key(key)?, mods))
}

fn parse_key(text: &str) -> Result<BindKey, KeybindError> {
    let lower = text.to_lowercase();
    if let Some((_, key)) = KEY_NAMES.iter().find(|(name, _)| *name == lower) {
        return Ok(*key);
    }
    if let Some(number) = lower.strip_prefix('f').and_then(|n| n.parse::<u8>().ok())
        && (1..=12).contains(&number)
        && !lower.starts_with("f0")
    {
        return Ok(BindKey::Function(number));
    }
    let mut chars = lower.chars();
    match (chars.next(), chars.next()) {
        (Some(ch), None) if !ch.is_control() && !ch.is_whitespace() && !"+=>".contains(ch) => {
            Ok(BindKey::Char(ch))
        }
        _ => Err(KeybindError::UnknownKey(text.to_string())),
    }
}

impl fmt::Display for BindKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Self::Function(number) = self {
            return write!(f, "f{number}");
        }
        match KEY_NAMES.iter().find(|(_, key)| key == self) {
            Some((name, _)) => f.write_str(name),
            None => match self {
                Self::Char(ch) => write!(f, "{ch}"),
                _ => unreachable!("every other key has a name"),
            },
        }
    }
}

impl fmt::Display for Trigger {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mods = self.mods;
        for (held, name) in [
            (mods.cmd, "cmd"),
            (mods.ctrl, "ctrl"),
            (mods.alt, "alt"),
            (mods.shift, "shift"),
        ] {
            if held {
                write!(f, "{name}+")?;
            }
        }
        write!(f, "{}", self.key)
    }
}

impl fmt::Display for Action {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Self::SendText(bytes) = self {
            f.write_str("send_text:")?;
            for byte in bytes.iter() {
                match byte {
                    b'\\' => f.write_str("\\\\")?,
                    0x20..=0x7e => write!(f, "{}", *byte as char)?,
                    _ => write!(f, "\\x{byte:02x}")?,
                }
            }
            return Ok(());
        }
        match ACTIONS.iter().find(|(_, action)| action == self) {
            Some((name, _)) => f.write_str(name),
            None => unreachable!("every action without text has a name"),
        }
    }
}

/// The steps of a sequence in canonical form: `ctrl+a>c`.
pub struct Steps<'a>(pub &'a [Trigger]);

impl fmt::Display for Steps<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, step) in self.0.iter().enumerate() {
            if index > 0 {
                f.write_str(">")?;
            }
            write!(f, "{step}")?;
        }
        Ok(())
    }
}

impl fmt::Display for KeybindEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Clear => f.write_str("clear"),
            Self::Directive(Directive::Bind(steps, action)) => {
                write!(f, "{}={action}", Steps(steps))
            }
            Self::Directive(Directive::Unbind(steps)) => write!(f, "{}=unbind", Steps(steps)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use BindKey::Char;

    fn entry(text: &str) -> KeybindEntry {
        parse_keybind(text).unwrap().unwrap()
    }

    fn bind_steps(text: &str) -> (Vec<Trigger>, Action) {
        match entry(text) {
            KeybindEntry::Directive(Directive::Bind(steps, action)) => (steps, action),
            other => panic!("not a bind: {other:?}"),
        }
    }

    /// A bind of one step.
    fn bind(text: &str) -> (Trigger, Action) {
        let (steps, action) = bind_steps(text);
        assert_eq!(steps.len(), 1, "{text}");
        (steps[0], action)
    }

    fn mods(cmd: bool, ctrl: bool, alt: bool, shift: bool) -> BindMods {
        BindMods {
            shift,
            alt,
            ctrl,
            cmd,
        }
    }

    #[test]
    fn a_bind_has_modifiers_a_key_and_an_action() {
        assert_eq!(
            bind("cmd+shift+,=reload_config"),
            (
                Trigger::new(Char(','), mods(true, false, false, true)),
                Action::ReloadConfig
            )
        );
        assert_eq!(
            bind("  Ctrl + Alt + K = Clear_Screen "),
            (
                Trigger::new(Char('k'), mods(false, true, true, false)),
                Action::ClearScreen
            )
        );
    }

    #[test]
    fn the_modifiers_have_aliases() {
        let cmd = mods(true, false, false, false);
        for name in ["cmd", "super", "CMD"] {
            assert_eq!(bind(&format!("{name}+j=copy")).0.mods, cmd, "{name}");
        }
        let ctrl = mods(false, true, false, false);
        assert_eq!(bind("control+j=copy").0.mods, ctrl);
        let alt = mods(false, false, true, false);
        for name in ["alt", "opt", "option"] {
            assert_eq!(bind(&format!("{name}+j=copy")).0.mods, alt, "{name}");
        }
        assert_eq!(bind("j=copy").0.mods, BindMods::default());
    }

    #[test]
    fn the_keys_of_the_syntax_have_names() {
        let key = |text: &str| bind(&format!("cmd+{text}=copy")).0.key;
        assert_eq!(key("plus"), Char('+'));
        assert_eq!(key("equal"), Char('='));
        assert_eq!(key("minus"), Char('-'));
        assert_eq!(key("-"), Char('-'));
        assert_eq!(key("comma"), Char(','));
        assert_eq!(key(","), Char(','));
        assert_eq!(key("bracket_left"), Char('['));
        assert_eq!(key("]"), Char(']'));
        assert_eq!(key("0"), Char('0'));
        assert_eq!(key("Z"), Char('z'));
        assert_eq!(key("return"), BindKey::Enter);
        assert_eq!(key("esc"), BindKey::Escape);
        assert_eq!(key("PageUp"), BindKey::PageUp);
        assert_eq!(key("f1"), BindKey::Function(1));
        assert_eq!(key("F12"), BindKey::Function(12));
        assert_eq!(key("é"), Char('é'));
    }

    #[test]
    fn the_separators_cannot_be_keys() {
        // `=` splits the line before the key is read, so this is a bind of `cmd+` to `=copy`.
        assert_eq!(parse_keybind("cmd+==copy"), Err(KeybindError::MissingKey));
        assert_eq!(parse_keybind("cmd++=copy"), Err(KeybindError::MissingKey));
        assert_eq!(
            parse_keybind("cmd+f13=copy"),
            Err(KeybindError::UnknownKey("f13".into()))
        );
        assert_eq!(
            parse_keybind("cmd+f0=copy"),
            Err(KeybindError::UnknownKey("f0".into()))
        );
        assert_eq!(
            parse_keybind("cmd+foo=copy"),
            Err(KeybindError::UnknownKey("foo".into()))
        );
    }

    #[test]
    fn modifier_mistakes_are_reported() {
        assert_eq!(
            parse_keybind("hyper+j=copy"),
            Err(KeybindError::UnknownModifier("hyper".into()))
        );
        assert_eq!(
            parse_keybind("cmd+super+j=copy"),
            Err(KeybindError::DuplicateModifier("cmd".into()))
        );
        assert_eq!(parse_keybind("cmd+=copy"), Err(KeybindError::MissingKey));
    }

    #[test]
    fn unbind_and_clear() {
        assert_eq!(
            entry("cmd+k=unbind"),
            KeybindEntry::Directive(Directive::Unbind(vec![Trigger::new(
                Char('k'),
                mods(true, false, false, false)
            )]))
        );
        assert_eq!(entry("clear"), KeybindEntry::Clear);
        assert_eq!(entry(" CLEAR "), KeybindEntry::Clear);
        assert_eq!(
            parse_keybind("cmd+k=unbind:1"),
            Err(KeybindError::UnexpectedArgument("unbind"))
        );
    }

    #[test]
    fn the_action_mistakes_are_reported() {
        assert_eq!(
            parse_keybind("cmd+j=copi"),
            Err(KeybindError::UnknownAction {
                name: "copi".into(),
                suggestion: Some("copy")
            })
        );
        assert_eq!(
            parse_keybind("cmd+j=zzzzzzzz"),
            Err(KeybindError::UnknownAction {
                name: "zzzzzzzz".into(),
                suggestion: None
            })
        );
        assert_eq!(
            parse_keybind("cmd+j=copy:1"),
            Err(KeybindError::UnexpectedArgument("copy"))
        );
        assert_eq!(
            parse_keybind("cmd+j=send_text:abc"),
            Err(KeybindError::NotAvailableYet("send_text"))
        );
        for text in ["", "cmd+j", "=copy", "cmd+j=", "copy"] {
            assert_eq!(parse_keybind(text), Err(KeybindError::Expected), "{text:?}");
        }
    }

    #[test]
    fn what_comes_with_later_increments_is_accepted_and_ignored() {
        for text in [
            "cmd+t=new_tab",
            "cmd+1=goto_tab:1",
            "cmd+shift+l=move_sidebar:toggle",
            "cmd+q=quit",
            "ctrl+a>c=new_tab",
            "ctrl+a>b>c=goto_tab:1",
        ] {
            assert_eq!(parse_keybind(text), Ok(None), "{text}");
        }
    }

    #[test]
    fn every_action_and_key_reads_back_from_its_text() {
        for (name, action) in ACTIONS {
            assert_eq!(&action.to_string(), name);
            assert_eq!(bind(&format!("cmd+j={name}")).1, *action);
        }
        let mut keys: Vec<BindKey> = KEY_NAMES.iter().map(|(_, key)| *key).collect();
        keys.extend((1..=12).map(BindKey::Function));
        keys.extend("abcxyz019,./;'`[]\\-é".chars().map(Char));
        for key in keys {
            for mods in [
                BindMods::default(),
                mods(true, true, true, true),
                mods(false, false, true, false),
            ] {
                let trigger = Trigger::new(key, mods);
                let text = format!("{trigger}=paste");
                assert_eq!(bind(&text), (trigger, Action::Paste), "{text}");
            }
        }
    }

    #[test]
    fn the_canonical_form_is_stable() {
        let (trigger, _) = bind("SHIFT+Cmd+PLUS=copy");
        assert_eq!(trigger.to_string(), "cmd+shift+plus");
        assert_eq!(entry("alt+return=unbind").to_string(), "alt+enter=unbind");
        assert_eq!(
            entry("cmd+0=reset_font_size").to_string(),
            "cmd+0=reset_font_size"
        );
        assert_eq!(KeybindEntry::Clear.to_string(), "clear");
        assert_eq!(
            Action::SendText(b"\x1b[A\\".as_slice().into()).to_string(),
            "send_text:\\x1b[A\\\\"
        );
    }

    #[test]
    fn the_error_texts() {
        assert_eq!(
            KeybindError::UnknownAction {
                name: "copi".into(),
                suggestion: Some("copy")
            }
            .to_string(),
            "unknown action `copi`; did you mean `copy`?"
        );
        assert_eq!(
            KeybindError::UnexpectedArgument("copy").to_string(),
            "`copy` takes no argument"
        );
    }

    // --- sequences (H7.3: R1, R2) ---

    #[test]
    fn a_shortcut_can_have_several_steps() {
        let (steps, action) = bind_steps("ctrl+a>c=copy");
        assert_eq!(
            steps,
            [
                Trigger::new(Char('a'), mods(false, true, false, false)),
                Trigger::new(Char('c'), BindMods::default()),
            ]
        );
        assert_eq!(action, Action::Copy);
        let (steps, _) = bind_steps(" ctrl+a > ctrl+b > x = paste ");
        assert_eq!(steps.len(), 3);
        assert_eq!(bind_steps("cmd+j=paste").0.len(), 1);
        let unbind = entry("ctrl+a>c=unbind");
        assert_eq!(
            unbind,
            KeybindEntry::Directive(Directive::Unbind(parse_sequence("ctrl+a>c").unwrap()))
        );
    }

    #[test]
    fn every_step_is_checked() {
        assert_eq!(parse_keybind("ctrl+a>=copy"), Err(KeybindError::MissingKey));
        assert_eq!(parse_keybind(">c=copy"), Err(KeybindError::MissingKey));
        assert_eq!(
            parse_keybind("ctrl+a>>c=copy"),
            Err(KeybindError::MissingKey)
        );
        assert_eq!(
            parse_keybind("ctrl+a>nonsense=whatever"),
            Err(KeybindError::UnknownKey("nonsense".into()))
        );
        assert_eq!(
            parse_keybind("ctrl+a>hyper+c=copy"),
            Err(KeybindError::UnknownModifier("hyper".into()))
        );
        // The action is still checked after the steps.
        assert_eq!(
            parse_keybind("ctrl+a>c=copi"),
            Err(KeybindError::UnknownAction {
                name: "copi".into(),
                suggestion: Some("copy")
            })
        );
    }

    #[test]
    fn a_sequence_reads_back_from_its_canonical_form() {
        let (steps, action) = bind_steps("Ctrl+A>Shift+Plus>escape=reset_font_size");
        let text =
            KeybindEntry::Directive(Directive::Bind(steps.clone(), action.clone())).to_string();
        assert_eq!(text, "ctrl+a>shift+plus>escape=reset_font_size");
        assert_eq!(bind_steps(&text), (steps, action));
        assert_eq!(entry("ctrl+a>c=unbind").to_string(), "ctrl+a>c=unbind");
    }
}
