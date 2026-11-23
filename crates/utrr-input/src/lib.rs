//! Keys to bytes, keybindings and actions.

use std::borrow::Cow;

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

/// Translates a key press into the bytes a terminal application expects.
///
/// Returns `None` when the key produces no input, for example any combination
/// with the platform key, which is reserved for shortcuts. The exceptions are the
/// text-editing keys: `Backspace` (see [`backspace`]) and the left and right arrows
/// (see [`arrow`]).
pub fn encode<'a>(key: Key<'a>, mods: Modifiers) -> Option<Cow<'a, [u8]>> {
    let editing_key = matches!(key, Key::Backspace | Key::ArrowLeft | Key::ArrowRight);
    if mods.logo && !editing_key {
        return None;
    }
    match key {
        Key::Text(text) => encode_text(text, mods),
        Key::Enter => Some(Cow::Borrowed(b"\r")),
        Key::Backspace => Some(Cow::Borrowed(backspace(mods))),
        Key::Tab if mods.shift => Some(Cow::Borrowed(b"\x1b[Z")),
        Key::Tab => Some(Cow::Borrowed(b"\t")),
        Key::Escape => Some(Cow::Borrowed(b"\x1b")),
        Key::ArrowUp => Some(arrow(b'A', mods)),
        Key::ArrowDown => Some(arrow(b'B', mods)),
        Key::ArrowRight => Some(arrow(b'C', mods)),
        Key::ArrowLeft => Some(arrow(b'D', mods)),
    }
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
/// moves by word (`ESC b` / `ESC f`). Other modifiers use the xterm sequence.
fn arrow(letter: u8, mods: Modifiers) -> Cow<'static, [u8]> {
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

    const NONE: Modifiers = Modifiers {
        shift: false,
        alt: false,
        ctrl: false,
        logo: false,
        meta: false,
    };
    const CTRL: Modifiers = Modifiers { ctrl: true, ..NONE };

    fn bytes(key: Key<'_>, mods: Modifiers) -> Option<Vec<u8>> {
        encode(key, mods).map(Cow::into_owned)
    }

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
}
