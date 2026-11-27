//! Mouse events to the bytes a terminal application expects (`?1000`, `?1002`, `?1003`
//! and the `?1006` format).

use crate::Modifiers;

/// How much of the mouse the program wants to hear about.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MouseLevel {
    /// Nothing is reported.
    #[default]
    None,
    /// Presses, releases and the wheel.
    Click,
    /// Also motion while a button is held.
    Drag,
    /// Also motion with no button held.
    Motion,
}

/// How a report is written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MouseFormat {
    /// `ESC [ M` and three bytes; positions past column 222 cannot be written.
    #[default]
    Normal,
    /// `ESC [ < b ; x ; y M` (or `m` on release).
    Sgr,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Middle,
    Right,
}

impl MouseButton {
    fn code(self) -> u32 {
        match self {
            Self::Left => 0,
            Self::Middle => 1,
            Self::Right => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseAction {
    Press(MouseButton),
    Release(MouseButton),
    /// The pointer moved to another cell, with a button held or not.
    Move(Option<MouseButton>),
    WheelUp,
    WheelDown,
}

/// A mouse event on a cell of the grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MouseEvent {
    pub action: MouseAction,
    /// Row and column of the cell, from 0.
    pub row: usize,
    pub col: usize,
    /// Only `shift`, `alt` and `ctrl` are reported.
    pub mods: Modifiers,
}

/// The report for `event`, or `None` when the level does not include it or the
/// position cannot be written in the format.
pub fn encode_mouse(event: MouseEvent, level: MouseLevel, format: MouseFormat) -> Option<Vec<u8>> {
    let wanted = match event.action {
        MouseAction::Press(_)
        | MouseAction::Release(_)
        | MouseAction::WheelUp
        | MouseAction::WheelDown => level != MouseLevel::None,
        MouseAction::Move(Some(_)) => matches!(level, MouseLevel::Drag | MouseLevel::Motion),
        MouseAction::Move(None) => level == MouseLevel::Motion,
    };
    if !wanted {
        return None;
    }
    let mut code = match event.action {
        MouseAction::Press(button) => button.code(),
        // The normal format does not say which button went up.
        MouseAction::Release(button) => match format {
            MouseFormat::Normal => 3,
            MouseFormat::Sgr => button.code(),
        },
        MouseAction::Move(Some(button)) => button.code() + 32,
        MouseAction::Move(None) => 3 + 32,
        MouseAction::WheelUp => 64,
        MouseAction::WheelDown => 65,
    };
    code += 4 * u32::from(event.mods.shift)
        + 8 * u32::from(event.mods.alt)
        + 16 * u32::from(event.mods.ctrl);
    match format {
        MouseFormat::Normal => {
            let bytes = [
                u8::try_from(32 + code).ok()?,
                u8::try_from(event.col + 33).ok()?,
                u8::try_from(event.row + 33).ok()?,
            ];
            let mut out = vec![0x1b, b'[', b'M'];
            out.extend_from_slice(&bytes);
            Some(out)
        }
        MouseFormat::Sgr => {
            let end = if matches!(event.action, MouseAction::Release(_)) {
                'm'
            } else {
                'M'
            };
            Some(format!("\x1b[<{code};{};{}{end}", event.col + 1, event.row + 1).into_bytes())
        }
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

    fn event(action: MouseAction) -> MouseEvent {
        MouseEvent {
            action,
            row: 4,
            col: 9,
            mods: NONE,
        }
    }

    fn sgr(action: MouseAction, level: MouseLevel) -> Option<String> {
        encode_mouse(event(action), level, MouseFormat::Sgr)
            .map(|bytes| String::from_utf8(bytes).unwrap())
    }

    const LEFT: MouseAction = MouseAction::Press(MouseButton::Left);

    #[test]
    fn nothing_is_reported_at_level_none() {
        for action in [LEFT, MouseAction::WheelUp, MouseAction::Move(None)] {
            for format in [MouseFormat::Normal, MouseFormat::Sgr] {
                assert_eq!(encode_mouse(event(action), MouseLevel::None, format), None);
            }
        }
    }

    #[test]
    fn normal_format_press_and_release() {
        let press = encode_mouse(event(LEFT), MouseLevel::Click, MouseFormat::Normal);
        assert_eq!(press, Some(vec![0x1b, b'[', b'M', 32, 42, 37]));
        let release = encode_mouse(
            event(MouseAction::Release(MouseButton::Right)),
            MouseLevel::Click,
            MouseFormat::Normal,
        );
        assert_eq!(release, Some(vec![0x1b, b'[', b'M', 35, 42, 37]));
        let right = encode_mouse(
            event(MouseAction::Press(MouseButton::Right)),
            MouseLevel::Click,
            MouseFormat::Normal,
        );
        assert_eq!(right, Some(vec![0x1b, b'[', b'M', 34, 42, 37]));
    }

    #[test]
    fn sgr_format_press_and_release_keep_the_button() {
        assert_eq!(
            sgr(LEFT, MouseLevel::Click).as_deref(),
            Some("\x1b[<0;10;5M")
        );
        assert_eq!(
            sgr(MouseAction::Release(MouseButton::Middle), MouseLevel::Click).as_deref(),
            Some("\x1b[<1;10;5m")
        );
    }

    #[test]
    fn the_wheel_is_reported_at_every_level() {
        for level in [MouseLevel::Click, MouseLevel::Drag, MouseLevel::Motion] {
            assert_eq!(
                sgr(MouseAction::WheelUp, level).as_deref(),
                Some("\x1b[<64;10;5M")
            );
            assert_eq!(
                sgr(MouseAction::WheelDown, level).as_deref(),
                Some("\x1b[<65;10;5M")
            );
        }
    }

    #[test]
    fn motion_depends_on_the_level_and_the_button() {
        let drag = MouseAction::Move(Some(MouseButton::Left));
        let hover = MouseAction::Move(None);
        assert_eq!(sgr(drag, MouseLevel::Click), None);
        assert_eq!(sgr(hover, MouseLevel::Click), None);
        assert_eq!(
            sgr(drag, MouseLevel::Drag).as_deref(),
            Some("\x1b[<32;10;5M")
        );
        assert_eq!(sgr(hover, MouseLevel::Drag), None);
        assert_eq!(
            sgr(drag, MouseLevel::Motion).as_deref(),
            Some("\x1b[<32;10;5M")
        );
        assert_eq!(
            sgr(hover, MouseLevel::Motion).as_deref(),
            Some("\x1b[<35;10;5M")
        );
    }

    #[test]
    fn normal_format_motion_adds_32() {
        let drag = encode_mouse(
            event(MouseAction::Move(Some(MouseButton::Middle))),
            MouseLevel::Drag,
            MouseFormat::Normal,
        );
        assert_eq!(drag, Some(vec![0x1b, b'[', b'M', 32 + 33, 42, 37]));
    }

    #[test]
    fn modifiers_add_to_the_button() {
        let mut with = event(LEFT);
        with.mods = Modifiers {
            shift: true,
            alt: true,
            ctrl: true,
            ..NONE
        };
        let bytes = encode_mouse(with, MouseLevel::Click, MouseFormat::Sgr).unwrap();
        assert_eq!(bytes, b"\x1b[<28;10;5M");
        with.mods = Modifiers { ctrl: true, ..NONE };
        let bytes = encode_mouse(with, MouseLevel::Click, MouseFormat::Sgr).unwrap();
        assert_eq!(bytes, b"\x1b[<16;10;5M");
    }

    #[test]
    fn the_platform_key_and_meta_are_not_reported() {
        let mut with = event(LEFT);
        with.mods = Modifiers {
            logo: true,
            meta: true,
            ..NONE
        };
        let bytes = encode_mouse(with, MouseLevel::Click, MouseFormat::Sgr).unwrap();
        assert_eq!(bytes, b"\x1b[<0;10;5M");
    }

    #[test]
    fn the_normal_format_stops_at_column_222() {
        let mut far = event(LEFT);
        far.col = 222;
        let last = encode_mouse(far, MouseLevel::Click, MouseFormat::Normal);
        assert_eq!(last, Some(vec![0x1b, b'[', b'M', 32, 255, 37]));
        far.col = 223;
        assert_eq!(
            encode_mouse(far, MouseLevel::Click, MouseFormat::Normal),
            None
        );
        far.col = 0;
        far.row = 223;
        assert_eq!(
            encode_mouse(far, MouseLevel::Click, MouseFormat::Normal),
            None
        );
    }

    #[test]
    fn sgr_has_no_column_limit() {
        let mut far = event(LEFT);
        far.col = 500;
        far.row = 300;
        let bytes = encode_mouse(far, MouseLevel::Click, MouseFormat::Sgr).unwrap();
        assert_eq!(bytes, b"\x1b[<0;501;301M");
    }
}
