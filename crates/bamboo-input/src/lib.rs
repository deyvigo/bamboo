//! Keys to bytes, keybindings and actions.

use std::borrow::Cow;

mod keybinds;
mod mouse;
mod sequencer;
mod syntax;

pub use keybinds::{Action, BindKey, BindMods, Keybinds, Lookup, PaneSide, Platform, Trigger};
pub use sequencer::{Outcome, Sequencer};
pub use syntax::{
    Directive, KeybindEntry, KeybindError, Steps, actions, parse_keybind, parse_sequence,
    parse_trigger,
};

pub use mouse::{MouseAction, MouseButton, MouseEvent, MouseFormat, MouseLevel, encode_mouse};

/// A key press, independent of the windowing library.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key<'a> {
    /// Text produced by the key, already affected by layout, shift and dead keys. With
    /// [`KeyModes::disambiguate`] and `ctrl` or Meta held, it is instead the key without
    /// `shift` or `option`, whose code is what the kitty protocol sends.
    Text(&'a str),
    Enter,
    Backspace,
    Tab,
    Escape,
    ArrowUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    Home,
    End,
    Insert,
    Delete,
    PageUp,
    PageDown,
    /// `F1` to `F12`. Other numbers produce nothing.
    Function(u8),
    /// A key of the numeric keypad.
    Keypad(KeypadKey),
}

/// A key of the numeric keypad, which a program can ask to receive as application keys
/// (DECKPAM).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeypadKey {
    /// A digit, `0` to `9`.
    Digit(u8),
    Enter,
    Multiply,
    Add,
    Comma,
    Subtract,
    Decimal,
    Divide,
}

impl KeypadKey {
    /// The byte after `ESC O` in application mode, as in xterm.
    fn application_byte(self) -> Option<u8> {
        Some(match self {
            Self::Digit(digit @ 0..=9) => b'p' + digit,
            Self::Digit(_) => return None,
            Self::Enter => b'M',
            Self::Multiply => b'j',
            Self::Add => b'k',
            Self::Comma => b'l',
            Self::Subtract => b'm',
            Self::Decimal => b'n',
            Self::Divide => b'o',
        })
    }

    /// What the key types in normal mode.
    fn text(self) -> Option<&'static str> {
        Some(match self {
            Self::Digit(digit) => ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"]
                .get(usize::from(digit))
                .copied()?,
            Self::Enter => return None,
            Self::Multiply => "*",
            Self::Add => "+",
            Self::Comma => ",",
            Self::Subtract => "-",
            Self::Decimal => ".",
            Self::Divide => "/",
        })
    }
}

/// The modes a program sets that change which bytes the keys send.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeyModes {
    /// DECCKM: the arrows, `Home` and `End` send `ESC O` sequences.
    pub cursor_keys: bool,
    /// DECKPAM: the numeric keypad sends `ESC O` sequences.
    pub keypad: bool,
    /// LNM: Enter sends `CR LF` instead of `CR`.
    pub newline: bool,
    /// The kitty keyboard protocol with "disambiguate escape codes" (`CSI > 1 u`): the
    /// keys that are ambiguous in the classic encoding are sent as `CSI … u`.
    pub disambiguate: bool,
}

/// Modifier keys held during a key press.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub shift: bool,
    pub alt: bool,
    pub ctrl: bool,
    /// The platform key (`cmd` on macOS). Combinations with it are reserved for shortcuts.
    pub logo: bool,
    /// An `option` key that acts as Meta is held: text is sent with `ESC` in front. See
    /// [`OptionAsMeta`]. It is separate from `alt`, which only says that `option` is held.
    pub meta: bool,
}

/// Which `option` keys act as Meta (`macos-option-as-alt`) instead of composing the
/// special characters of the keyboard.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OptionAsMeta {
    /// Neither: `option` composes characters (`option+1` types `|` on a Spanish keyboard).
    #[default]
    None,
    /// Only the left `option`.
    Left,
    /// Only the right `option`.
    Right,
    /// Both.
    Both,
}

impl OptionAsMeta {
    /// Whether the held `option` keys make the key press a Meta one.
    pub fn acts_as_meta(self, left_held: bool, right_held: bool) -> bool {
        match self {
            Self::None => false,
            Self::Left => left_held,
            Self::Right => right_held,
            Self::Both => left_held || right_held,
        }
    }
}

impl Modifiers {
    /// The xterm modifier parameter: `1 + shift(1) + alt(2) + ctrl(4)`.
    fn xterm_param(self) -> u8 {
        1 + u8::from(self.shift) + 2 * u8::from(self.alt) + 4 * u8::from(self.ctrl)
    }

    fn any_xterm(self) -> bool {
        self.shift || self.alt || self.ctrl
    }
}

/// How the view moves through the history. The keybindings ask for it with the actions
/// `scroll_up`, `scroll_down`, `scroll_to_top` and `scroll_to_bottom`; the wheel asks for
/// a few rows at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollAction {
    /// Towards older output, by this many rows.
    Up(usize),
    /// Towards the live screen, by this many rows.
    Down(usize),
    /// To the oldest row.
    Top,
    /// To the live screen.
    Bottom,
}

/// How a key moves the free end of the selection: one cell sideways or one row up or
/// down. The terminal has its own type for the move; this one has no dependency on it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExtendAction {
    Left,
    Right,
    Up,
    Down,
}

/// The way an arrow key with `shift` alone grows the selection. The caller uses it only
/// when there is one: without it the key goes on to [`encode`].
pub fn extend_key(key: Key<'_>, mods: Modifiers) -> Option<ExtendAction> {
    if !mods.shift || mods.alt || mods.ctrl || mods.logo || mods.meta {
        return None;
    }
    match key {
        Key::ArrowLeft => Some(ExtendAction::Left),
        Key::ArrowRight => Some(ExtendAction::Right),
        Key::ArrowUp => Some(ExtendAction::Up),
        Key::ArrowDown => Some(ExtendAction::Down),
        _ => None,
    }
}

const PASTE_START: &[u8] = b"\x1b[200~";
const PASTE_END: &str = "\x1b[201~";

/// The bytes that paste `text`. Controls are dropped, except tab, line feed and carriage
/// return, and so is `ESC [ 201 ~`: a paste cannot close itself. With bracketed paste
/// the text goes between `ESC [ 200 ~` and `ESC [ 201 ~` as it is; without it, a line
/// break becomes `\r`, which is what `Enter` sends.
pub fn paste_bytes(text: &str, bracketed: bool) -> Vec<u8> {
    let text = text.replace(PASTE_END, "");
    let mut out = Vec::with_capacity(text.len() + 12);
    if bracketed {
        out.extend_from_slice(PASTE_START);
    }
    let mut chars = text.chars().peekable();
    let mut buffer = [0u8; 4];
    while let Some(ch) = chars.next() {
        let ch = match ch {
            '\r' | '\n' if bracketed => ch,
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                '\r'
            }
            '\n' => '\r',
            '\t' => ch,
            ch if ch.is_control() && (ch as u32) < 0x20 || ch == '\x7f' => continue,
            ch => ch,
        };
        out.extend_from_slice(ch.encode_utf8(&mut buffer).as_bytes());
    }
    if bracketed {
        out.extend_from_slice(PASTE_END.as_bytes());
    }
    out
}

/// Translates a key press into the bytes a terminal application expects.
///
/// Returns `None` when the key produces no input, for example any combination
/// with the platform key, which is reserved for shortcuts. The macOS editing
/// conventions (`cmd+backspace`, `alt+left`…) are not here: they are default keybindings
/// (see [`Keybinds`]), so a user can remove them.
pub fn encode<'a>(key: Key<'a>, mods: Modifiers, modes: KeyModes) -> Option<Cow<'a, [u8]>> {
    if mods.logo {
        return None;
    }
    if modes.disambiguate
        && let Some(bytes) = encode_disambiguated(key, mods)
    {
        return Some(bytes);
    }
    match key {
        Key::Text(text) => encode_text(text, mods),
        Key::Enter => Some(Cow::Borrowed(enter(modes))),
        Key::Backspace => Some(Cow::Borrowed(backspace(mods))),
        Key::Tab if mods.shift => Some(Cow::Borrowed(b"\x1b[Z")),
        Key::Tab => Some(Cow::Borrowed(b"\t")),
        Key::Escape => Some(Cow::Borrowed(b"\x1b")),
        Key::ArrowUp => Some(arrow(b'A', mods, modes)),
        Key::ArrowDown => Some(arrow(b'B', mods, modes)),
        Key::ArrowRight => Some(arrow(b'C', mods, modes)),
        Key::ArrowLeft => Some(arrow(b'D', mods, modes)),
        Key::Home => Some(cursor_key(b'H', mods, modes)),
        Key::End => Some(cursor_key(b'F', mods, modes)),
        Key::Insert => Some(tilde_key(2, mods)),
        Key::Delete => Some(tilde_key(3, mods)),
        Key::PageUp => Some(tilde_key(5, mods)),
        Key::PageDown => Some(tilde_key(6, mods)),
        Key::Function(number) => function_key(number, mods),
        Key::Keypad(keypad) => encode_keypad(keypad, mods, modes),
    }
}

/// The kitty code of the keypad Enter, which produces no text.
const KITTY_KEYPAD_ENTER: u32 = 57414;

/// The keys that the kitty protocol, with "disambiguate escape codes", sends differently
/// from the classic encoding. `None` means the classic bytes are already unambiguous.
///
/// With `ctrl` or Meta, a text key is sent by its code: the application passes the key
/// without `shift` or `option` (see `Key::Text`), and here it is made lowercase.
fn encode_disambiguated<'a>(key: Key<'a>, mods: Modifiers) -> Option<Cow<'a, [u8]>> {
    match key {
        Key::Escape => Some(kitty_key(27, mods.xterm_param())),
        Key::Enter | Key::Tab | Key::Backspace if mods.any_xterm() => {
            let code = match key {
                Key::Enter => 13,
                Key::Tab => 9,
                _ => 127,
            };
            Some(kitty_key(code, mods.xterm_param()))
        }
        Key::Text(text) => disambiguated_text(text, mods),
        Key::Keypad(KeypadKey::Enter) => Some(kitty_key(KITTY_KEYPAD_ENTER, mods.xterm_param())),
        // The keypad keys with text type that text, as any text key; the application
        // keypad (DECKPAM) does not apply.
        Key::Keypad(keypad) => {
            let text = keypad.text()?;
            Some(disambiguated_text(text, mods).unwrap_or(Cow::Borrowed(text.as_bytes())))
        }
        _ => None,
    }
}

/// A text key with `ctrl` or Meta as `CSI code ; m u`. Without them, or when the text is
/// not one character, `None`: the text is sent as it is.
fn disambiguated_text(text: &str, mods: Modifiers) -> Option<Cow<'static, [u8]>> {
    if !(mods.ctrl || mods.meta) {
        return None;
    }
    let mut chars = text.chars();
    let (Some(ch), None) = (chars.next(), chars.next()) else {
        return None;
    };
    let mut lower = ch.to_lowercase();
    let code = match (lower.next(), lower.next()) {
        (Some(lower), None) => lower,
        _ => ch,
    };
    // `alt` counts only as Meta: an `option` that composes already gave the text.
    let param = 1 + u8::from(mods.shift) + 2 * u8::from(mods.meta) + 4 * u8::from(mods.ctrl);
    Some(kitty_key(u32::from(code), param))
}

/// `CSI code u`, or `CSI code ; param u` when there are modifiers.
fn kitty_key(code: u32, param: u8) -> Cow<'static, [u8]> {
    Cow::Owned(if param > 1 {
        format!("\x1b[{code};{param}u").into_bytes()
    } else {
        format!("\x1b[{code}u").into_bytes()
    })
}

/// What Enter sends: `CR`, or `CR LF` when the program asked for LNM.
fn enter(modes: KeyModes) -> &'static [u8] {
    if modes.newline { b"\r\n" } else { b"\r" }
}

/// A keypad key: an application sequence when the program asked for it, and the same
/// bytes as the key it stands for otherwise.
fn encode_keypad(key: KeypadKey, mods: Modifiers, modes: KeyModes) -> Option<Cow<'static, [u8]>> {
    if modes.keypad {
        if mods.logo {
            return None;
        }
        return Some(Cow::Owned(vec![0x1b, b'O', key.application_byte()?]));
    }
    match key.text() {
        Some(text) => encode_text(text, mods).map(|bytes| Cow::Owned(bytes.into_owned())),
        None if mods.logo => None,
        None => Some(Cow::Borrowed(enter(modes))),
    }
}

/// `Home` and `End`: `ESC [ H`, or `ESC O H` with DECCKM, and the xterm modifier form.
fn cursor_key(letter: u8, mods: Modifiers, modes: KeyModes) -> Cow<'static, [u8]> {
    if mods.any_xterm() {
        modified(1, letter, mods)
    } else if modes.cursor_keys {
        Cow::Owned(vec![0x1b, b'O', letter])
    } else {
        Cow::Owned(vec![0x1b, b'[', letter])
    }
}

/// `ESC [ n ~`, with the modifier parameter when there is one.
fn tilde_key(number: u8, mods: Modifiers) -> Cow<'static, [u8]> {
    let mut bytes = format!("\x1b[{number}").into_bytes();
    if mods.any_xterm() {
        bytes.extend_from_slice(format!(";{}", mods.xterm_param()).as_bytes());
    }
    bytes.push(b'~');
    Cow::Owned(bytes)
}

fn function_key(number: u8, mods: Modifiers) -> Option<Cow<'static, [u8]>> {
    match number {
        1..=4 => {
            let letter = b'P' + (number - 1);
            Some(if mods.any_xterm() {
                modified(1, letter, mods)
            } else {
                Cow::Owned(vec![0x1b, b'O', letter])
            })
        }
        5..=12 => {
            let code = [15, 17, 18, 19, 20, 21, 23, 24][usize::from(number - 5)];
            Some(tilde_key(code, mods))
        }
        _ => None,
    }
}

/// `ESC [ n ; m letter`.
fn modified(number: u8, letter: u8, mods: Modifiers) -> Cow<'static, [u8]> {
    Cow::Owned(format!("\x1b[{number};{}{}", mods.xterm_param(), letter as char).into_bytes())
}

/// The bytes for `Backspace`: `DEL`, and `ESC DEL` with `alt`, as xterm does.
fn backspace(mods: Modifiers) -> &'static [u8] {
    if mods.alt { b"\x1b\x7f" } else { b"\x7f" }
}

/// The bytes for an arrow key: the xterm sequence with the modifier parameter, and with
/// DECCKM an arrow with no modifiers is `ESC O` and the letter.
fn arrow(letter: u8, mods: Modifiers, modes: KeyModes) -> Cow<'static, [u8]> {
    if mods.any_xterm() {
        Cow::Owned(vec![
            0x1b,
            b'[',
            b'1',
            b';',
            b'0' + mods.xterm_param(),
            letter,
        ])
    } else if modes.cursor_keys {
        Cow::Owned(vec![0x1b, b'O', letter])
    } else {
        Cow::Owned(vec![0x1b, b'[', letter])
    }
}

fn encode_text<'a>(text: &'a str, mods: Modifiers) -> Option<Cow<'a, [u8]>> {
    if text.is_empty() {
        return None;
    }
    let mut bytes = Cow::Borrowed(text.as_bytes());
    if mods.ctrl {
        let mut chars = text.chars();
        if let (Some(ch), None) = (chars.next(), chars.next())
            && let Some(code) = control_code(ch)
        {
            bytes = Cow::Owned(vec![code]);
        }
    }
    if mods.meta {
        // Meta is sent as an `ESC` prefix.
        let mut prefixed = Vec::with_capacity(bytes.len() + 1);
        prefixed.push(0x1b);
        prefixed.extend_from_slice(&bytes);
        bytes = Cow::Owned(prefixed);
    }
    Some(bytes)
}

/// The control byte for `Ctrl` + `ch`, if there is one.
fn control_code(ch: char) -> Option<u8> {
    match ch {
        'a'..='z' => Some(ch as u8 - b'a' + 1),
        'A'..='Z' => Some(ch as u8 - b'A' + 1),
        ' ' | '@' => Some(0x00),
        '[' => Some(0x1b),
        '\\' => Some(0x1c),
        ']' => Some(0x1d),
        '^' => Some(0x1e),
        '_' => Some(0x1f),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shift_with_an_arrow_grows_the_selection() {
        let shift = Modifiers {
            shift: true,
            ..Modifiers::default()
        };
        for (key, action) in [
            (Key::ArrowLeft, ExtendAction::Left),
            (Key::ArrowRight, ExtendAction::Right),
            (Key::ArrowUp, ExtendAction::Up),
            (Key::ArrowDown, ExtendAction::Down),
        ] {
            assert_eq!(extend_key(key, shift), Some(action), "{key:?}");
            assert_eq!(extend_key(key, Modifiers::default()), None, "{key:?}");
            for extra in [
                Modifiers { alt: true, ..shift },
                Modifiers {
                    ctrl: true,
                    ..shift
                },
                Modifiers {
                    logo: true,
                    ..shift
                },
                Modifiers {
                    meta: true,
                    ..shift
                },
            ] {
                assert_eq!(extend_key(key, extra), None, "{key:?} {extra:?}");
            }
        }
        assert_eq!(extend_key(Key::Home, shift), None);
        assert_eq!(extend_key(Key::Text("a"), shift), None);
    }

    #[test]
    fn a_bracketed_paste_is_wrapped_and_keeps_its_line_breaks() {
        assert_eq!(
            paste_bytes("ls\nrm x\r\n", true),
            b"\x1b[200~ls\nrm x\r\n\x1b[201~"
        );
        assert_eq!(paste_bytes("", true), b"\x1b[200~\x1b[201~");
    }

    #[test]
    fn a_plain_paste_turns_line_breaks_into_returns() {
        assert_eq!(paste_bytes("a\nb\r\nc\rd", false), b"a\rb\rc\rd");
        assert_eq!(paste_bytes("tab\there", false), b"tab\there");
        assert_eq!(
            paste_bytes("\u{e1}\u{4e2d}", false),
            "\u{e1}\u{4e2d}".as_bytes()
        );
    }

    #[test]
    fn a_paste_loses_its_controls_in_both_modes() {
        assert_eq!(paste_bytes("a\x1bb\x07c\x00d\x7fe", false), b"abcde");
        assert_eq!(
            paste_bytes("a\x1bb\x07c\x00d\x7fe", true),
            b"\x1b[200~abcde\x1b[201~"
        );
    }

    #[test]
    fn a_paste_cannot_close_its_own_brackets() {
        let out = paste_bytes("a\x1b[201~b\x1b[201\x1b[201~~c", true);
        // The closing sequence is dropped, and what is left of a second one has no ESC.
        assert_eq!(out, b"\x1b[200~ab[201~c\x1b[201~");
        assert_eq!(out.iter().filter(|b| **b == 0x1b).count(), 2);
    }

    const NONE: Modifiers = Modifiers {
        shift: false,
        alt: false,
        ctrl: false,
        logo: false,
        meta: false,
    };
    const CTRL: Modifiers = Modifiers { ctrl: true, ..NONE };

    fn bytes(key: Key<'_>, mods: Modifiers) -> Option<Vec<u8>> {
        encode(key, mods, KeyModes::default()).map(Cow::into_owned)
    }

    fn bytes_in(key: Key<'_>, mods: Modifiers, modes: KeyModes) -> Option<Vec<u8>> {
        encode(key, mods, modes).map(Cow::into_owned)
    }

    const APP_CURSOR: KeyModes = KeyModes {
        cursor_keys: true,
        keypad: false,
        newline: false,
        disambiguate: false,
    };
    const APP_KEYPAD: KeyModes = KeyModes {
        cursor_keys: false,
        keypad: true,
        newline: false,
        disambiguate: false,
    };
    const NEWLINE: KeyModes = KeyModes {
        cursor_keys: false,
        keypad: false,
        newline: true,
        disambiguate: false,
    };

    #[test]
    fn printable_text_is_utf8() {
        assert_eq!(bytes(Key::Text("a"), NONE), Some(b"a".to_vec()));
        assert_eq!(
            bytes(Key::Text("áéñ€日本"), NONE),
            Some("áéñ€日本".as_bytes().to_vec())
        );
    }

    #[test]
    fn empty_text_produces_nothing() {
        assert_eq!(bytes(Key::Text(""), NONE), None);
    }

    #[test]
    fn named_keys() {
        assert_eq!(bytes(Key::Enter, NONE), Some(b"\r".to_vec()));
        assert_eq!(bytes(Key::Backspace, NONE), Some(vec![0x7f]));
        assert_eq!(bytes(Key::Tab, NONE), Some(b"\t".to_vec()));
        assert_eq!(bytes(Key::Escape, NONE), Some(vec![0x1b]));
    }

    #[test]
    fn shift_tab_is_backtab() {
        let shift = Modifiers {
            shift: true,
            ..NONE
        };
        assert_eq!(bytes(Key::Tab, shift), Some(b"\x1b[Z".to_vec()));
    }

    #[test]
    fn arrows_without_modifiers() {
        assert_eq!(bytes(Key::ArrowUp, NONE), Some(b"\x1b[A".to_vec()));
        assert_eq!(bytes(Key::ArrowDown, NONE), Some(b"\x1b[B".to_vec()));
        assert_eq!(bytes(Key::ArrowRight, NONE), Some(b"\x1b[C".to_vec()));
        assert_eq!(bytes(Key::ArrowLeft, NONE), Some(b"\x1b[D".to_vec()));
    }

    #[test]
    fn arrows_with_modifiers_use_xterm_parameter() {
        let shift = Modifiers {
            shift: true,
            ..NONE
        };
        let alt = Modifiers { alt: true, ..NONE };
        let all = Modifiers {
            shift: true,
            alt: true,
            ctrl: true,
            logo: false,
            meta: false,
        };
        assert_eq!(bytes(Key::ArrowUp, shift), Some(b"\x1b[1;2A".to_vec()));
        assert_eq!(bytes(Key::ArrowUp, alt), Some(b"\x1b[1;3A".to_vec()));
        assert_eq!(bytes(Key::ArrowRight, CTRL), Some(b"\x1b[1;5C".to_vec()));
        assert_eq!(bytes(Key::ArrowLeft, CTRL), Some(b"\x1b[1;5D".to_vec()));
        assert_eq!(bytes(Key::ArrowDown, all), Some(b"\x1b[1;8B".to_vec()));
        let shift_alt = Modifiers {
            shift: true,
            alt: true,
            ..NONE
        };
        assert_eq!(
            bytes(Key::ArrowLeft, shift_alt),
            Some(b"\x1b[1;4D".to_vec())
        );
    }

    #[test]
    fn cmd_with_an_arrow_is_reserved() {
        let logo = Modifiers { logo: true, ..NONE };
        for key in [
            Key::ArrowLeft,
            Key::ArrowRight,
            Key::ArrowUp,
            Key::ArrowDown,
        ] {
            assert_eq!(bytes(key, logo), None, "{key:?}");
        }
    }

    #[test]
    fn alt_with_an_arrow_is_the_xterm_sequence() {
        let alt = Modifiers { alt: true, ..NONE };
        assert_eq!(bytes(Key::ArrowLeft, alt), Some(b"\x1b[1;3D".to_vec()));
        assert_eq!(bytes(Key::ArrowRight, alt), Some(b"\x1b[1;3C".to_vec()));
    }

    #[test]
    fn ctrl_letters_are_control_codes() {
        assert_eq!(bytes(Key::Text("c"), CTRL), Some(vec![0x03]));
        assert_eq!(bytes(Key::Text("C"), CTRL), Some(vec![0x03]));
        assert_eq!(bytes(Key::Text("a"), CTRL), Some(vec![0x01]));
        assert_eq!(bytes(Key::Text("z"), CTRL), Some(vec![0x1a]));
        assert_eq!(bytes(Key::Text("d"), CTRL), Some(vec![0x04]));
    }

    #[test]
    fn ctrl_punctuation() {
        assert_eq!(bytes(Key::Text(" "), CTRL), Some(vec![0x00]));
        assert_eq!(bytes(Key::Text("["), CTRL), Some(vec![0x1b]));
        assert_eq!(bytes(Key::Text("\\"), CTRL), Some(vec![0x1c]));
    }

    #[test]
    fn ctrl_with_other_text_falls_back_to_text() {
        assert_eq!(bytes(Key::Text("1"), CTRL), Some(b"1".to_vec()));
        assert_eq!(bytes(Key::Text("é"), CTRL), Some("é".as_bytes().to_vec()));
    }

    #[test]
    fn logo_combinations_are_reserved() {
        let logo = Modifiers { logo: true, ..NONE };
        assert_eq!(bytes(Key::Text("c"), logo), None);
        assert_eq!(bytes(Key::Enter, logo), None);
        assert_eq!(bytes(Key::ArrowUp, logo), None);
    }

    #[test]
    fn backspace_is_del_and_with_alt_escape_del() {
        assert_eq!(bytes(Key::Backspace, NONE), Some(vec![0x7f]));
        assert_eq!(bytes(Key::Backspace, CTRL), Some(vec![0x7f]));
        let alt = Modifiers { alt: true, ..NONE };
        assert_eq!(bytes(Key::Backspace, alt), Some(vec![0x1b, 0x7f]));
        let shift = Modifiers {
            shift: true,
            ..NONE
        };
        assert_eq!(bytes(Key::Backspace, shift), Some(vec![0x7f]));
        let logo = Modifiers { logo: true, ..NONE };
        assert_eq!(bytes(Key::Backspace, logo), None);
    }

    const META: Modifiers = Modifiers {
        alt: true,
        meta: true,
        ..NONE
    };

    #[test]
    fn nothing_is_meta_by_default() {
        assert_eq!(OptionAsMeta::default(), OptionAsMeta::None);
        for (left, right) in [(false, false), (true, false), (false, true), (true, true)] {
            assert!(!OptionAsMeta::None.acts_as_meta(left, right));
        }
    }

    #[test]
    fn the_setting_chooses_which_option_is_meta() {
        let table = [
            // (setting, left held, right held, is meta)
            (OptionAsMeta::Left, true, false, true),
            (OptionAsMeta::Left, false, true, false),
            (OptionAsMeta::Left, true, true, true),
            (OptionAsMeta::Right, true, false, false),
            (OptionAsMeta::Right, false, true, true),
            (OptionAsMeta::Right, true, true, true),
            (OptionAsMeta::Both, true, false, true),
            (OptionAsMeta::Both, false, true, true),
            (OptionAsMeta::Both, true, true, true),
        ];
        for (setting, left, right, expected) in table {
            assert_eq!(
                setting.acts_as_meta(left, right),
                expected,
                "{setting:?} left={left} right={right}"
            );
        }
        for setting in [OptionAsMeta::Left, OptionAsMeta::Right, OptionAsMeta::Both] {
            assert!(!setting.acts_as_meta(false, false), "{setting:?}");
        }
    }

    #[test]
    fn meta_prefixes_text_with_escape() {
        assert_eq!(bytes(Key::Text("b"), META), Some(b"\x1bb".to_vec()));
        assert_eq!(bytes(Key::Text("f"), META), Some(b"\x1bf".to_vec()));
        assert_eq!(bytes(Key::Text("."), META), Some(b"\x1b.".to_vec()));
    }

    #[test]
    fn meta_keeps_shift_and_ctrl() {
        let shift = Modifiers {
            shift: true,
            ..META
        };
        assert_eq!(bytes(Key::Text("B"), shift), Some(b"\x1bB".to_vec()));
        let ctrl = Modifiers { ctrl: true, ..META };
        assert_eq!(bytes(Key::Text("b"), ctrl), Some(vec![0x1b, 0x02]));
    }

    #[test]
    fn meta_prefixes_multibyte_text() {
        assert_eq!(
            bytes(Key::Text("ñ"), META),
            Some([&[0x1b][..], "ñ".as_bytes()].concat())
        );
    }

    #[test]
    fn without_meta_the_composed_text_goes_through_even_with_option_held() {
        let option = Modifiers { alt: true, ..NONE };
        assert_eq!(bytes(Key::Text("|"), option), Some(b"|".to_vec()));
        assert_eq!(bytes(Key::Text("∫"), option), Some("∫".as_bytes().to_vec()));
    }

    #[test]
    fn meta_with_cmd_sends_nothing() {
        let cmd = Modifiers { logo: true, ..META };
        assert_eq!(bytes(Key::Text("b"), cmd), None);
    }

    #[test]
    fn meta_does_not_change_named_keys() {
        assert_eq!(bytes(Key::Enter, META), Some(b"\r".to_vec()));
        assert_eq!(bytes(Key::Tab, META), Some(b"\t".to_vec()));
        assert_eq!(bytes(Key::Escape, META), Some(vec![0x1b]));
        assert_eq!(bytes(Key::ArrowLeft, META), Some(b"\x1b[1;3D".to_vec()));
        assert_eq!(bytes(Key::Backspace, META), Some(vec![0x1b, 0x7f]));
    }

    #[test]
    fn application_cursor_keys_use_ss3() {
        for (key, letter) in [
            (Key::ArrowUp, b'A'),
            (Key::ArrowDown, b'B'),
            (Key::ArrowRight, b'C'),
            (Key::ArrowLeft, b'D'),
        ] {
            assert_eq!(
                bytes_in(key, NONE, APP_CURSOR),
                Some(vec![0x1b, b'O', letter])
            );
            assert_eq!(bytes(key, NONE), Some(vec![0x1b, b'[', letter]));
        }
    }

    #[test]
    fn modifiers_override_application_cursor_keys() {
        assert_eq!(
            bytes_in(Key::ArrowUp, CTRL, APP_CURSOR),
            Some(b"\x1b[1;5A".to_vec())
        );
        let alt = Modifiers { alt: true, ..NONE };
        assert_eq!(
            bytes_in(Key::ArrowLeft, alt, APP_CURSOR),
            Some(b"\x1b[1;3D".to_vec())
        );
        let logo = Modifiers { logo: true, ..NONE };
        assert_eq!(bytes_in(Key::ArrowLeft, logo, APP_CURSOR), None);
        assert_eq!(bytes_in(Key::ArrowUp, logo, APP_CURSOR), None);
    }

    #[test]
    fn the_keypad_sends_application_keys_with_deckpam() {
        let expected = [
            (KeypadKey::Digit(0), b'p'),
            (KeypadKey::Digit(1), b'q'),
            (KeypadKey::Digit(9), b'y'),
            (KeypadKey::Enter, b'M'),
            (KeypadKey::Multiply, b'j'),
            (KeypadKey::Add, b'k'),
            (KeypadKey::Comma, b'l'),
            (KeypadKey::Subtract, b'm'),
            (KeypadKey::Decimal, b'n'),
            (KeypadKey::Divide, b'o'),
        ];
        for (key, byte) in expected {
            assert_eq!(
                bytes_in(Key::Keypad(key), NONE, APP_KEYPAD),
                Some(vec![0x1b, b'O', byte]),
                "{key:?}"
            );
        }
        assert_eq!(
            bytes_in(Key::Keypad(KeypadKey::Digit(10)), NONE, APP_KEYPAD),
            None
        );
    }

    #[test]
    fn the_keypad_types_its_text_without_deckpam() {
        assert_eq!(
            bytes(Key::Keypad(KeypadKey::Digit(7)), NONE),
            Some(b"7".to_vec())
        );
        assert_eq!(
            bytes(Key::Keypad(KeypadKey::Add), NONE),
            Some(b"+".to_vec())
        );
        assert_eq!(
            bytes(Key::Keypad(KeypadKey::Decimal), NONE),
            Some(b".".to_vec())
        );
        assert_eq!(
            bytes(Key::Keypad(KeypadKey::Enter), NONE),
            Some(b"\r".to_vec())
        );
        let logo = Modifiers { logo: true, ..NONE };
        assert_eq!(bytes(Key::Keypad(KeypadKey::Enter), logo), None);
        assert_eq!(bytes(Key::Keypad(KeypadKey::Digit(1)), logo), None);
    }

    #[test]
    fn editing_keys() {
        assert_eq!(bytes(Key::Home, NONE), Some(b"\x1b[H".to_vec()));
        assert_eq!(bytes(Key::End, NONE), Some(b"\x1b[F".to_vec()));
        assert_eq!(bytes(Key::Insert, NONE), Some(b"\x1b[2~".to_vec()));
        assert_eq!(bytes(Key::Delete, NONE), Some(b"\x1b[3~".to_vec()));
        assert_eq!(bytes(Key::PageUp, NONE), Some(b"\x1b[5~".to_vec()));
        assert_eq!(bytes(Key::PageDown, NONE), Some(b"\x1b[6~".to_vec()));
    }

    #[test]
    fn home_and_end_follow_decckm() {
        assert_eq!(
            bytes_in(Key::Home, NONE, APP_CURSOR),
            Some(b"\x1bOH".to_vec())
        );
        assert_eq!(
            bytes_in(Key::End, NONE, APP_CURSOR),
            Some(b"\x1bOF".to_vec())
        );
        assert_eq!(
            bytes_in(Key::Delete, NONE, APP_CURSOR),
            Some(b"\x1b[3~".to_vec())
        );
    }

    #[test]
    fn editing_keys_carry_the_modifier_parameter() {
        let shift = Modifiers {
            shift: true,
            ..NONE
        };
        let alt = Modifiers { alt: true, ..NONE };
        assert_eq!(bytes(Key::Home, shift), Some(b"\x1b[1;2H".to_vec()));
        assert_eq!(
            bytes_in(Key::End, CTRL, APP_CURSOR),
            Some(b"\x1b[1;5F".to_vec())
        );
        assert_eq!(bytes(Key::Delete, alt), Some(b"\x1b[3;3~".to_vec()));
        assert_eq!(bytes(Key::PageUp, CTRL), Some(b"\x1b[5;5~".to_vec()));
    }

    #[test]
    fn function_keys() {
        let expected: [&[u8]; 12] = [
            b"\x1bOP",
            b"\x1bOQ",
            b"\x1bOR",
            b"\x1bOS",
            b"\x1b[15~",
            b"\x1b[17~",
            b"\x1b[18~",
            b"\x1b[19~",
            b"\x1b[20~",
            b"\x1b[21~",
            b"\x1b[23~",
            b"\x1b[24~",
        ];
        for (index, bytes_expected) in expected.iter().enumerate() {
            let number = index as u8 + 1;
            assert_eq!(
                bytes(Key::Function(number), NONE),
                Some(bytes_expected.to_vec()),
                "F{number}"
            );
        }
        assert_eq!(bytes(Key::Function(0), NONE), None);
        assert_eq!(bytes(Key::Function(13), NONE), None);
    }

    #[test]
    fn function_keys_carry_the_modifier_parameter() {
        let shift = Modifiers {
            shift: true,
            ..NONE
        };
        assert_eq!(bytes(Key::Function(1), shift), Some(b"\x1b[1;2P".to_vec()));
        assert_eq!(bytes(Key::Function(10), CTRL), Some(b"\x1b[21;5~".to_vec()));
    }

    #[test]
    fn the_new_keys_are_reserved_with_the_platform_key() {
        let logo = Modifiers { logo: true, ..NONE };
        for key in [
            Key::Home,
            Key::End,
            Key::Delete,
            Key::PageUp,
            Key::Function(5),
        ] {
            assert_eq!(bytes(key, logo), None, "{key:?}");
        }
    }

    #[test]
    fn enter_sends_cr_and_with_lnm_cr_lf() {
        assert_eq!(bytes(Key::Enter, NONE), Some(b"\r".to_vec()));
        assert_eq!(bytes_in(Key::Enter, NONE, NEWLINE), Some(b"\r\n".to_vec()));
    }

    #[test]
    fn the_keypad_enter_follows_lnm_when_it_types_its_text() {
        let key = Key::Keypad(KeypadKey::Enter);
        assert_eq!(bytes(key, NONE), Some(b"\r".to_vec()));
        assert_eq!(bytes_in(key, NONE, NEWLINE), Some(b"\r\n".to_vec()));
    }

    #[test]
    fn lnm_does_not_change_other_keys_or_the_reserved_combinations() {
        assert_eq!(bytes_in(Key::Tab, NONE, NEWLINE), Some(b"\t".to_vec()));
        assert_eq!(bytes_in(Key::Text("a"), NONE, NEWLINE), Some(b"a".to_vec()));
        let logo = Modifiers { logo: true, ..NONE };
        assert_eq!(bytes_in(Key::Enter, logo, NEWLINE), None);
    }

    #[test]
    fn enter_with_meta_keeps_the_line_ending_of_lnm() {
        // Meta only prefixes text; Enter stays what it is.
        assert_eq!(bytes_in(Key::Enter, META, NEWLINE), Some(b"\r\n".to_vec()));
    }

    // --- kitty keyboard protocol, "disambiguate escape codes" (H3.5) ---

    const KITTY: KeyModes = KeyModes {
        cursor_keys: false,
        keypad: false,
        newline: false,
        disambiguate: true,
    };
    const SHIFT: Modifiers = Modifiers {
        shift: true,
        ..NONE
    };
    const ALT: Modifiers = Modifiers { alt: true, ..NONE };

    fn kitty(key: Key<'_>, mods: Modifiers) -> Option<Vec<u8>> {
        bytes_in(key, mods, KITTY)
    }

    fn some(bytes: &[u8]) -> Option<Vec<u8>> {
        Some(bytes.to_vec())
    }

    #[test]
    fn kitty_enter_tab_and_backspace_alone_keep_their_bytes() {
        assert_eq!(kitty(Key::Enter, NONE), some(b"\r"));
        assert_eq!(kitty(Key::Tab, NONE), some(b"\t"));
        assert_eq!(kitty(Key::Backspace, NONE), some(b"\x7f"));
        let lnm = KeyModes {
            newline: true,
            ..KITTY
        };
        assert_eq!(bytes_in(Key::Enter, NONE, lnm), some(b"\r\n"));
    }

    #[test]
    fn kitty_enter_tab_and_backspace_with_modifiers_are_csi_u() {
        assert_eq!(kitty(Key::Enter, SHIFT), some(b"\x1b[13;2u"));
        assert_eq!(kitty(Key::Enter, CTRL), some(b"\x1b[13;5u"));
        assert_eq!(kitty(Key::Enter, ALT), some(b"\x1b[13;3u"));
        assert_eq!(kitty(Key::Tab, SHIFT), some(b"\x1b[9;2u"));
        assert_eq!(kitty(Key::Tab, CTRL), some(b"\x1b[9;5u"));
        assert_eq!(kitty(Key::Backspace, CTRL), some(b"\x1b[127;5u"));
        assert_eq!(kitty(Key::Backspace, ALT), some(b"\x1b[127;3u"));
        let ctrl_shift = Modifiers {
            ctrl: true,
            ..SHIFT
        };
        assert_eq!(kitty(Key::Enter, ctrl_shift), some(b"\x1b[13;6u"));
        // LNM does not change the modified Enter.
        let lnm = KeyModes {
            newline: true,
            ..KITTY
        };
        assert_eq!(bytes_in(Key::Enter, SHIFT, lnm), some(b"\x1b[13;2u"));
    }

    #[test]
    fn kitty_escape_is_csi_u() {
        assert_eq!(kitty(Key::Escape, NONE), some(b"\x1b[27u"));
        assert_eq!(kitty(Key::Escape, SHIFT), some(b"\x1b[27;2u"));
        assert_eq!(kitty(Key::Escape, CTRL), some(b"\x1b[27;5u"));
    }

    #[test]
    fn kitty_text_alone_or_with_shift_is_sent_as_it_is() {
        assert_eq!(kitty(Key::Text("a"), NONE), some(b"a"));
        assert_eq!(kitty(Key::Text("A"), SHIFT), some(b"A"));
        assert_eq!(kitty(Key::Text("@"), SHIFT), some(b"@"));
        assert_eq!(kitty(Key::Text("ñ"), NONE), some("ñ".as_bytes()));
        assert_eq!(kitty(Key::Text(" "), NONE), some(b" "));
        assert_eq!(kitty(Key::Text(""), NONE), None);
        // `option` that composes: the composed character is text.
        assert_eq!(kitty(Key::Text("|"), ALT), some(b"|"));
    }

    #[test]
    fn kitty_ctrl_and_meta_send_the_code_of_the_key() {
        assert_eq!(kitty(Key::Text("c"), CTRL), some(b"\x1b[99;5u"));
        assert_eq!(kitty(Key::Text("a"), CTRL), some(b"\x1b[97;5u"));
        assert_eq!(kitty(Key::Text(" "), CTRL), some(b"\x1b[32;5u"));
        let ctrl_shift = Modifiers {
            ctrl: true,
            ..SHIFT
        };
        // Lowercase, even when the application passed the shifted letter.
        assert_eq!(kitty(Key::Text("a"), ctrl_shift), some(b"\x1b[97;6u"));
        assert_eq!(kitty(Key::Text("A"), ctrl_shift), some(b"\x1b[97;6u"));
        assert_eq!(kitty(Key::Text("x"), META), some(b"\x1b[120;3u"));
        let ctrl_meta = Modifiers { ctrl: true, ..META };
        assert_eq!(kitty(Key::Text("x"), ctrl_meta), some(b"\x1b[120;7u"));
        assert_eq!(kitty(Key::Text("ñ"), CTRL), some(b"\x1b[241;5u"));
        // `alt` that composes does not count, `ctrl` does.
        let ctrl_alt = Modifiers { ctrl: true, ..ALT };
        assert_eq!(kitty(Key::Text("a"), ctrl_alt), some(b"\x1b[97;5u"));
        // More than one character has no single code: the text goes as it is.
        assert_eq!(kitty(Key::Text("ab"), CTRL), some(b"ab"));
    }

    #[test]
    fn kitty_keypad_types_its_text_and_enter_has_its_own_code() {
        let keypad = |key| Key::Keypad(key);
        assert_eq!(kitty(keypad(KeypadKey::Digit(1)), NONE), some(b"1"));
        assert_eq!(kitty(keypad(KeypadKey::Add), NONE), some(b"+"));
        assert_eq!(
            kitty(keypad(KeypadKey::Digit(1)), CTRL),
            some(b"\x1b[49;5u")
        );
        assert_eq!(kitty(keypad(KeypadKey::Enter), NONE), some(b"\x1b[57414u"));
        assert_eq!(
            kitty(keypad(KeypadKey::Enter), SHIFT),
            some(b"\x1b[57414;2u")
        );
        // DECKPAM does not apply.
        let app_keypad = KeyModes {
            keypad: true,
            ..KITTY
        };
        assert_eq!(
            bytes_in(keypad(KeypadKey::Digit(1)), NONE, app_keypad),
            some(b"1")
        );
        assert_eq!(
            bytes_in(keypad(KeypadKey::Enter), NONE, app_keypad),
            some(b"\x1b[57414u")
        );
    }

    #[test]
    fn kitty_leaves_the_other_keys_as_they_were() {
        let keys = [
            Key::ArrowUp,
            Key::ArrowDown,
            Key::ArrowLeft,
            Key::ArrowRight,
            Key::Home,
            Key::End,
            Key::Insert,
            Key::Delete,
            Key::PageUp,
            Key::PageDown,
            Key::Function(1),
            Key::Function(3),
            Key::Function(5),
            Key::Function(12),
        ];
        for key in keys {
            for mods in every_modifier() {
                for cursor_keys in [false, true] {
                    let classic = KeyModes {
                        cursor_keys,
                        ..KeyModes::default()
                    };
                    let with_kitty = KeyModes {
                        disambiguate: true,
                        ..classic
                    };
                    assert_eq!(
                        bytes_in(key, mods, with_kitty),
                        bytes_in(key, mods, classic),
                        "{key:?} {mods:?} DECCKM {cursor_keys}"
                    );
                }
            }
        }
    }

    #[test]
    fn kitty_keeps_cmd_for_the_shortcuts() {
        let cmd = Modifiers { logo: true, ..NONE };
        for key in [
            Key::Enter,
            Key::Escape,
            Key::Tab,
            Key::Text("a"),
            Key::Keypad(KeypadKey::Enter),
        ] {
            assert_eq!(kitty(key, cmd), None, "{key:?}");
            assert_eq!(
                kitty(key, Modifiers { shift: true, ..cmd }),
                None,
                "{key:?}"
            );
        }
    }

    #[test]
    fn without_the_protocol_shift_enter_is_still_a_return() {
        for mods in every_modifier() {
            assert_eq!(bytes(Key::Enter, mods), some(b"\r"), "{mods:?}");
        }
        assert_eq!(bytes(Key::Escape, NONE), some(b"\x1b"));
        assert_eq!(bytes(Key::Tab, SHIFT), some(b"\x1b[Z"));
        assert_eq!(bytes(Key::Text("c"), CTRL), some(b"\x03"));
    }

    /// Every combination of `shift`, `alt`, `ctrl` and Meta (which needs `alt`).
    fn every_modifier() -> Vec<Modifiers> {
        let mut all = Vec::new();
        for bits in 0..8u8 {
            let mods = Modifiers {
                shift: bits & 1 != 0,
                alt: bits & 2 != 0,
                ctrl: bits & 4 != 0,
                ..NONE
            };
            all.push(mods);
            if mods.alt {
                all.push(Modifiers { meta: true, ..mods });
            }
        }
        all
    }
}
