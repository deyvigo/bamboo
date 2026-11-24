//! Keys to bytes, keybindings and actions.

use std::borrow::Cow;

mod mouse;

pub use mouse::{MouseAction, MouseButton, MouseEvent, MouseFormat, MouseLevel, encode_mouse};

/// A key press, independent of the windowing library.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key<'a> {
    /// Text produced by the key, already affected by layout, shift and dead keys.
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

/// What the keys that move the view through the history ask for. The names are the
/// actions `scroll_up`, `scroll_down`, `scroll_to_top` and `scroll_to_bottom`.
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

/// The scroll action a key press stands for, or `None` when it is not one and goes on to
/// [`encode`]. Until the shortcuts are configurable these four are fixed: `shift` with
/// `PageUp` or `PageDown` moves a page (`rows` minus one, so a row of context stays) and
/// the platform key with `Home` or `End` goes to the top or the bottom. They only exist on
/// the normal screen: on the alternate one the keys belong to the program.
pub fn scroll_key(
    key: Key<'_>,
    mods: Modifiers,
    alternate_screen: bool,
    rows: usize,
) -> Option<ScrollAction> {
    if alternate_screen {
        return None;
    }
    let page = rows.saturating_sub(1).max(1);
    let only = |shift, logo| {
        mods.shift == shift && mods.logo == logo && !mods.alt && !mods.ctrl && !mods.meta
    };
    match key {
        Key::PageUp if only(true, false) => Some(ScrollAction::Up(page)),
        Key::PageDown if only(true, false) => Some(ScrollAction::Down(page)),
        Key::Home if only(false, true) => Some(ScrollAction::Top),
        Key::End if only(false, true) => Some(ScrollAction::Bottom),
        _ => None,
    }
}

/// Translates a key press into the bytes a terminal application expects.
///
/// Returns `None` when the key produces no input, for example any combination
/// with the platform key, which is reserved for shortcuts. The exceptions are the
/// text-editing keys: `Backspace` (see [`backspace`]) and the left and right arrows
/// (see [`arrow`]).
pub fn encode<'a>(key: Key<'a>, mods: Modifiers, modes: KeyModes) -> Option<Cow<'a, [u8]>> {
    let editing_key = matches!(key, Key::Backspace | Key::ArrowLeft | Key::ArrowRight);
    if mods.logo && !editing_key {
        return None;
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

/// The bytes for `Backspace`, following the usual macOS terminal conventions:
/// `cmd` deletes to the start of the line (`Ctrl+U`), `ctrl` deletes the previous
/// word (`Ctrl+W`) and `alt` sends `ESC DEL`, which zsh binds to `backward-kill-word`.
fn backspace(mods: Modifiers) -> &'static [u8] {
    if mods.logo {
        b"\x15"
    } else if mods.ctrl {
        b"\x17"
    } else if mods.alt {
        b"\x1b\x7f"
    } else {
        b"\x7f"
    }
}

/// The bytes for an arrow key, following the usual macOS terminal conventions:
/// `cmd` moves to the start (`Ctrl+A`) or end (`Ctrl+E`) of the line, and `alt` alone
/// moves by word (`ESC b` / `ESC f`). Other modifiers use the xterm sequence. With
/// DECCKM, an arrow with no modifiers is `ESC O` and the letter.
fn arrow(letter: u8, mods: Modifiers, modes: KeyModes) -> Cow<'static, [u8]> {
    match (letter, mods.logo, mods.alt && !mods.ctrl && !mods.shift) {
        (b'D', true, _) => return Cow::Borrowed(b"\x01"),
        (b'C', true, _) => return Cow::Borrowed(b"\x05"),
        (b'D', false, true) => return Cow::Borrowed(b"\x1bb"),
        (b'C', false, true) => return Cow::Borrowed(b"\x1bf"),
        _ => {}
    }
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

    const NO_MODS: Modifiers = Modifiers {
        shift: false,
        alt: false,
        ctrl: false,
        logo: false,
        meta: false,
    };

    #[test]
    fn the_four_scroll_keys_give_their_actions() {
        let shift = Modifiers {
            shift: true,
            ..NO_MODS
        };
        let cmd = Modifiers {
            logo: true,
            ..NO_MODS
        };
        assert_eq!(
            scroll_key(Key::PageUp, shift, false, 24),
            Some(ScrollAction::Up(23))
        );
        assert_eq!(
            scroll_key(Key::PageDown, shift, false, 24),
            Some(ScrollAction::Down(23))
        );
        assert_eq!(
            scroll_key(Key::Home, cmd, false, 24),
            Some(ScrollAction::Top)
        );
        assert_eq!(
            scroll_key(Key::End, cmd, false, 24),
            Some(ScrollAction::Bottom)
        );
    }

    #[test]
    fn a_page_is_a_row_short_of_the_screen_and_never_less_than_one() {
        let shift = Modifiers {
            shift: true,
            ..NO_MODS
        };
        for (rows, page) in [(50, 49), (2, 1), (1, 1), (0, 1)] {
            assert_eq!(
                scroll_key(Key::PageUp, shift, false, rows),
                Some(ScrollAction::Up(page)),
                "{rows} rows"
            );
        }
    }

    #[test]
    fn other_keys_and_other_modifiers_are_not_scroll_keys() {
        let all = [
            Key::PageUp,
            Key::PageDown,
            Key::Home,
            Key::End,
            Key::ArrowUp,
            Key::Text("a"),
        ];
        // Without modifiers, or with more than the one the action takes.
        for key in all {
            assert_eq!(scroll_key(key, NO_MODS, false, 24), None, "{key:?}");
        }
        for extra in [
            Modifiers {
                shift: true,
                ctrl: true,
                ..NO_MODS
            },
            Modifiers {
                shift: true,
                alt: true,
                ..NO_MODS
            },
            Modifiers {
                shift: true,
                logo: true,
                ..NO_MODS
            },
            Modifiers {
                logo: true,
                alt: true,
                ..NO_MODS
            },
            Modifiers {
                logo: true,
                ctrl: true,
                ..NO_MODS
            },
        ] {
            for key in [Key::PageUp, Key::PageDown, Key::Home, Key::End] {
                assert_eq!(scroll_key(key, extra, false, 24), None, "{key:?} {extra:?}");
            }
        }
        // `shift` goes with the pages and `cmd` with the ends, not the other way round.
        let shift = Modifiers {
            shift: true,
            ..NO_MODS
        };
        let cmd = Modifiers {
            logo: true,
            ..NO_MODS
        };
        assert_eq!(scroll_key(Key::Home, shift, false, 24), None);
        assert_eq!(scroll_key(Key::PageUp, cmd, false, 24), None);
    }

    #[test]
    fn on_the_alternate_screen_the_keys_belong_to_the_program() {
        let shift = Modifiers {
            shift: true,
            ..NO_MODS
        };
        let cmd = Modifiers {
            logo: true,
            ..NO_MODS
        };
        assert_eq!(scroll_key(Key::PageUp, shift, true, 24), None);
        assert_eq!(scroll_key(Key::End, cmd, true, 24), None);
        // And they still encode as they did: `shift+PageUp` reaches the program.
        assert_eq!(
            encode(Key::PageUp, shift, KeyModes::default()).as_deref(),
            Some(&b"\x1b[5;2~"[..])
        );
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
    };
    const APP_KEYPAD: KeyModes = KeyModes {
        cursor_keys: false,
        keypad: true,
        newline: false,
    };
    const NEWLINE: KeyModes = KeyModes {
        cursor_keys: false,
        keypad: false,
        newline: true,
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
    fn cmd_left_and_right_move_to_the_line_ends() {
        let logo = Modifiers { logo: true, ..NONE };
        assert_eq!(bytes(Key::ArrowLeft, logo), Some(vec![0x01]));
        assert_eq!(bytes(Key::ArrowRight, logo), Some(vec![0x05]));
        // Up and down stay reserved for shortcuts.
        assert_eq!(bytes(Key::ArrowUp, logo), None);
        assert_eq!(bytes(Key::ArrowDown, logo), None);
    }

    #[test]
    fn alt_left_and_right_move_by_word() {
        let alt = Modifiers { alt: true, ..NONE };
        assert_eq!(bytes(Key::ArrowLeft, alt), Some(b"\x1bb".to_vec()));
        assert_eq!(bytes(Key::ArrowRight, alt), Some(b"\x1bf".to_vec()));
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
    fn cmd_backspace_deletes_to_line_start() {
        let logo = Modifiers { logo: true, ..NONE };
        assert_eq!(bytes(Key::Backspace, logo), Some(vec![0x15]));
    }

    #[test]
    fn ctrl_backspace_deletes_the_previous_word() {
        assert_eq!(bytes(Key::Backspace, CTRL), Some(vec![0x17]));
    }

    #[test]
    fn alt_backspace_sends_escape_delete() {
        let alt = Modifiers { alt: true, ..NONE };
        assert_eq!(bytes(Key::Backspace, alt), Some(vec![0x1b, 0x7f]));
    }

    #[test]
    fn backspace_modifier_priority() {
        let all = Modifiers {
            shift: true,
            alt: true,
            ctrl: true,
            logo: true,
            meta: false,
        };
        assert_eq!(bytes(Key::Backspace, all), Some(vec![0x15]));
        let shift = Modifiers {
            shift: true,
            ..NONE
        };
        assert_eq!(bytes(Key::Backspace, shift), Some(vec![0x7f]));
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
        assert_eq!(bytes(Key::ArrowLeft, META), Some(b"\x1bb".to_vec()));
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
            Some(b"\x1bb".to_vec())
        );
        let logo = Modifiers { logo: true, ..NONE };
        assert_eq!(
            bytes_in(Key::ArrowLeft, logo, APP_CURSOR),
            Some(b"\x01".to_vec())
        );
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
}
