//! What the mouse does once the window has turned its events into cells and lines: which
//! motion is worth reporting, how the wheel adds up, and where each event goes (the
//! program as mouse reports, the program as arrow keys, or nowhere).

use std::time::{Duration, Instant};

use bamboo_input::{
    Action, Key, KeyModes, Modifiers, MouseAction, MouseButton, MouseEvent, MouseFormat,
    MouseLevel, ScrollAction, encode, encode_mouse,
};
use bamboo_term::{InputModes, SelectionKind, Terminal};

/// How many rows of history one notch of a mouse wheel moves.
pub const ROWS_PER_NOTCH: f32 = 3.0;

/// The most lines one wheel event can send, so a runaway delta cannot flood the shell.
const MAX_WHEEL_LINES: i32 = 32;

/// The longest between two clicks for the second to be a double click.
pub const MULTI_CLICK: Duration = Duration::from_millis(400);

/// The key modes the terminal asked for, in the terms of `bamboo-input`.
pub fn key_modes(modes: InputModes) -> KeyModes {
    KeyModes {
        cursor_keys: modes.cursor_keys,
        keypad: modes.keypad,
        newline: modes.newline,
        disambiguate: modes.keyboard_flags & 1 != 0,
    }
}

/// The text a character key is sent as. With the kitty protocol and `ctrl` or Meta held,
/// it is the key without `shift` or `option` (`base`), because the protocol sends its
/// code: `ctrl+shift+2` is the code of `2`, not of `@`. Otherwise it is `text`, as before.
pub fn key_text<'a>(
    text: &'a str,
    base: Option<&'a str>,
    mods: Modifiers,
    modes: KeyModes,
) -> &'a str {
    match base {
        Some(base) if modes.disambiguate && (mods.ctrl || mods.meta) && !base.is_empty() => base,
        _ => text,
    }
}

fn mouse_level(modes: InputModes) -> MouseLevel {
    match modes.mouse_level {
        bamboo_term::MouseLevel::None => MouseLevel::None,
        bamboo_term::MouseLevel::Click => MouseLevel::Click,
        bamboo_term::MouseLevel::Drag => MouseLevel::Drag,
        bamboo_term::MouseLevel::Motion => MouseLevel::Motion,
    }
}

fn mouse_format(modes: InputModes) -> MouseFormat {
    match modes.mouse_format {
        bamboo_term::MouseFormat::Normal => MouseFormat::Normal,
        bamboo_term::MouseFormat::Sgr => MouseFormat::Sgr,
    }
}

/// The cell under a pointer at `position` physical pixels, or `None` when it is over the
/// padding or past the grid.
pub fn cell_at(
    position: (f64, f64),
    cell: (u32, u32),
    padding: (u32, u32),
    grid: (usize, usize),
) -> Option<(usize, usize)> {
    let x = position.0 - f64::from(padding.0);
    let y = position.1 - f64::from(padding.1);
    if x < 0.0 || y < 0.0 || cell.0 == 0 || cell.1 == 0 {
        return None;
    }
    let col = (x / f64::from(cell.0)) as usize;
    let row = (y / f64::from(cell.1)) as usize;
    (row < grid.0 && col < grid.1).then_some((row, col))
}

/// Where a dragged pointer is in relation to the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Inside,
    /// Over the top margin or above the window.
    Above,
    /// Under the last row.
    Below,
}

/// The cell nearest to `position` physical pixels, and whether the pointer is above or
/// below the text. Sideways it is the first or last column.
pub fn drag_target(
    position: (f64, f64),
    cell: (u32, u32),
    padding: (u32, u32),
    grid: (usize, usize),
) -> ((usize, usize), Edge) {
    if cell.0 == 0 || cell.1 == 0 || grid.0 == 0 || grid.1 == 0 {
        return ((0, 0), Edge::Inside);
    }
    let x = ((position.0 - f64::from(padding.0)) / f64::from(cell.0)).floor();
    let y = ((position.1 - f64::from(padding.1)) / f64::from(cell.1)).floor();
    let col = x.clamp(0.0, (grid.1 - 1) as f64) as usize;
    if y < 0.0 {
        ((0, col), Edge::Above)
    } else if y >= grid.0 as f64 {
        ((grid.0 - 1, col), Edge::Below)
    } else {
        ((y as usize, col), Edge::Inside)
    }
}

/// Whether the left button selects text instead of going to the program: when the program
/// does not listen to the mouse, or `shift` is held (H3.4 R10).
pub fn selects(modes: InputModes, shift: bool) -> bool {
    shift || modes.mouse_level == bamboo_term::MouseLevel::None
}

/// The state of a selection gesture: how many clicks in a row and whether the button is
/// being dragged.
#[derive(Debug, Default)]
pub struct Selector {
    /// When and where the last press was, and how many in a row it makes (1 to 3).
    last: Option<(Instant, (usize, usize), u8)>,
    dragging: bool,
}

impl Selector {
    /// The left button went down on `cell` at `now`: what to select. The second press on
    /// the same cell within [`MULTI_CLICK`] is a word, the third a row, and the fourth
    /// starts over.
    pub fn press(&mut self, cell: (usize, usize), now: Instant) -> SelectionKind {
        let count = match self.last {
            Some((at, last, count))
                if last == cell && now.saturating_duration_since(at) <= MULTI_CLICK =>
            {
                if count >= 3 { 1 } else { count + 1 }
            }
            _ => 1,
        };
        self.last = Some((now, cell, count));
        self.dragging = true;
        match count {
            1 => SelectionKind::Simple,
            2 => SelectionKind::Word,
            _ => SelectionKind::Line,
        }
    }

    /// Whether the button is down after a press that selects.
    pub fn dragging(&self) -> bool {
        self.dragging
    }

    /// The button went up.
    pub fn release(&mut self) {
        self.dragging = false;
    }
}

/// How often the view moves while a selection is dragged above or below the text, with
/// the pointer still or moving.
pub const AUTOSCROLL_INTERVAL: Duration = Duration::from_millis(50);
/// The most rows the view moves at each step, far from the text.
pub const AUTOSCROLL_MAX_ROWS: usize = 10;

/// How many rows the view moves at each step of a drag with the pointer `y` physical
/// pixels down the window: none over the text, one just above or below it, and one more
/// for each row farther away, up to [`AUTOSCROLL_MAX_ROWS`].
pub fn autoscroll_rows(y: f64, cell_height: u32, top: u32, rows: usize) -> usize {
    if cell_height == 0 {
        return 0;
    }
    let top = f64::from(top);
    let bottom = top + (rows as u32 * cell_height) as f64;
    let beyond = if y < top {
        top - y
    } else if y >= bottom {
        y - bottom
    } else {
        return 0;
    };
    (1 + (beyond / f64::from(cell_height)) as usize).min(AUTOSCROLL_MAX_ROWS)
}

/// Moves the free end of the selection to `cell`. Above or below the text it also moves
/// the view `rows` rows towards the older or the newer output (nothing on the alternate
/// screen, which has no history). Says whether anything changed.
pub fn drag_selection(
    terminal: &mut Terminal,
    cell: (usize, usize),
    edge: Edge,
    rows: usize,
) -> bool {
    let scrolled = match edge {
        _ if rows == 0 => false,
        Edge::Inside => false,
        Edge::Above => terminal.scroll_up(rows),
        Edge::Below => terminal.scroll_down(rows),
    };
    let moved = terminal.select_update(cell.0, cell.1);
    scrolled || moved
}

/// The pointer's state between events.
#[derive(Debug, Default)]
pub struct Pointer {
    /// The last cell the pointer was seen on, as `(row, col)`.
    cell: Option<(usize, usize)>,
    /// The button held, if any.
    held: Option<MouseButton>,
    /// Wheel movement not yet sent, in lines: positive is up.
    wheel: f32,
}

impl Pointer {
    /// The pointer moved to `cell`. Returns the motion worth reporting: only a change of
    /// cell counts.
    pub fn moved(&mut self, cell: (usize, usize)) -> Option<MouseEvent> {
        if self.cell == Some(cell) {
            return None;
        }
        self.cell = Some(cell);
        Some(self.event(MouseAction::Move(self.held), cell))
    }

    /// A button went down on `cell` (`None` over the padding, where it is ignored).
    pub fn pressed(
        &mut self,
        button: MouseButton,
        cell: Option<(usize, usize)>,
    ) -> Option<MouseEvent> {
        let cell = cell?;
        self.cell = Some(cell);
        self.held = Some(button);
        Some(self.event(MouseAction::Press(button), cell))
    }

    /// A button went up. It is reported on the last known cell even if the pointer has
    /// left the window, so the program is not left with a button held.
    pub fn released(&mut self, button: MouseButton) -> Option<MouseEvent> {
        if self.held == Some(button) {
            self.held = None;
        }
        let cell = self.cell?;
        Some(self.event(MouseAction::Release(button), cell))
    }

    /// Adds wheel movement in lines (positive is up) and returns the whole lines to
    /// send, with the sign. A change of direction drops what was left over.
    pub fn wheel(&mut self, lines: f32) -> i32 {
        if lines == 0.0 || !lines.is_finite() {
            return 0;
        }
        if self.wheel != 0.0 && (self.wheel > 0.0) != (lines > 0.0) {
            self.wheel = 0.0;
        }
        self.wheel += lines;
        let whole = self.wheel.trunc();
        self.wheel -= whole;
        (whole as i32).clamp(-MAX_WHEEL_LINES, MAX_WHEEL_LINES)
    }

    pub fn cell(&self) -> Option<(usize, usize)> {
        self.cell
    }

    fn event(&self, action: MouseAction, cell: (usize, usize)) -> MouseEvent {
        MouseEvent {
            action,
            row: cell.0,
            col: cell.1,
            mods: Modifiers::default(),
        }
    }
}

/// The bytes for a mouse event, or `None` when the program is not listening or `shift`
/// is held (reserved for selecting text).
pub fn mouse_bytes(mut event: MouseEvent, mods: Modifiers, modes: InputModes) -> Option<Vec<u8>> {
    if mods.shift {
        return None;
    }
    event.mods = mods;
    encode_mouse(event, mouse_level(modes), mouse_format(modes))
}

/// The bytes for `lines` of wheel (positive is up) at `cell`: mouse reports when the
/// program listens to the mouse, arrow keys on the alternate screen when `?1007` allows,
/// and nothing otherwise.
pub fn wheel_bytes(
    lines: i32,
    cell: (usize, usize),
    mods: Modifiers,
    modes: InputModes,
    alternate_screen: bool,
) -> Vec<u8> {
    let up = lines > 0;
    let mut out = Vec::new();
    for _ in 0..lines.unsigned_abs() {
        let action = if up {
            MouseAction::WheelUp
        } else {
            MouseAction::WheelDown
        };
        let event = MouseEvent {
            action,
            row: cell.0,
            col: cell.1,
            mods,
        };
        if let Some(report) = mouse_bytes(event, mods, modes) {
            out.extend_from_slice(&report);
        } else if mods.shift && modes.mouse_level != bamboo_term::MouseLevel::None {
            // Held for selecting: the wheel does not become arrows behind its back.
        } else if modes.mouse_level == bamboo_term::MouseLevel::None
            && alternate_screen
            && modes.alternate_scroll
        {
            let key = if up { Key::ArrowUp } else { Key::ArrowDown };
            if let Some(bytes) = encode(key, Modifiers::default(), key_modes(modes)) {
                out.extend_from_slice(&bytes);
            }
        }
    }
    out
}

/// Whether the wheel moves the view through the history: on the normal screen, when the
/// program does not listen to the mouse. Otherwise it is the program's: mouse reports, or
/// arrow keys on the alternate screen ([`wheel_bytes`]).
pub fn wheel_scrolls_history(modes: InputModes, alternate_screen: bool) -> bool {
    !alternate_screen && modes.mouse_level == bamboo_term::MouseLevel::None
}

/// The rows of history a wheel movement of `lines` stands for: a notch of a mouse wheel
/// (`notch`) is [`ROWS_PER_NOTCH`] rows and a trackpad gives the rows it covers.
pub fn history_rows(lines: f32, notch: bool) -> f32 {
    if notch { lines * ROWS_PER_NOTCH } else { lines }
}

/// The action for `rows` whole rows of wheel (positive is up, towards older output).
pub fn wheel_action(rows: i32) -> Option<ScrollAction> {
    match rows {
        0 => None,
        rows if rows > 0 => Some(ScrollAction::Up(rows as usize)),
        rows => Some(ScrollAction::Down(rows.unsigned_abs() as usize)),
    }
}

/// The move of the view an action of the keybindings stands for, or `None` when it is not
/// a scroll one. A page is the rows of the screen minus one, so a row of context stays.
pub fn scroll_of(action: &Action, rows: usize) -> Option<ScrollAction> {
    let page = rows.saturating_sub(1).max(1);
    match action {
        Action::ScrollUp => Some(ScrollAction::Up(page)),
        Action::ScrollDown => Some(ScrollAction::Down(page)),
        Action::ScrollToTop => Some(ScrollAction::Top),
        Action::ScrollToBottom => Some(ScrollAction::Bottom),
        _ => None,
    }
}

/// Moves the view of `terminal` as `action` says. Says whether it moved.
pub fn apply_scroll(action: ScrollAction, terminal: &mut Terminal) -> bool {
    match action {
        ScrollAction::Up(rows) => terminal.scroll_up(rows),
        ScrollAction::Down(rows) => terminal.scroll_down(rows),
        ScrollAction::Top => terminal.scroll_to_top(),
        ScrollAction::Bottom => terminal.scroll_to_bottom(),
    }
}

/// The focus report: `ESC [ I` or `ESC [ O`, only when the program asked for it.
pub fn focus_bytes(focused: bool, modes: InputModes) -> Option<&'static [u8]> {
    modes
        .focus_reporting
        .then_some(if focused { b"\x1b[I" } else { b"\x1b[O" })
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
    const SHIFT: Modifiers = Modifiers {
        shift: true,
        ..NONE
    };

    #[test]
    fn the_keyboard_flags_turn_on_disambiguate() {
        assert!(!key_modes(InputModes::default()).disambiguate);
        let kitty = InputModes {
            keyboard_flags: 1,
            ..InputModes::default()
        };
        assert!(key_modes(kitty).disambiguate);
    }

    #[test]
    fn the_kitty_protocol_sends_the_key_without_modifiers() {
        let kitty = KeyModes {
            disambiguate: true,
            ..KeyModes::default()
        };
        let ctrl = Modifiers { ctrl: true, ..NONE };
        let ctrl_shift = Modifiers {
            ctrl: true,
            ..SHIFT
        };
        let meta = Modifiers {
            alt: true,
            meta: true,
            ..NONE
        };
        // `ctrl+shift+a` and `ctrl+shift+2` give the code of `a` and `2`.
        assert_eq!(key_text("A", Some("a"), ctrl_shift, kitty), "a");
        assert_eq!(key_text("@", Some("2"), ctrl_shift, kitty), "2");
        assert_eq!(key_text("c", Some("c"), ctrl, kitty), "c");
        assert_eq!(key_text("x", Some("x"), meta, kitty), "x");
        // Without `ctrl` or Meta the text is what the key typed.
        assert_eq!(key_text("@", Some("2"), SHIFT, kitty), "@");
        let alt = Modifiers { alt: true, ..NONE };
        assert_eq!(key_text("|", Some("1"), alt, kitty), "|");
        // Without the protocol nothing changes.
        assert_eq!(
            key_text("A", Some("a"), ctrl_shift, KeyModes::default()),
            "A"
        );
        // Without a key to fall back on, the text stays.
        assert_eq!(key_text("a", None, ctrl, kitty), "a");
        assert_eq!(key_text("a", Some(""), ctrl, kitty), "a");
    }

    fn modes(level: bamboo_term::MouseLevel, sgr: bool) -> InputModes {
        InputModes {
            mouse_level: level,
            mouse_format: if sgr {
                bamboo_term::MouseFormat::Sgr
            } else {
                bamboo_term::MouseFormat::Normal
            },
            ..InputModes::default()
        }
    }

    #[test]
    fn a_position_maps_to_a_cell_after_the_padding() {
        // Cells of 10 x 20 pixels, 5 x 4 of padding, a grid of 3 rows and 4 columns.
        let at = |x, y| cell_at((x, y), (10, 20), (5, 4), (3, 4));
        assert_eq!(at(5.0, 4.0), Some((0, 0)));
        assert_eq!(at(14.9, 23.9), Some((0, 0)));
        assert_eq!(at(15.0, 24.0), Some((1, 1)));
        assert_eq!(at(44.9, 63.9), Some((2, 3)));
    }

    #[test]
    fn the_padding_and_the_outside_have_no_cell() {
        let at = |x, y| cell_at((x, y), (10, 20), (5, 4), (3, 4));
        assert_eq!(at(4.9, 10.0), None);
        assert_eq!(at(10.0, 3.9), None);
        assert_eq!(at(45.0, 10.0), None, "past the last column");
        assert_eq!(at(10.0, 64.0), None, "past the last row");
        assert_eq!(at(-3.0, -3.0), None);
    }

    #[test]
    fn motion_is_reported_only_when_the_cell_changes() {
        let mut pointer = Pointer::default();
        assert!(pointer.moved((1, 1)).is_some());
        assert!(pointer.moved((1, 1)).is_none());
        let event = pointer.moved((1, 2)).unwrap();
        assert_eq!((event.row, event.col), (1, 2));
        assert_eq!(event.action, MouseAction::Move(None));
    }

    #[test]
    fn motion_carries_the_held_button() {
        let mut pointer = Pointer::default();
        pointer.pressed(MouseButton::Left, Some((0, 0)));
        let event = pointer.moved((0, 1)).unwrap();
        assert_eq!(event.action, MouseAction::Move(Some(MouseButton::Left)));
        pointer.released(MouseButton::Left);
        let event = pointer.moved((0, 2)).unwrap();
        assert_eq!(event.action, MouseAction::Move(None));
    }

    #[test]
    fn a_press_over_the_padding_is_ignored() {
        let mut pointer = Pointer::default();
        assert!(pointer.pressed(MouseButton::Left, None).is_none());
        assert!(
            pointer.released(MouseButton::Left).is_none(),
            "no cell known"
        );
        let event = pointer.moved((0, 0)).unwrap();
        assert_eq!(event.action, MouseAction::Move(None), "nothing is held");
    }

    #[test]
    fn a_release_is_reported_on_the_last_known_cell() {
        let mut pointer = Pointer::default();
        pointer.pressed(MouseButton::Right, Some((3, 4)));
        pointer.moved((3, 6));
        let event = pointer.released(MouseButton::Right).unwrap();
        assert_eq!(event.action, MouseAction::Release(MouseButton::Right));
        assert_eq!((event.row, event.col), (3, 6));
    }

    #[test]
    fn a_press_of_another_button_does_not_clear_the_held_one() {
        let mut pointer = Pointer::default();
        pointer.pressed(MouseButton::Left, Some((0, 0)));
        pointer.released(MouseButton::Right);
        let event = pointer.moved((0, 1)).unwrap();
        assert_eq!(event.action, MouseAction::Move(Some(MouseButton::Left)));
    }

    #[test]
    fn the_wheel_adds_up_fractions() {
        let mut pointer = Pointer::default();
        assert_eq!(pointer.wheel(0.4), 0);
        assert_eq!(pointer.wheel(0.4), 0);
        assert_eq!(pointer.wheel(0.4), 1);
        assert_eq!(pointer.wheel(0.9), 1, "0.2 left over plus 0.9");
        assert_eq!(pointer.wheel(-2.0), -2, "the 0.1 left over is dropped");
    }

    #[test]
    fn a_change_of_direction_drops_the_leftover() {
        let mut pointer = Pointer::default();
        assert_eq!(pointer.wheel(0.8), 0);
        assert_eq!(pointer.wheel(-0.5), 0);
        assert_eq!(pointer.wheel(-0.5), -1, "0.5 + 0.5, not 0.8 cancelled");
    }

    #[test]
    fn the_wheel_ignores_zero_and_not_a_number() {
        let mut pointer = Pointer::default();
        assert_eq!(pointer.wheel(0.0), 0);
        assert_eq!(pointer.wheel(f32::NAN), 0);
        assert_eq!(pointer.wheel(f32::INFINITY), 0);
    }

    #[test]
    fn one_wheel_event_sends_a_bounded_number_of_lines() {
        let mut pointer = Pointer::default();
        assert_eq!(pointer.wheel(1000.0), MAX_WHEEL_LINES);
        assert_eq!(pointer.wheel(-1000.0), -MAX_WHEEL_LINES);
    }

    #[test]
    fn a_press_is_reported_with_the_modifiers() {
        let event = MouseEvent {
            action: MouseAction::Press(MouseButton::Left),
            row: 0,
            col: 0,
            mods: NONE,
        };
        let ctrl = Modifiers { ctrl: true, ..NONE };
        let bytes = mouse_bytes(event, ctrl, modes(bamboo_term::MouseLevel::Click, true));
        assert_eq!(bytes.as_deref(), Some(&b"\x1b[<16;1;1M"[..]));
    }

    #[test]
    fn nothing_is_sent_without_a_mouse_level() {
        let event = MouseEvent {
            action: MouseAction::Press(MouseButton::Left),
            row: 0,
            col: 0,
            mods: NONE,
        };
        assert_eq!(mouse_bytes(event, NONE, InputModes::default()), None);
    }

    #[test]
    fn shift_keeps_the_mouse_from_the_program() {
        let event = MouseEvent {
            action: MouseAction::Press(MouseButton::Left),
            row: 0,
            col: 0,
            mods: NONE,
        };
        let listening = modes(bamboo_term::MouseLevel::Motion, true);
        assert_eq!(mouse_bytes(event, SHIFT, listening), None);
    }

    #[test]
    fn the_wheel_is_reported_when_the_program_listens() {
        let listening = modes(bamboo_term::MouseLevel::Click, true);
        let bytes = wheel_bytes(2, (0, 0), NONE, listening, true);
        assert_eq!(bytes, b"\x1b[<64;1;1M\x1b[<64;1;1M");
        let bytes = wheel_bytes(-1, (0, 0), NONE, listening, false);
        assert_eq!(bytes, b"\x1b[<65;1;1M");
    }

    #[test]
    fn the_wheel_becomes_arrows_only_on_the_alternate_screen() {
        let plain = InputModes::default();
        assert_eq!(wheel_bytes(2, (0, 0), NONE, plain, true), b"\x1b[A\x1b[A");
        assert_eq!(wheel_bytes(-1, (0, 0), NONE, plain, true), b"\x1b[B");
        assert!(wheel_bytes(2, (0, 0), NONE, plain, false).is_empty());
    }

    #[test]
    fn the_wheel_arrows_follow_decckm() {
        let app = InputModes {
            cursor_keys: true,
            ..InputModes::default()
        };
        assert_eq!(wheel_bytes(1, (0, 0), NONE, app, true), b"\x1bOA");
    }

    #[test]
    fn the_wheel_arrows_can_be_turned_off() {
        let off = InputModes {
            alternate_scroll: false,
            ..InputModes::default()
        };
        assert!(wheel_bytes(3, (0, 0), NONE, off, true).is_empty());
    }

    #[test]
    fn shift_stops_the_wheel_report_without_turning_it_into_arrows() {
        let listening = modes(bamboo_term::MouseLevel::Click, true);
        assert!(wheel_bytes(2, (0, 0), SHIFT, listening, true).is_empty());
    }

    #[test]
    fn the_focus_report_needs_the_mode() {
        let on = InputModes {
            focus_reporting: true,
            ..InputModes::default()
        };
        assert_eq!(focus_bytes(true, on), Some(&b"\x1b[I"[..]));
        assert_eq!(focus_bytes(false, on), Some(&b"\x1b[O"[..]));
        assert_eq!(focus_bytes(true, InputModes::default()), None);
        assert_eq!(focus_bytes(false, InputModes::default()), None);
    }

    // --- the history (H6.1) ---

    fn terminal_with_history() -> Terminal {
        let mut terminal = Terminal::new(3, 10);
        let mut processor = bamboo_term::Processor::new();
        processor.advance(
            &mut terminal,
            b"l0\r\nl1\r\nl2\r\nl3\r\nl4\r\nl5\r\nl6\r\nl7\r\nl8\r\nl9",
        );
        terminal
    }

    #[test]
    fn the_wheel_moves_the_history_only_on_the_normal_screen_without_mouse_reports() {
        let none = modes(bamboo_term::MouseLevel::None, false);
        assert!(wheel_scrolls_history(none, false));
        assert!(
            !wheel_scrolls_history(none, true),
            "arrows go to the program"
        );
        for level in [
            bamboo_term::MouseLevel::Click,
            bamboo_term::MouseLevel::Drag,
            bamboo_term::MouseLevel::Motion,
        ] {
            assert!(
                !wheel_scrolls_history(modes(level, true), false),
                "{level:?}"
            );
        }
        // Whether `?1007` is on does not matter on the normal screen.
        let no_scroll = InputModes {
            alternate_scroll: false,
            ..none
        };
        assert!(wheel_scrolls_history(no_scroll, false));
    }

    #[test]
    fn a_notch_is_three_rows_and_the_trackpad_gives_its_own() {
        assert_eq!(history_rows(1.0, true), 3.0);
        assert_eq!(history_rows(-2.0, true), -6.0);
        assert_eq!(history_rows(0.4, false), 0.4);
        // A trackpad adds up its fractions into whole rows, like the arrows do.
        let mut pointer = Pointer::default();
        assert_eq!(pointer.wheel(history_rows(0.4, false)), 0);
        assert_eq!(pointer.wheel(history_rows(0.4, false)), 0);
        assert_eq!(pointer.wheel(history_rows(0.4, false)), 1);
        // And a notch is three rows at once.
        assert_eq!(pointer.wheel(history_rows(1.0, true)), 3);
    }

    #[test]
    fn the_wheel_up_goes_back_and_down_comes_forward() {
        assert_eq!(wheel_action(3), Some(ScrollAction::Up(3)));
        assert_eq!(wheel_action(-2), Some(ScrollAction::Down(2)));
        assert_eq!(wheel_action(0), None);
    }

    #[test]
    fn an_action_moves_the_view_and_says_whether_it_did() {
        let mut terminal = terminal_with_history();
        assert!(apply_scroll(ScrollAction::Up(2), &mut terminal));
        assert_eq!(terminal.display_offset(), 2);
        assert!(apply_scroll(ScrollAction::Down(1), &mut terminal));
        assert_eq!(terminal.display_offset(), 1);
        assert!(apply_scroll(ScrollAction::Top, &mut terminal));
        assert_eq!(terminal.display_offset(), terminal.history_len());
        assert!(
            !apply_scroll(ScrollAction::Up(1), &mut terminal),
            "at the top"
        );
        assert!(apply_scroll(ScrollAction::Bottom, &mut terminal));
        assert_eq!(terminal.display_offset(), 0);
        assert!(
            !apply_scroll(ScrollAction::Down(1), &mut terminal),
            "at the bottom"
        );
    }

    #[test]
    fn a_page_is_a_row_short_of_the_screen_and_never_less_than_one() {
        for (rows, page) in [(24, 23), (2, 1), (1, 1), (0, 1)] {
            assert_eq!(
                scroll_of(&Action::ScrollUp, rows),
                Some(ScrollAction::Up(page))
            );
            assert_eq!(
                scroll_of(&Action::ScrollDown, rows),
                Some(ScrollAction::Down(page))
            );
        }
        assert_eq!(scroll_of(&Action::ScrollToTop, 24), Some(ScrollAction::Top));
        assert_eq!(
            scroll_of(&Action::ScrollToBottom, 24),
            Some(ScrollAction::Bottom)
        );
        assert_eq!(scroll_of(&Action::Copy, 24), None);
    }

    #[test]
    fn a_page_up_shows_the_rows_before_the_screen_with_one_of_context() {
        // A page is a row short of the screen: from the bottom, one page up leaves the
        // top row of the live screen as the last one in view.
        let mut terminal = terminal_with_history();
        let rows = terminal.rows();
        let key = scroll_of(&Action::ScrollUp, rows).unwrap();
        assert_eq!(key, ScrollAction::Up(2));
        apply_scroll(key, &mut terminal);
        assert_eq!(terminal.view_cell(2, 0).ch, 'l', "l7 is the last row now");
        assert_eq!(terminal.view_cell(2, 1).ch, '7');
    }

    // --- selecting (H6.2) ---

    #[test]
    fn clicks_in_a_row_on_the_same_cell_go_from_a_point_to_a_word_to_a_row_and_start_over() {
        let mut selector = Selector::default();
        let t0 = Instant::now();
        let step = Duration::from_millis(100);
        let kinds: Vec<_> = (0..5)
            .map(|n| selector.press((2, 3), t0 + step * n))
            .collect();
        assert_eq!(
            kinds,
            [
                SelectionKind::Simple,
                SelectionKind::Word,
                SelectionKind::Line,
                SelectionKind::Simple,
                SelectionKind::Word
            ]
        );
    }

    #[test]
    fn another_cell_or_a_pause_starts_the_count_again() {
        let mut selector = Selector::default();
        let t0 = Instant::now();
        selector.press((0, 0), t0);
        assert_eq!(
            selector.press((0, 1), t0 + Duration::from_millis(50)),
            SelectionKind::Simple
        );
        assert_eq!(
            selector.press((0, 1), t0 + Duration::from_millis(50) + MULTI_CLICK),
            SelectionKind::Word,
            "exactly the limit still counts"
        );
        assert_eq!(
            selector.press((0, 1), t0 + Duration::from_millis(51) + MULTI_CLICK * 2),
            SelectionKind::Simple
        );
    }

    #[test]
    fn the_drag_lasts_from_the_press_to_the_release() {
        let mut selector = Selector::default();
        assert!(!selector.dragging());
        selector.press((0, 0), Instant::now());
        assert!(selector.dragging());
        selector.release();
        assert!(!selector.dragging());
    }

    #[test]
    fn the_left_button_selects_unless_the_program_listens_and_shift_is_not_held() {
        let none = modes(bamboo_term::MouseLevel::None, false);
        let click = modes(bamboo_term::MouseLevel::Click, true);
        assert!(selects(none, false));
        assert!(selects(none, true));
        assert!(!selects(click, false));
        assert!(selects(click, true), "shift keeps it for selecting");
    }

    #[test]
    fn dragging_outside_the_text_gives_the_nearest_cell_and_the_side() {
        // Cells of 10 x 20, padding 5 x 4, 3 rows and 4 columns.
        let at = |x, y| drag_target((x, y), (10, 20), (5, 4), (3, 4));
        assert_eq!(at(20.0, 30.0), ((1, 1), Edge::Inside));
        assert_eq!(
            at(-50.0, 30.0),
            ((1, 0), Edge::Inside),
            "left of the window"
        );
        assert_eq!(at(500.0, 30.0), ((1, 3), Edge::Inside), "right of it");
        assert_eq!(at(20.0, 2.0), ((0, 1), Edge::Above), "in the margin");
        assert_eq!(at(20.0, -30.0), ((0, 1), Edge::Above));
        assert_eq!(at(20.0, 64.0), ((2, 1), Edge::Below));
        assert_eq!(at(900.0, 900.0), ((2, 3), Edge::Below));
    }

    fn history_terminal() -> Terminal {
        let mut terminal = Terminal::new(4, 20);
        bamboo_term::Processor::new().advance(
            &mut terminal,
            (0..12)
                .map(|n| format!("l{n}\r\n"))
                .collect::<String>()
                .as_bytes(),
        );
        terminal
    }

    #[test]
    fn dragging_above_the_text_moves_the_view_back_a_row_and_extends_the_selection() {
        let mut terminal = history_terminal();
        terminal.select_start(SelectionKind::Line, 0, 0);
        assert!(drag_selection(&mut terminal, (0, 0), Edge::Above, 1));
        assert_eq!(terminal.display_offset(), 1);
        assert!(drag_selection(&mut terminal, (0, 0), Edge::Above, 1));
        assert_eq!(terminal.display_offset(), 2);
        let text = terminal.selection_text().unwrap();
        assert_eq!(text.lines().count(), 3, "{text:?}");
        // Below it comes back.
        assert!(drag_selection(&mut terminal, (3, 0), Edge::Below, 1));
        assert_eq!(terminal.display_offset(), 1);
    }

    #[test]
    fn dragging_inside_changes_only_when_the_selection_does() {
        let mut terminal = history_terminal();
        terminal.select_start(SelectionKind::Simple, 0, 0);
        assert!(drag_selection(&mut terminal, (0, 1), Edge::Inside, 0));
        assert!(!drag_selection(&mut terminal, (0, 1), Edge::Inside, 0));
        assert_eq!(terminal.display_offset(), 0);
    }

    #[test]
    fn the_view_moves_faster_the_farther_the_pointer_is_from_the_text() {
        // Rows of 20 px from y = 30 to y = 90.
        let rows = |y| autoscroll_rows(y, 20, 30, 3);
        assert_eq!(rows(30.0), 0);
        assert_eq!(rows(89.0), 0);
        assert_eq!(rows(29.0), 1);
        assert_eq!(rows(90.0), 1);
        assert_eq!(rows(9.0), 2);
        assert_eq!(rows(-60.0), 5);
        assert_eq!(rows(130.0), 3);
        assert_eq!(rows(10_000.0), AUTOSCROLL_MAX_ROWS);
        assert_eq!(autoscroll_rows(0.0, 0, 30, 3), 0);
    }

    #[test]
    fn a_step_far_from_the_text_moves_several_rows() {
        let mut terminal = history_terminal();
        terminal.select_start(SelectionKind::Simple, 0, 0);
        assert!(drag_selection(&mut terminal, (0, 0), Edge::Above, 3));
        assert_eq!(terminal.display_offset(), 3);
        // Moving the end without a step does not scroll.
        assert!(!drag_selection(&mut terminal, (0, 0), Edge::Above, 0));
        assert_eq!(terminal.display_offset(), 3);
    }

    #[test]
    fn dragging_outside_on_the_alternate_screen_does_not_scroll() {
        let mut terminal = history_terminal();
        bamboo_term::Processor::new().advance(&mut terminal, b"\x1b[?1049h");
        terminal.select_start(SelectionKind::Line, 1, 0);
        drag_selection(&mut terminal, (0, 0), Edge::Above, 1);
        assert_eq!(terminal.display_offset(), 0);
    }
}
