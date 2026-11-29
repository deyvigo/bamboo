//! The text of the `keybind` setting: `shortcut=action`, `shortcut=unbind` and `clear`.
//! [`parse_keybind`] reads one value and `Display` writes the canonical form back, from
//! the same tables, so what is shown can always be read again.

use std::fmt;

use crate::keybinds::{Action, BindKey, BindMods, PaneSide, Trigger};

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
    /// `send_text` without a text after the `:`.
    MissingText,
    /// `goto_tab` without a tab number from 1 after the `:`.
    TabNumber,
    /// `goto_workspace` without a window number from 1 after the `:`.
    WorkspaceNumber,
    /// `focus_pane` without `left`, `right`, `up` or `down` after the `:`.
    PaneSide,
    /// `jump_to_prompt` without a number of prompts other than 0 after the `:`.
    PromptCount,
    /// A `\` followed by something that is not an escape of the text.
    UnknownEscape(char),
    /// `\x` not followed by two hex digits.
    BadHexEscape,
    /// The text ends in a `\` with nothing after it.
    TrailingBackslash,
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
            Self::MissingText => f.write_str("`send_text` needs some text"),
            Self::TabNumber => {
                f.write_str("`goto_tab` needs a tab number from 1, as in `goto_tab:3`")
            }
            Self::WorkspaceNumber => f.write_str(
                "`goto_workspace` needs a window number from 1, as in `goto_workspace:3`",
            ),
            Self::PaneSide => f.write_str(
                "`focus_pane` needs a side, `left`, `right`, `up` or `down`, as in `focus_pane:left`",
            ),
            Self::PromptCount => f.write_str(
                "`jump_to_prompt` needs a number of prompts other than 0, as in `jump_to_prompt:-1`",
            ),
            Self::UnknownEscape(ch) => write!(
                f,
                "unknown escape `\\{ch}` in the text; use `\\xNN`, `\\n`, `\\r`, `\\t` or `\\\\`"
            ),
            Self::BadHexEscape => f.write_str("`\\x` needs two hex digits"),
            Self::TrailingBackslash => f.write_str("the text ends in a lone `\\`"),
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

/// The actions that take no argument, with their names and what they do, in the order of
/// `atajos.md`. The order is the one of `+list-actions` and `+list-keybinds`.
const ACTIONS: &[(&str, Action, &str)] = &[
    (
        "new_tab",
        Action::NewTab,
        "Opens a new tab with its own shell",
    ),
    (
        "close_tab",
        Action::CloseTab,
        "Closes the active tab, asking first if a program is running",
    ),
    (
        "next_tab",
        Action::NextTab,
        "Shows the tab on the right, or the first one after the last",
    ),
    (
        "previous_tab",
        Action::PreviousTab,
        "Shows the tab on the left, or the last one before the first",
    ),
    (
        "rename_tab",
        Action::RenameTab,
        "Edits the name of the active tab in the bar",
    ),
    (
        "split",
        Action::Split,
        "Splits the active pane in two along its longer side; the new pane gets the focus",
    ),
    (
        "split_right",
        Action::SplitRight,
        "Splits the active pane with the new one on its right",
    ),
    (
        "split_down",
        Action::SplitDown,
        "Splits the active pane with the new one below",
    ),
    (
        "close_pane",
        Action::ClosePane,
        "Closes the active pane, asking first if a program is running; the last one closes the tab",
    ),
    (
        "new_workspace",
        Action::NewWorkspace,
        "Opens a new window in the sidebar, with a tab of its own",
    ),
    (
        "close_workspace",
        Action::CloseWorkspace,
        "Closes the active window of the sidebar, asking first if a program is running",
    ),
    (
        "next_workspace",
        Action::NextWorkspace,
        "Shows the window below in the sidebar, or the first one after the last",
    ),
    (
        "previous_workspace",
        Action::PreviousWorkspace,
        "Shows the window above in the sidebar, or the last one before the first",
    ),
    (
        "rename_workspace",
        Action::RenameWorkspace,
        "Edits the name of the active window in the sidebar",
    ),
    (
        "toggle_sidebar",
        Action::ToggleSidebar,
        "Folds the sidebar to its column of icons, or unfolds it",
    ),
    (
        "peek_sidebar",
        Action::PeekSidebar,
        "Shows the folded sidebar over the terminal while the shortcut is held",
    ),
    (
        "copy",
        Action::Copy,
        "Copies the selection to the clipboard",
    ),
    ("paste", Action::Paste, "Pastes the clipboard"),
    (
        "clear_screen",
        Action::ClearScreen,
        "Clears the history and asks the shell to clear the screen",
    ),
    (
        "scroll_up",
        Action::ScrollUp,
        "Scrolls one page towards older output (main screen only)",
    ),
    (
        "scroll_down",
        Action::ScrollDown,
        "Scrolls one page towards the live screen (main screen only)",
    ),
    (
        "scroll_to_top",
        Action::ScrollToTop,
        "Scrolls to the oldest line of the history (main screen only)",
    ),
    (
        "scroll_to_bottom",
        Action::ScrollToBottom,
        "Scrolls back to the live screen (main screen only)",
    ),
    (
        "select_command_output",
        Action::SelectCommandOutput,
        "Selects the output of the command under the pointer, or of the last one (main screen only)",
    ),
    (
        "search",
        Action::Search,
        "Searches the output (not available yet)",
    ),
    (
        "increase_font_size",
        Action::IncreaseFontSize,
        "Makes the font one point bigger",
    ),
    (
        "decrease_font_size",
        Action::DecreaseFontSize,
        "Makes the font one point smaller",
    ),
    (
        "reset_font_size",
        Action::ResetFontSize,
        "Goes back to the font size of the configuration file",
    ),
    (
        "toggle_fullscreen",
        Action::ToggleFullscreen,
        "Enters or leaves full screen",
    ),
    (
        "open_config",
        Action::OpenConfig,
        "Opens the configuration file (not available yet)",
    ),
    (
        "reload_config",
        Action::ReloadConfig,
        "Reads the configuration file again",
    ),
];

/// How `goto_tab` is listed, with what it does.
const GOTO_TAB: (&str, &str) = (
    "goto_tab:<n>",
    "Shows the tab at position <n>, or the last one if there are fewer",
);

/// How `goto_workspace` is listed, with what it does.
const GOTO_WORKSPACE: (&str, &str) = (
    "goto_workspace:<n>",
    "Shows the window at position <n> in the sidebar, or the last one if there are fewer",
);

/// How `focus_pane` is listed, with what it does.
const FOCUS_PANE: (&str, &str) = (
    "focus_pane:<side>",
    "Gives the focus to the pane on the left, right, up or down of the active one",
);

/// The sides of `focus_pane`, as they are written.
const PANE_SIDES: &[(&str, PaneSide)] = &[
    ("left", PaneSide::Left),
    ("right", PaneSide::Right),
    ("up", PaneSide::Up),
    ("down", PaneSide::Down),
];

/// How `jump_to_prompt` is listed, with what it does.
const JUMP_TO_PROMPT: (&str, &str) = (
    "jump_to_prompt:<n>",
    "Scrolls to the prompt <n> back (-1) or forward (+1), marked by the shell integration (main screen only)",
);

/// The actions a shortcut can have, with what they do, for `+list-actions`: those without
/// an argument, with `goto_tab` after `previous_tab` and `goto_workspace` after
/// `previous_workspace`, then `send_text` and `unbind`.
pub fn actions() -> impl Iterator<Item = (&'static str, &'static str)> {
    ACTIONS
        .iter()
        .flat_map(|(name, action, description)| {
            let goto = match action {
                Action::PreviousTab => Some(GOTO_TAB),
                Action::PreviousWorkspace => Some(GOTO_WORKSPACE),
                Action::ClosePane => Some(FOCUS_PANE),
                Action::ScrollToBottom => Some(JUMP_TO_PROMPT),
                _ => None,
            };
            std::iter::once((*name, *description)).chain(goto)
        })
        .chain([
            (
                "send_text:<text>",
                "Writes <text> to the shell, with \\xNN, \\n, \\r, \\t and \\\\ escapes",
            ),
            (
                "unbind",
                "Leaves the shortcut without an action, so the key goes to the program",
            ),
        ])
}

/// Where an action goes in the lists: twice its place in [`ACTIONS`], so that `goto_tab`
/// fits right after `previous_tab` (and `goto_workspace` after `previous_workspace`), and
/// `send_text` after all of them.
pub(crate) fn action_rank(action: &Action) -> usize {
    let place = |wanted: &Action| {
        ACTIONS
            .iter()
            .position(|(_, known, _)| known == wanted)
            .unwrap_or(ACTIONS.len())
    };
    match action {
        Action::GotoTab(_) => 2 * place(&Action::PreviousTab) + 1,
        Action::GotoWorkspace(_) => 2 * place(&Action::PreviousWorkspace) + 1,
        Action::JumpToPrompt(_) => 2 * place(&Action::ScrollToBottom) + 1,
        Action::FocusPane(_) => 2 * place(&Action::ClosePane) + 1,
        action => 2 * place(action),
    }
}

/// Actions of the design that come with later increments. A line that names one is
/// accepted and does nothing, so a file written for the whole design does not warn.
const LATER_ACTIONS: &[&str] = &[
    "move_sidebar",
    "resize_sidebar",
    "select_all",
    "toggle_background_opacity",
    "quit",
];

/// Reads the value of a `keybind` line. `Ok(None)` is a line that is accepted and changes
/// nothing: an action of a later increment.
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
    if lower == "goto_tab" {
        let n = parse_position(argument, KeybindError::TabNumber)?;
        return Ok(Some(KeybindEntry::Directive(Directive::Bind(
            steps,
            Action::GotoTab(n),
        ))));
    }
    if lower == "goto_workspace" {
        let n = parse_position(argument, KeybindError::WorkspaceNumber)?;
        return Ok(Some(KeybindEntry::Directive(Directive::Bind(
            steps,
            Action::GotoWorkspace(n),
        ))));
    }
    if lower == "focus_pane" {
        let wanted = argument.map(str::trim).unwrap_or_default();
        let side = PANE_SIDES
            .iter()
            .find(|(name, _)| name.eq_ignore_ascii_case(wanted))
            .map(|(_, side)| *side)
            .ok_or(KeybindError::PaneSide)?;
        return Ok(Some(KeybindEntry::Directive(Directive::Bind(
            steps,
            Action::FocusPane(side),
        ))));
    }
    if lower == "jump_to_prompt" {
        let n = parse_count(argument).ok_or(KeybindError::PromptCount)?;
        return Ok(Some(KeybindEntry::Directive(Directive::Bind(
            steps,
            Action::JumpToPrompt(n),
        ))));
    }
    if lower == "send_text" {
        let text = parse_text(argument.unwrap_or_default())?;
        return Ok(Some(KeybindEntry::Directive(Directive::Bind(
            steps,
            Action::SendText(text.into()),
        ))));
    }
    if LATER_ACTIONS.contains(&lower.as_str()) {
        return Ok(None);
    }
    let Some((known, action, _)) = ACTIONS.iter().find(|(known, _, _)| *known == lower) else {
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
        .map(|(known, _, _)| (*known, distance(name, known)))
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

/// The position of `goto_tab:N` or `goto_workspace:N`: an integer from 1. Anything else
/// is `error`.
fn parse_position(argument: Option<&str>, error: KeybindError) -> Result<u16, KeybindError> {
    argument
        .map(str::trim)
        .filter(|text| text.bytes().all(|byte| byte.is_ascii_digit()))
        .and_then(|text| text.parse::<u16>().ok())
        .filter(|&n| n >= 1)
        .ok_or(error)
}

/// The count of `jump_to_prompt:N`: an integer other than 0, with an optional sign.
fn parse_count(argument: Option<&str>) -> Option<i16> {
    let text = argument?.trim();
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse::<i16>().ok().filter(|&n| n != 0)
}

/// Reads the text of `send_text`, as it is written after the `:`, into the bytes it sends:
/// `\xNN`, `\n`, `\r`, `\t` and `\\` are escapes and every other character is its UTF-8.
fn parse_text(text: &str) -> Result<Vec<u8>, KeybindError> {
    if text.is_empty() {
        return Err(KeybindError::MissingText);
    }
    let mut bytes = Vec::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            bytes.extend_from_slice(ch.encode_utf8(&mut [0; 4]).as_bytes());
            continue;
        }
        match chars.next() {
            Some('n') => bytes.push(b'\n'),
            Some('r') => bytes.push(b'\r'),
            Some('t') => bytes.push(b'\t'),
            Some('\\') => bytes.push(b'\\'),
            Some('x') => {
                let digits = [chars.next(), chars.next()];
                let byte = match digits {
                    [Some(high), Some(low)] => high
                        .to_digit(16)
                        .zip(low.to_digit(16))
                        .map(|(high, low)| (high * 16 + low) as u8),
                    _ => None,
                };
                bytes.push(byte.ok_or(KeybindError::BadHexEscape)?);
            }
            Some(other) => return Err(KeybindError::UnknownEscape(other)),
            None => return Err(KeybindError::TrailingBackslash),
        }
    }
    Ok(bytes)
}

/// Writes the bytes of `send_text` so that [`parse_text`] reads them back, and so that a
/// line of the configuration file keeps them: a space at the end would be trimmed and a
/// `#` after a space would start a comment.
fn write_text(f: &mut fmt::Formatter<'_>, bytes: &[u8]) -> fmt::Result {
    let hex = |f: &mut fmt::Formatter<'_>, ch: char| {
        ch.encode_utf8(&mut [0; 4])
            .bytes()
            .try_for_each(|byte| write!(f, "\\x{byte:02x}"))
    };
    let mut previous: Option<char> = None;
    let mut written = 0;
    for chunk in bytes.utf8_chunks() {
        for ch in chunk.valid().chars() {
            written += ch.len_utf8();
            let last = written == bytes.len();
            match ch {
                '\n' => f.write_str("\\n")?,
                '\r' => f.write_str("\\r")?,
                '\t' => f.write_str("\\t")?,
                '\\' => f.write_str("\\\\")?,
                '#' if previous.is_some_and(char::is_whitespace) => f.write_str("\\x23")?,
                ch if ch.is_control() || (last && ch.is_whitespace()) => hex(f, ch)?,
                ch => write!(f, "{ch}")?,
            }
            previous = Some(ch);
        }
        written += chunk.invalid().len();
        for byte in chunk.invalid() {
            write!(f, "\\x{byte:02x}")?;
            previous = None;
        }
    }
    Ok(())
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
            return write_text(f, bytes);
        }
        if let Self::GotoTab(n) = self {
            return write!(f, "goto_tab:{n}");
        }
        if let Self::GotoWorkspace(n) = self {
            return write!(f, "goto_workspace:{n}");
        }
        if let Self::FocusPane(side) = self {
            let name = PANE_SIDES
                .iter()
                .find(|(_, known)| known == side)
                .map_or("left", |(name, _)| *name);
            return write!(f, "focus_pane:{name}");
        }
        if let Self::JumpToPrompt(n) = self {
            return write!(f, "jump_to_prompt:{n:+}");
        }
        match ACTIONS.iter().find(|(_, action, _)| action == self) {
            Some((name, _, _)) => f.write_str(name),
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
        for text in ["", "cmd+j", "=copy", "cmd+j=", "copy"] {
            assert_eq!(parse_keybind(text), Err(KeybindError::Expected), "{text:?}");
        }
    }

    #[test]
    fn what_comes_with_later_increments_is_accepted_and_ignored() {
        for text in [
            "cmd+shift+l=move_sidebar:toggle",
            "cmd+q=quit",
            "ctrl+a>c=select_all",
            "ctrl+a>b>c=resize_sidebar:+20",
        ] {
            assert_eq!(parse_keybind(text), Ok(None), "{text}");
        }
    }

    #[test]
    fn every_action_and_key_reads_back_from_its_text() {
        for (name, action, _) in ACTIONS {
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
        let text = |bytes: &[u8]| Action::SendText(bytes.into()).to_string();
        assert_eq!(text(b"\x15"), "send_text:\\x15");
        assert_eq!(text(b"\x1bb"), "send_text:\\x1bb");
        assert_eq!(text(b"git status\n"), "send_text:git status\\n");
        assert_eq!(text(b"a\tb\rc\x7f"), "send_text:a\\tb\\rc\\x7f");
        assert_eq!(text("año →".as_bytes()), "send_text:año →");
        assert_eq!(text(b"\xff\xc3"), "send_text:\\xff\\xc3");
        assert_eq!(text(b"ls "), "send_text:ls\\x20");
        assert_eq!(text(b" ls"), "send_text: ls");
        assert_eq!(
            text(b"echo # hi #x a#b"),
            "send_text:echo \\x23 hi \\x23x a#b"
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

    // --- send_text (H7.4: R1 to R4) ---

    fn sent(text: &str) -> Vec<u8> {
        match bind(&format!("cmd+j=send_text:{text}")).1 {
            Action::SendText(bytes) => bytes.into(),
            other => panic!("not send_text: {other:?}"),
        }
    }

    #[test]
    fn send_text_reads_its_escapes() {
        assert_eq!(sent(r"\x1b[A"), b"\x1b[A");
        assert_eq!(sent(r"\x1B\x7F\x0a"), b"\x1b\x7f\n");
        assert_eq!(sent(r"ls\n"), b"ls\n");
        assert_eq!(sent(r"a\tb\rc"), b"a\tb\rc");
        assert_eq!(sent(r"C:\\dir"), br"C:\dir");
        assert_eq!(sent(r"\x00"), b"\0");
    }

    #[test]
    fn send_text_takes_the_rest_of_the_line_as_it_is() {
        assert_eq!(sent("a=b:c>d+e"), b"a=b:c>d+e");
        assert_eq!(sent(" ls -la"), b" ls -la");
        assert_eq!(sent("git commit -m \"x\""), b"git commit -m \"x\"");
        assert_eq!(sent("año → 日本"), "año → 日本".as_bytes());
        assert_eq!(sent("Ls"), b"Ls");
        assert_eq!(
            bind("cmd+j=SEND_TEXT:x").1,
            Action::SendText(b"x".as_slice().into())
        );
        let (steps, action) = bind_steps("ctrl+a>g=send_text:git status\\n");
        assert_eq!(steps.len(), 2);
        assert_eq!(action, Action::SendText(b"git status\n".as_slice().into()));
    }

    #[test]
    fn send_text_mistakes_are_reported() {
        for text in ["cmd+j=send_text", "cmd+j=send_text:", "cmd+j=send_text:   "] {
            assert_eq!(
                parse_keybind(text),
                Err(KeybindError::MissingText),
                "{text}"
            );
        }
        assert_eq!(
            parse_keybind(r"cmd+j=send_text:\e[A"),
            Err(KeybindError::UnknownEscape('e'))
        );
        assert_eq!(
            parse_keybind(r"cmd+j=send_text:\033"),
            Err(KeybindError::UnknownEscape('0'))
        );
        for text in [r"\x1", r"\xg0", r"\x", r"a\x1"] {
            assert_eq!(
                parse_keybind(&format!("cmd+j=send_text:{text}")),
                Err(KeybindError::BadHexEscape),
                "{text}"
            );
        }
        assert_eq!(
            parse_keybind(r"cmd+j=send_text:abc\"),
            Err(KeybindError::TrailingBackslash)
        );
        assert_eq!(
            KeybindError::UnknownEscape('e').to_string(),
            r"unknown escape `\e` in the text; use `\xNN`, `\n`, `\r`, `\t` or `\\`"
        );
        assert_eq!(
            KeybindError::BadHexEscape.to_string(),
            r"`\x` needs two hex digits"
        );
        assert_eq!(
            KeybindError::TrailingBackslash.to_string(),
            r"the text ends in a lone `\`"
        );
        assert_eq!(
            KeybindError::MissingText.to_string(),
            "`send_text` needs some text"
        );
    }

    #[test]
    fn send_text_reads_back_from_its_canonical_form() {
        let mut every_byte: Vec<u8> = (0..=255).collect();
        every_byte.push(b'x');
        let texts: [&[u8]; 9] = [
            b"\x1b[A\\",
            b"git status\n",
            "año → 日本".as_bytes(),
            b"\xff\xfe a",
            b"ls ",
            b"  ",
            b"echo # hi #",
            "x\u{3000}".as_bytes(),
            &every_byte,
        ];
        for bytes in texts {
            let action = Action::SendText(bytes.into());
            let text = format!("cmd+j={action}");
            assert_eq!(bind(&text).1, action, "{text}");
            // As a line of the configuration file: trimmed at the end.
            assert_eq!(bind(text.trim_end()).1, action, "{text}");
        }
    }

    // --- switching tabs (H8.3: R1, R2) ---

    #[test]
    fn goto_tab_reads_a_tab_number_from_one_and_writes_it_back() {
        assert_eq!(bind("cmd+1=goto_tab:1").1, Action::GotoTab(1));
        assert_eq!(bind("cmd+j=goto_tab: 12 ").1, Action::GotoTab(12));
        assert_eq!(bind("cmd+j=GOTO_TAB:007").1, Action::GotoTab(7));
        assert_eq!(Action::GotoTab(7).to_string(), "goto_tab:7");
        assert_eq!(bind("cmd+j=goto_tab:65535").1, Action::GotoTab(u16::MAX));
        for text in [
            "cmd+j=goto_tab",
            "cmd+j=goto_tab:",
            "cmd+j=goto_tab:0",
            "cmd+j=goto_tab:x",
            "cmd+j=goto_tab:-1",
            "cmd+j=goto_tab:+2",
            "cmd+j=goto_tab:65536",
            "cmd+j=goto_tab:1.5",
        ] {
            assert_eq!(parse_keybind(text), Err(KeybindError::TabNumber), "{text}");
        }
        assert_eq!(
            KeybindError::TabNumber.to_string(),
            "`goto_tab` needs a tab number from 1, as in `goto_tab:3`"
        );
    }

    #[test]
    fn jump_to_prompt_reads_a_signed_count_and_writes_it_back() {
        assert_eq!(bind("cmd+k=jump_to_prompt:-1").1, Action::JumpToPrompt(-1));
        assert_eq!(bind("cmd+k=jump_to_prompt:+1").1, Action::JumpToPrompt(1));
        assert_eq!(bind("cmd+k=jump_to_prompt: 3 ").1, Action::JumpToPrompt(3));
        assert_eq!(
            bind("cmd+k=JUMP_TO_PROMPT:-12").1,
            Action::JumpToPrompt(-12)
        );
        assert_eq!(Action::JumpToPrompt(-1).to_string(), "jump_to_prompt:-1");
        assert_eq!(Action::JumpToPrompt(2).to_string(), "jump_to_prompt:+2");
        for wrong in [
            "cmd+k=jump_to_prompt",
            "cmd+k=jump_to_prompt:",
            "cmd+k=jump_to_prompt:0",
            "cmd+k=jump_to_prompt:-0",
            "cmd+k=jump_to_prompt:x",
            "cmd+k=jump_to_prompt:--1",
            "cmd+k=jump_to_prompt:1.5",
            "cmd+k=jump_to_prompt:40000",
        ] {
            assert_eq!(
                parse_keybind(wrong).unwrap_err().to_string(),
                "`jump_to_prompt` needs a number of prompts other than 0, as in `jump_to_prompt:-1`",
                "{wrong}"
            );
        }
        assert_eq!(
            bind("cmd+shift+a=select_command_output").1,
            Action::SelectCommandOutput
        );
        assert!(Action::JumpToPrompt(1).main_screen_only());
        assert!(Action::SelectCommandOutput.main_screen_only());
    }

    #[test]
    fn focus_pane_reads_a_side_and_writes_it_back() {
        for (text, side) in [
            ("left", PaneSide::Left),
            ("right", PaneSide::Right),
            ("up", PaneSide::Up),
            ("down", PaneSide::Down),
        ] {
            let action = bind(&format!("cmd+j=focus_pane:{text}")).1;
            assert_eq!(action, Action::FocusPane(side));
            assert_eq!(action.to_string(), format!("focus_pane:{text}"));
        }
        assert_eq!(
            bind("cmd+j=FOCUS_PANE: Left ").1,
            Action::FocusPane(PaneSide::Left)
        );
        for line in [
            "cmd+j=focus_pane",
            "cmd+j=focus_pane:",
            "cmd+j=focus_pane:north",
            "cmd+j=focus_pane:1",
        ] {
            assert_eq!(parse_keybind(line), Err(KeybindError::PaneSide), "{line}");
        }
    }

    #[test]
    fn focus_pane_is_listed_after_close_pane() {
        let names: Vec<&str> = actions().map(|(name, _)| name).collect();
        let at = |wanted: &str| names.iter().position(|name| *name == wanted).unwrap();
        assert_eq!(at("focus_pane:<side>"), at("close_pane") + 1);
    }

    #[test]
    fn jump_to_prompt_is_listed_after_scroll_to_bottom() {
        let names: Vec<&str> = actions().map(|(name, _)| name).collect();
        let at = |name: &str| names.iter().position(|n| *n == name).unwrap();
        assert_eq!(at("jump_to_prompt:<n>"), at("scroll_to_bottom") + 1);
        assert_eq!(at("select_command_output"), at("jump_to_prompt:<n>") + 1);
    }

    #[test]
    fn goto_tab_is_listed_right_after_previous_tab() {
        let listed: Vec<&str> = actions().map(|(name, _)| name).collect();
        let at = |name: &str| listed.iter().position(|listed| *listed == name).unwrap();
        assert_eq!(at("goto_tab:<n>"), at("previous_tab") + 1);
        assert_eq!(at("next_tab"), at("close_tab") + 1);
        assert_eq!(at("rename_tab"), at("goto_tab:<n>") + 1);
    }

    // --- switching windows (H9.5: R1, R2) ---

    #[test]
    fn goto_workspace_reads_a_window_number_from_one_and_writes_it_back() {
        assert_eq!(
            bind("cmd+ctrl+1=goto_workspace:1").1,
            Action::GotoWorkspace(1)
        );
        assert_eq!(
            bind("cmd+j=goto_workspace: 12 ").1,
            Action::GotoWorkspace(12)
        );
        assert_eq!(bind("cmd+j=GOTO_WORKSPACE:007").1, Action::GotoWorkspace(7));
        assert_eq!(Action::GotoWorkspace(7).to_string(), "goto_workspace:7");
        assert_eq!(
            bind("cmd+j=goto_workspace:65535").1,
            Action::GotoWorkspace(u16::MAX)
        );
        for text in [
            "cmd+j=goto_workspace",
            "cmd+j=goto_workspace:",
            "cmd+j=goto_workspace:0",
            "cmd+j=goto_workspace:x",
            "cmd+j=goto_workspace:-1",
            "cmd+j=goto_workspace:+2",
            "cmd+j=goto_workspace:65536",
            "cmd+j=goto_workspace:1.5",
        ] {
            assert_eq!(
                parse_keybind(text),
                Err(KeybindError::WorkspaceNumber),
                "{text}"
            );
        }
        assert_eq!(
            KeybindError::WorkspaceNumber.to_string(),
            "`goto_workspace` needs a window number from 1, as in `goto_workspace:3`"
        );
        // `goto_tab` keeps its own message.
        assert_eq!(
            parse_keybind("cmd+j=goto_tab:0"),
            Err(KeybindError::TabNumber)
        );
    }

    #[test]
    fn next_and_previous_workspace_are_actions_without_an_argument() {
        assert_eq!(bind("cmd+j=next_workspace").1, Action::NextWorkspace);
        assert_eq!(
            bind("cmd+j=previous_workspace").1,
            Action::PreviousWorkspace
        );
        assert_eq!(Action::NextWorkspace.to_string(), "next_workspace");
        assert_eq!(Action::PreviousWorkspace.to_string(), "previous_workspace");
        assert_eq!(
            parse_keybind("cmd+j=next_workspace:1"),
            Err(KeybindError::UnexpectedArgument("next_workspace"))
        );
    }

    #[test]
    fn switching_windows_is_listed_after_close_workspace() {
        let listed: Vec<&str> = actions().map(|(name, _)| name).collect();
        let at = |name: &str| listed.iter().position(|listed| *listed == name).unwrap();
        assert_eq!(at("next_workspace"), at("close_workspace") + 1);
        assert_eq!(at("previous_workspace"), at("next_workspace") + 1);
        assert_eq!(at("goto_workspace:<n>"), at("previous_workspace") + 1);
        assert_eq!(at("rename_workspace"), at("goto_workspace:<n>") + 1);
    }

    // --- descriptions (H7.5: R1, R2) ---

    #[test]
    fn peek_sidebar_is_an_action_after_toggle_sidebar() {
        assert_eq!(bind("cmd+shift+p=peek_sidebar").1, Action::PeekSidebar);
        assert_eq!(Action::PeekSidebar.to_string(), "peek_sidebar");
        assert_eq!(
            parse_keybind("cmd+j=peek_sidebar:1"),
            Err(KeybindError::UnexpectedArgument("peek_sidebar"))
        );
        let listed: Vec<&str> = actions().map(|(name, _)| name).collect();
        let at = |name: &str| listed.iter().position(|listed| *listed == name).unwrap();
        assert_eq!(at("peek_sidebar"), at("toggle_sidebar") + 1);
    }

    #[test]
    fn every_action_has_a_description_and_reads_back_from_its_name() {
        let listed: Vec<(&str, &str)> = actions().collect();
        assert_eq!(listed.len(), ACTIONS.len() + 6);
        for (name, description) in &listed {
            assert!(!description.is_empty(), "{name}");
            assert!(!description.ends_with('.'), "{name}");
        }
        for (name, action, _) in ACTIONS {
            assert_eq!(bind(&format!("cmd+j={name}")).1, *action);
        }
        assert_eq!(listed[0].0, "new_tab");
        assert_eq!(listed[listed.len() - 2].0, "send_text:<text>");
        assert_eq!(listed[listed.len() - 1].0, "unbind");
    }

    #[test]
    fn the_descriptions_say_what_does_not_work_yet_and_where() {
        for (name, action, description) in ACTIONS {
            let later = matches!(action, Action::Search | Action::OpenConfig);
            assert_eq!(
                description.ends_with("(not available yet)"),
                later,
                "{name}"
            );
            assert_eq!(
                description.ends_with("(main screen only)"),
                action.main_screen_only(),
                "{name}"
            );
        }
    }
}
