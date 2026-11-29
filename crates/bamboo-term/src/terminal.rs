use unicode_width::UnicodeWidthChar;
use vte::{Params, Perform};

mod directory;
mod links;
mod prompts;
mod search;
mod selection;
mod unsupported;

pub use directory::CurrentDirectory;
pub use links::Link;
pub use selection::{SelectionKind, SelectionMove};

use unsupported::Seq;

use crate::history::History;
use crate::keyboard::KeyboardStack;
use crate::{Attrs, Cell, Color, CursorStyle, Grid, Style, StyleTable, Underline};

/// Columns between tab stops.
const TAB_WIDTH: usize = 8;

/// How many rows of history a terminal keeps until it is told otherwise.
pub const DEFAULT_SCROLLBACK_LINES: usize = 10_000;

/// How many bytes of history a terminal keeps until it is told otherwise: 10 MB.
pub const DEFAULT_SCROLLBACK_LIMIT: usize = 10 * 1024 * 1024;

/// The most bytes of replies kept waiting for the application to write them to the
/// shell. A program that asks questions without ever reading the answers cannot make
/// the terminal grow.
const REPLY_LIMIT: usize = 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Cursor {
    row: usize,
    col: usize,
}

/// The normal screen while the alternate one is in use, with its saved cursor. The
/// alternate screen only exists between entering and leaving, so its memory is freed on
/// exit.
#[derive(Debug)]
struct Inactive {
    grid: Grid,
    saved: SavedCursor,
    /// The keyboard protocol flags of the normal screen, while the alternate one is active.
    keyboard: KeyboardStack,
}

/// How much of the mouse a program wants to hear about (`?1000`, `?1002`, `?1003`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MouseLevel {
    /// No mouse reporting.
    #[default]
    None,
    /// Presses, releases and the wheel (`?1000`).
    Click,
    /// Also motion while a button is held (`?1002`).
    Drag,
    /// Also motion with no button held (`?1003`).
    Motion,
}

/// How mouse events are written (`?1006`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MouseFormat {
    /// `ESC [ M` and three bytes.
    #[default]
    Normal,
    /// `ESC [ < b ; x ; y M` or `m` (`?1006`).
    Sgr,
}

/// The modes a program sets to say how it wants keys, the mouse and the focus.
///
/// They belong to the terminal, not to a screen: switching to the alternate screen does
/// not change them, and `ESC c` resets them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InputModes {
    /// DECCKM (`?1`): the arrows send `ESC O A` instead of `ESC [ A`.
    pub cursor_keys: bool,
    /// DECKPAM (`ESC =`) and DECKPNM (`ESC >`): the numeric keypad sends application keys.
    pub keypad: bool,
    /// `?1004`: report when the window gains or loses the focus.
    pub focus_reporting: bool,
    /// `?2004`: a paste is sent between `ESC [ 200 ~` and `ESC [ 201 ~`.
    pub bracketed_paste: bool,
    /// LNM (`CSI 20 h`): a line feed also returns the carriage, and Enter sends `CR LF`.
    pub newline: bool,
    /// `?1007`: on the alternate screen, the wheel sends arrow keys.
    pub alternate_scroll: bool,
    pub mouse_level: MouseLevel,
    pub mouse_format: MouseFormat,
    /// The kitty keyboard protocol flags of the active screen (`CSI > flags u`). Only the
    /// "disambiguate escape codes" bit (`1`) is ever set.
    pub keyboard_flags: u8,
}

impl Default for InputModes {
    fn default() -> Self {
        Self {
            cursor_keys: false,
            keypad: false,
            focus_reporting: false,
            bracketed_paste: false,
            newline: false,
            alternate_scroll: true,
            mouse_level: MouseLevel::None,
            mouse_format: MouseFormat::Normal,
            keyboard_flags: 0,
        }
    }
}

/// A character set that G0 or G1 can hold.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Charset {
    /// Characters are written as they come (`ESC ( B`).
    #[default]
    Ascii,
    /// The DEC special graphics set, with the line-drawing characters (`ESC ( 0`).
    DecGraphics,
}

/// The character sets in use: G0 and G1, and which of them is active (`SI` and `SO`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Charsets {
    g: [Charset; 2],
    /// `SO` made G1 the active set; `SI` goes back to G0.
    shifted: bool,
}

impl Charsets {
    fn active(self) -> Charset {
        self.g[usize::from(self.shifted)]
    }
}

/// What the DEC special graphics set shows for `c`: the characters from `_` to `~` are
/// symbols and line-drawing pieces, and everything else is written as it comes.
fn dec_graphics(c: char) -> char {
    match c {
        '_' => ' ',
        '`' => '\u{25c6}',
        'a' => '\u{2592}',
        'b' => '\u{2409}',
        'c' => '\u{240c}',
        'd' => '\u{240d}',
        'e' => '\u{240a}',
        'f' => '\u{b0}',
        'g' => '\u{b1}',
        'h' => '\u{2424}',
        'i' => '\u{240b}',
        'j' => '\u{2518}',
        'k' => '\u{2510}',
        'l' => '\u{250c}',
        'm' => '\u{2514}',
        'n' => '\u{253c}',
        'o' => '\u{23ba}',
        'p' => '\u{23bb}',
        'q' => '\u{2500}',
        'r' => '\u{23bc}',
        's' => '\u{23bd}',
        't' => '\u{251c}',
        'u' => '\u{2524}',
        'v' => '\u{2534}',
        'w' => '\u{252c}',
        'x' => '\u{2502}',
        'y' => '\u{2264}',
        'z' => '\u{2265}',
        '{' => '\u{3c0}',
        '|' => '\u{2260}',
        '}' => '\u{a3}',
        '~' => '\u{b7}',
        other => other,
    }
}

/// What `ESC 7` (DECSC) saves and `ESC 8` (DECRC) restores. The cursor shape is not part
/// of it: it belongs to the terminal.
#[derive(Clone, Copy, Debug, Default)]
struct SavedCursor {
    cursor: Cursor,
    pen: Style,
    pending_wrap: bool,
    origin_mode: bool,
    charsets: Charsets,
}

/// The state of a terminal screen, driven by the bytes a program writes.
///
/// Feed it with a [`Processor`].
#[derive(Debug)]
pub struct Terminal {
    grid: Grid,
    cursor: Cursor,
    saved: SavedCursor,
    /// Some while the alternate screen is active: the normal screen, put aside.
    inactive: Option<Inactive>,
    /// First and last rows (inclusive) of the scrolling region, set by DECSTBM.
    scroll_top: usize,
    scroll_bottom: usize,
    /// DECAWM: a character written in the last column wraps to the next line.
    auto_wrap: bool,
    /// DECOM: cursor addressing is relative to the scrolling region.
    origin_mode: bool,
    /// DECSCA: the characters written from now on are protected from selective erase.
    protect_new: bool,
    /// Whether `?40` allowed `?3` to act.
    allow_column_mode: bool,
    /// DECSCNM: the default text and background colors are drawn swapped.
    reverse_screen: bool,
    /// `?2026`: the program is in the middle of a synchronized update.
    synchronized: bool,
    /// The private modes kept by XTSAVE, with their state. At most one entry per mode
    /// DECRQM reports.
    saved_modes: Vec<(u16, bool)>,
    /// G0, G1 and which one is active. They belong to the terminal, not to a screen.
    charsets: Charsets,
    /// One flag per column: there is a tab stop there. Shared by both screens.
    tab_stops: Vec<bool>,
    /// How the program wants keys, the mouse and the focus.
    input_modes: InputModes,
    /// The kitty keyboard protocol flags of the active screen and their stack.
    keyboard: KeyboardStack,
    /// Replies to the queries of the program, waiting to be written to the shell.
    replies: Vec<u8>,
    /// The title of the window the program asked for with `OSC 0` or `OSC 2`.
    title: Option<String>,
    /// The name of the icon, or of the tab, the program asked for with `OSC 0` or
    /// `OSC 1`.
    icon_name: Option<String>,
    /// The directory the program last said it is in, with `OSC 7`. It belongs to the
    /// shell, not to the screen, so `ESC c` keeps it.
    current_directory: Option<CurrentDirectory>,
    /// The default text and background colors, as `[r, g, b]`, set by the application.
    default_colors: Option<([u8; 3], [u8; 3])>,
    /// The size of a cell in pixels, `(width, height)`, set by the application.
    cell_pixels: Option<(u32, u32)>,
    /// The last column was written; the next printable character wraps first.
    pending_wrap: bool,
    cursor_visible: bool,
    cursor_style: CursorStyle,
    /// The style at startup and after a reset (`ESC c`, `CSI 0 SP q`), set by the
    /// application from the configuration.
    default_cursor_style: CursorStyle,
    damaged: Vec<bool>,
    /// The rows that scrolled off the top of the normal screen.
    history: History,
    /// How many rows the view is scrolled back from the live screen: `0` follows it.
    display_offset: usize,
    /// The text selected with the mouse, if any.
    selection: Option<selection::Selection>,
    /// The text being looked for, with the current match (H11.1).
    search: Option<search::Search>,
    /// The destinations of the hyperlinks of the text (`OSC 8`, H11.2).
    links: links::LinkTable,
    /// The style given to the next characters, set by SGR.
    pen: Style,
    /// The interned index of `pen`, filled in the first time it is needed.
    pen_index: Option<u16>,
    styles: StyleTable,
}

impl Terminal {
    /// Creates a blank terminal.
    ///
    /// # Panics
    /// If `rows` or `cols` is zero.
    pub fn new(rows: usize, cols: usize) -> Self {
        Self {
            grid: Grid::new(rows, cols),
            cursor: Cursor::default(),
            saved: SavedCursor::default(),
            inactive: None,
            scroll_top: 0,
            scroll_bottom: rows - 1,
            auto_wrap: true,
            origin_mode: false,
            protect_new: false,
            allow_column_mode: false,
            reverse_screen: false,
            synchronized: false,
            saved_modes: Vec::new(),
            charsets: Charsets::default(),
            tab_stops: default_tab_stops(cols),
            input_modes: InputModes::default(),
            keyboard: KeyboardStack::default(),
            replies: Vec::new(),
            title: None,
            icon_name: None,
            current_directory: None,
            default_colors: None,
            cell_pixels: None,
            pending_wrap: false,
            cursor_visible: true,
            cursor_style: CursorStyle::DEFAULT,
            default_cursor_style: CursorStyle::DEFAULT,
            damaged: vec![true; rows],
            history: History::new(DEFAULT_SCROLLBACK_LINES, DEFAULT_SCROLLBACK_LIMIT),
            display_offset: 0,
            selection: None,
            search: None,
            links: links::LinkTable::default(),
            pen: Style::default(),
            pen_index: Some(0),
            styles: StyleTable::new(),
        }
    }

    pub fn grid(&self) -> &Grid {
        &self.grid
    }

    /// The styles the cells of the grid refer to.
    pub fn styles(&self) -> &StyleTable {
        &self.styles
    }

    /// DECSCNM: whether the default text and background colors are drawn swapped.
    pub fn reverse_screen(&self) -> bool {
        self.reverse_screen
    }

    /// `?2026`: whether the program is in the middle of a synchronized update, so what
    /// is on the screen may be half written and should not be shown yet.
    pub fn synchronized(&self) -> bool {
        self.synchronized
    }

    /// How the program wants keys, the mouse and the focus.
    pub fn input_modes(&self) -> InputModes {
        InputModes {
            keyboard_flags: self.keyboard.flags(),
            ..self.input_modes
        }
    }

    pub fn rows(&self) -> usize {
        self.grid.rows()
    }

    pub fn cols(&self) -> usize {
        self.grid.cols()
    }

    /// The cursor position as `(row, col)`.
    pub fn cursor(&self) -> (usize, usize) {
        (self.cursor.row, self.cursor.col)
    }

    /// Takes the replies to the queries received since the last call, in order, ready to
    /// be written to the shell.
    pub fn take_replies(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.replies)
    }

    /// The title of the window the program asked for with `OSC 0` or `OSC 2`, if it did
    /// and did not clear it.
    pub fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }

    /// The name of the icon the program asked for with `OSC 0` or `OSC 1`, if it did and
    /// did not clear it. Shells set it to a short form of the title (oh-my-zsh: the
    /// name of the command alone).
    pub fn icon_name(&self) -> Option<&str> {
        self.icon_name.as_deref()
    }

    /// What a tab shows of the program: the title, which is the whole of it, or the name
    /// of the icon when there is no title.
    pub fn tab_title(&self) -> Option<&str> {
        self.title().or(self.icon_name())
    }

    /// The directory the program last said it is in (`OSC 7`), if it did.
    pub fn current_directory(&self) -> Option<&CurrentDirectory> {
        self.current_directory.as_ref()
    }

    /// Tells the terminal the default text and background colors, `[r, g, b]`, which it
    /// reports when a program asks for them (`OSC 10` and `OSC 11`).
    pub fn set_default_colors(&mut self, foreground: [u8; 3], background: [u8; 3]) {
        self.default_colors = Some((foreground, background));
    }

    /// Tells the terminal how big a cell is, in pixels, for the size reports.
    pub fn set_cell_pixels(&mut self, width: u32, height: u32) {
        self.cell_pixels = Some((width, height));
    }

    /// Whether the alternate screen is the active one.
    pub fn alternate_screen(&self) -> bool {
        self.inactive.is_some()
    }

    pub fn cursor_visible(&self) -> bool {
        self.cursor_visible
    }

    /// Sets the cursor style at startup and the one `ESC c` and `CSI 0 SP q` go back to.
    ///
    /// It also becomes the current style, unless a program changed it with DECSCUSR since
    /// the previous default was set: a reloaded configuration does not override what a
    /// running program asked for.
    pub fn set_default_cursor_style(&mut self, style: CursorStyle) {
        let untouched = self.cursor_style == self.default_cursor_style;
        self.default_cursor_style = style;
        if untouched {
            self.cursor_style = style;
        }
        self.damage_row(self.cursor.row);
    }

    /// The shape and blinking the program asked for with DECSCUSR.
    pub fn cursor_style(&self) -> CursorStyle {
        self.cursor_style
    }

    /// The rows that changed since the last call to [`Self::clear_damage`].
    ///
    /// With the view scrolled back a change of the live screen can show in any row, so
    /// any change gives them all.
    pub fn damaged_rows(&self) -> impl Iterator<Item = usize> + '_ {
        let all = self.display_offset > 0 && self.damaged.iter().any(|&damaged| damaged);
        self.damaged
            .iter()
            .enumerate()
            .filter_map(move |(row, &damaged)| (damaged || all).then_some(row))
    }

    /// How many rows of history there are.
    pub fn history_len(&self) -> usize {
        self.history.len()
    }

    /// The most rows of history kept.
    pub fn scrollback_lines(&self) -> usize {
        self.history.cap()
    }

    /// Sets the most rows of history kept (`scrollback-lines`). Lowering it drops the
    /// oldest rows at once; `0` keeps none.
    pub fn set_scrollback_lines(&mut self, lines: usize) {
        self.history.set_cap(lines);
        self.keep_view_inside_history();
    }

    /// The most bytes of history kept.
    pub fn scrollback_limit(&self) -> usize {
        self.history.limit()
    }

    /// Sets the most bytes of history kept (`scrollback-limit`). Lowering it drops the
    /// oldest rows at once; `0` keeps none. The history is compressed, so a byte is
    /// worth several bytes of text.
    pub fn set_scrollback_limit(&mut self, bytes: usize) {
        self.history.set_limit(bytes);
        self.keep_view_inside_history();
    }

    /// What the history takes, as `scrollback-limit` counts it.
    pub fn history_bytes(&self) -> usize {
        self.history.bytes()
    }

    fn keep_view_inside_history(&mut self) {
        if self.display_offset > self.history.len() {
            self.display_offset = self.history.len();
            self.damage_all();
        }
        if self.display_offset == 0 {
            self.history.release_cache();
        }
    }

    /// How many rows the view is scrolled back from the live screen. `0` is the screen
    /// itself, which the view follows.
    pub fn display_offset(&self) -> usize {
        self.display_offset
    }

    /// The cell at `(row, col)` of what the view shows: the live screen, or the history
    /// followed by the screen when the view is scrolled back. A stored row is blank past
    /// its last cell and cut at the width of the screen.
    pub fn view_cell(&self, row: usize, col: usize) -> Cell {
        if self.display_offset == 0 || self.inactive.is_some() {
            return self.grid.cell(row, col);
        }
        let stored = self.history.len();
        let index = stored - self.display_offset + row;
        if index >= stored {
            return self.grid.cell(index - stored, col);
        }
        let cell = self.history.cell(index, col);
        // A wide character cut by a narrower screen would be half of one.
        if cell.flags & Cell::WIDE != 0 && col + 1 == self.cols() {
            return Cell::BLANK;
        }
        cell
    }

    /// Scrolls the view back `lines` rows, towards older output. Says whether it moved.
    /// Does nothing on the alternate screen, which has no history.
    pub fn scroll_up(&mut self, lines: usize) -> bool {
        self.set_display_offset(self.display_offset.saturating_add(lines))
    }

    /// Scrolls the view forward `lines` rows, towards the live screen. Says whether it moved.
    pub fn scroll_down(&mut self, lines: usize) -> bool {
        self.set_display_offset(self.display_offset.saturating_sub(lines))
    }

    /// Scrolls the view to the oldest row. Says whether it moved.
    pub fn scroll_to_top(&mut self) -> bool {
        self.set_display_offset(usize::MAX)
    }

    /// Scrolls the view to the live screen, which it follows from then on. Says whether
    /// it moved.
    pub fn scroll_to_bottom(&mut self) -> bool {
        self.set_display_offset(0)
    }

    fn set_display_offset(&mut self, offset: usize) -> bool {
        if self.inactive.is_some() {
            return false;
        }
        let offset = offset.min(self.history.len());
        if offset == self.display_offset {
            return false;
        }
        self.display_offset = offset;
        if offset == 0 {
            // Back on the live screen nothing reads the history: the decompressed blocks go.
            self.history.release_cache();
        }
        self.damage_all();
        true
    }

    /// Keeps the rows `rows` of the screen in the history, which must be the normal one.
    /// A view scrolled back moves with them, so what it shows does not change.
    fn push_to_history(&mut self, rows: std::ops::Range<usize>) {
        let mut kept = 0;
        for row in rows {
            kept += usize::from(self.history.push(self.grid.row(row)));
        }
        if self.display_offset > 0 {
            self.display_offset = (self.display_offset + kept).min(self.history.len());
        }
    }

    /// Marks the row of the cursor with `mark` (`Cell::PROMPT`, `Cell::OUTPUT`), on its
    /// first cell. Only on the normal screen: the alternate one has no history to move in.
    fn mark_row(&mut self, mark: u16) {
        if self.inactive.is_some() {
            return;
        }
        let row = self.cursor.row;
        self.grid.row_mut(row)[0].flags |= mark;
    }

    /// The marks of `row`.
    fn row_marks(&self, row: usize) -> u16 {
        self.grid.row(row)[0].flags & Cell::MARKS
    }

    /// Puts back on `row` the `marks` it had before its first cell was written or erased.
    fn restore_marks(&mut self, row: usize, marks: u16) {
        if marks != 0 {
            self.grid.row_mut(row)[0].flags |= marks;
        }
    }

    /// Marks the last cell of `row` as the one the text wrapped from, with `extra` flags.
    /// Nothing is drawn differently.
    fn mark_wrapped(&mut self, row: usize, extra: u16) {
        let col = self.cols() - 1;
        let mut cell = self.grid.cell(row, col);
        cell.flags |= Cell::WRAPLINE | extra;
        self.grid.set(row, col, cell);
    }

    /// Forgets the history and what is selected, and goes back to the live screen
    /// (`CSI 3 J`).
    pub fn clear_history(&mut self) {
        self.history.clear();
        self.selection = None;
        self.forget_search_match();
        if self.display_offset != 0 {
            self.display_offset = 0;
            self.damage_all();
        }
    }

    pub fn clear_damage(&mut self) {
        self.damaged.fill(false);
    }

    pub fn damage_all(&mut self) {
        self.damaged.fill(true);
    }

    /// Resizes the screen.
    ///
    /// When the number of columns changes, the text of the normal screen and of its
    /// history is re-wrapped: the lines that wrapped are joined and cut again at the new
    /// width, and the cursors and the scrolled view follow their characters. The
    /// alternate screen is never re-wrapped: its columns are truncated or padded.
    ///
    /// When there are more rows and the history is not empty, the screen is laid out the
    /// same way, so a full screen gets its rows back from the history and stays anchored at
    /// the bottom.
    ///
    /// When there are fewer rows, the top rows go to the history only as far as needed to
    /// keep the cursor visible. The cursors are clamped, a deferred wrap is resolved
    /// when the width changes, and everything is damaged.
    ///
    /// # Panics
    /// If `rows` or `cols` is zero.
    pub fn resize(&mut self, rows: usize, cols: usize) {
        assert!(rows > 0 && cols > 0, "terminal size must be non-zero");
        if (rows, cols) == (self.rows(), self.cols()) {
            return;
        }
        let old_cols = self.cols();
        let reflow = cols != old_cols;
        // At its prompt, the shell draws it again for the new width: what it drew for
        // the old one goes, so that re-wrapped it does not stay behind as a copy.
        let redrawn = if reflow && self.inactive.is_none() {
            self.clear_prompt()
        } else {
            None
        };
        // Taller with history behind: the rows come back from it, as the text re-wraps.
        let rewrap = reflow || (rows > self.rows() && self.history.len() > 0);
        if self.inactive.is_none() && rewrap {
            self.reflow_normal(rows, cols);
        } else {
            let drop_top = (self.cursor.row + 1).saturating_sub(rows);
            if self.inactive.is_none() {
                self.push_to_history(0..drop_top);
            }
            self.grid.resize(rows, cols, drop_top);
            self.cursor.row -= drop_top;
            if self.pending_wrap && reflow {
                // The cursor was logically past the last column: keep it right after the
                // last written character instead of on top of it.
                self.cursor.col = old_cols;
                self.pending_wrap = false;
            }
            self.saved.cursor.row = self.saved.cursor.row.saturating_sub(drop_top);
            for cursor in [&mut self.cursor, &mut self.saved.cursor] {
                cursor.row = cursor.row.min(rows - 1);
                cursor.col = cursor.col.min(cols - 1);
            }
        }
        if self.inactive.is_some() {
            if rewrap {
                self.reflow_normal(rows, cols);
            } else if let Some(inactive) = &mut self.inactive {
                // The normal screen is resized too, keeping the row its saved cursor is on.
                let drop = (inactive.saved.cursor.row + 1).saturating_sub(rows);
                for row in 0..drop {
                    self.history.push(inactive.grid.row(row));
                }
                inactive.grid.resize(rows, cols, drop);
                let cursor = &mut inactive.saved.cursor;
                cursor.row = (cursor.row - drop).min(rows - 1);
                cursor.col = cursor.col.min(cols - 1);
            }
        }
        // New columns get the default stops; the ones already set stay.
        self.tab_stops.truncate(cols);
        for col in self.tab_stops.len()..cols {
            self.tab_stops.push(col % TAB_WIDTH == 0);
        }
        self.scroll_top = 0;
        self.scroll_bottom = rows - 1;
        if let Some(below) = redrawn {
            // The shell goes back up as many rows as it believes it is below the start
            // of its prompt: the cursor goes that far below where the prompt starts now.
            let target = self.cursor.row + below;
            if target >= rows {
                self.scroll_region_up(0, target + 1 - rows);
            }
            self.cursor = Cursor {
                row: target.min(rows - 1),
                col: 0,
            };
            self.pending_wrap = false;
        }
        self.damaged = vec![true; rows];
        self.display_offset = self.display_offset.min(self.history.len());
        if self.display_offset == 0 {
            self.history.release_cache();
        }
        self.selection = None;
        self.forget_search_match();
    }

    /// When the cursor is in a prompt (a row marked by `OSC 133;A` above it, with no
    /// output started since), erases the prompt and what is below it and puts the cursor
    /// where it started, as the shell will draw it again when it learns the new size.
    /// Returns how many rows below the start of the prompt the cursor was: the shell
    /// goes back up that many before drawing.
    fn clear_prompt(&mut self) -> Option<usize> {
        let mut start = None;
        for row in (0..=self.cursor.row).rev() {
            let marks = self.row_marks(row);
            if marks & Cell::OUTPUT != 0 {
                return None;
            }
            if marks & Cell::PROMPT != 0 {
                start = Some(row);
                break;
            }
        }
        let start = start?;
        let below = self.cursor.row - start;
        let blank = Cell::BLANK;
        for row in start..self.rows() {
            self.grid.row_mut(row).fill(blank);
        }
        self.restore_marks(start, Cell::PROMPT);
        self.cursor = Cursor { row: start, col: 0 };
        self.pending_wrap = false;
        Some(below)
    }

    /// Re-wraps the normal screen, which is the active one or the one put aside, and the
    /// history to `cols` columns and `rows` rows.
    fn reflow_normal(&mut self, rows: usize, cols: usize) {
        let old_cols = self.cols();
        // With the same width a deferred wrap is still pending afterwards.
        let widths_differ = cols != old_cols;
        let at = |cursor: Cursor, pending: bool| {
            let col = if pending && widths_differ {
                old_cols
            } else {
                cursor.col
            };
            (cursor.row, col)
        };
        let anchors: Vec<(usize, usize)> = match &self.inactive {
            None => vec![
                at(self.cursor, self.pending_wrap),
                at(self.saved.cursor, self.saved.pending_wrap),
            ],
            Some(inactive) => vec![at(inactive.saved.cursor, inactive.saved.pending_wrap)],
        };
        let view_top = (self.display_offset > 0).then(|| self.history.len() - self.display_offset);
        let grid = match &self.inactive {
            None => &self.grid,
            Some(inactive) => &inactive.grid,
        };
        let out = crate::reflow::reflow(&self.history, grid, &anchors, view_top, rows, cols);
        self.history = out.history;
        self.display_offset = out.view_offset;
        let cursor_at = |(row, col): (usize, usize)| Cursor { row, col };
        match &mut self.inactive {
            None => {
                self.grid = out.grid;
                self.cursor = cursor_at(out.anchors[0]);
                self.saved.cursor = cursor_at(out.anchors[1]);
                if widths_differ {
                    self.pending_wrap = false;
                    self.saved.pending_wrap = false;
                }
            }
            Some(inactive) => {
                inactive.grid = out.grid;
                inactive.saved.cursor = cursor_at(out.anchors[0]);
                if widths_differ {
                    inactive.saved.pending_wrap = false;
                }
            }
        }
    }

    /// The style index of the current pen, interning it if needed.
    fn pen_style(&mut self) -> u16 {
        match self.pen_index {
            Some(index) => index,
            None => {
                let index = self.styles.intern(self.pen);
                self.pen_index = Some(index);
                index
            }
        }
    }

    /// The cell that erasing leaves behind: a space with the pen's background color
    /// (background color erase) and nothing else.
    /// Before a cell is overwritten: if it is one half of a wide character, the other half
    /// is blanked so it does not stay alone.
    fn clear_wide_at(&mut self, row: usize, col: usize) {
        let flags = self.grid.cell(row, col).flags;
        if flags & (Cell::WIDE | Cell::SPACER) == 0 {
            return;
        }
        let other = if flags & Cell::WIDE != 0 {
            col + 1
        } else {
            col.wrapping_sub(1)
        };
        if other < self.cols() {
            let blank = self.blank();
            self.grid.set(row, other, blank);
        }
    }

    /// Blanks the halves of wide characters that an edit left alone in `row`.
    fn fix_wide(&mut self, row: usize) {
        let blank = self.blank();
        self.grid.fix_wide(row, blank);
    }

    fn blank(&mut self) -> Cell {
        if self.pen.bg == Color::Default {
            return Cell::BLANK;
        }
        let style = self.styles.intern(Style {
            bg: self.pen.bg,
            ..Style::default()
        });
        Cell {
            style,
            ..Cell::BLANK
        }
    }

    fn damage_row(&mut self, row: usize) {
        self.damaged[row] = true;
    }

    fn damage_from(&mut self, row: usize) {
        self.damaged[row..].fill(true);
    }

    /// Moves the cursor, clamped to the grid, damaging the rows it leaves and enters.
    fn move_cursor(&mut self, row: usize, col: usize) {
        let row = row.min(self.rows() - 1);
        let col = col.min(self.cols() - 1);
        self.damage_row(self.cursor.row);
        self.damage_row(row);
        self.cursor = Cursor { row, col };
        self.pending_wrap = false;
    }

    /// Scrolls the rows `top..=scroll_bottom` up by `count`, damaging only them.
    fn scroll_region_up(&mut self, top: usize, count: usize) {
        let blank = self.blank();
        let bottom = self.scroll_bottom;
        if top == 0 && bottom + 1 == self.rows() && self.inactive.is_none() {
            // The rows that leave the whole screen by the top are history.
            self.push_to_history(0..count.min(self.rows()));
        }
        self.grid.scroll_up(top, bottom + 1, count, blank);
        self.damaged[top..=bottom].fill(true);
    }

    /// Scrolls the rows `top..=scroll_bottom` down by `count`, damaging only them.
    fn scroll_region_down(&mut self, top: usize, count: usize) {
        let blank = self.blank();
        let bottom = self.scroll_bottom;
        self.grid.scroll_down(top, bottom + 1, count, blank);
        self.damaged[top..=bottom].fill(true);
    }

    /// Moves down a row, scrolling the region when the cursor is on its bottom row. Below
    /// the region, on the last row of the screen, it stays put.
    fn line_feed(&mut self) {
        if self.cursor.row == self.scroll_bottom {
            self.scroll_region_up(self.scroll_top, 1);
            self.pending_wrap = false;
        } else if self.cursor.row + 1 < self.rows() {
            self.move_cursor(self.cursor.row + 1, self.cursor.col);
        } else {
            self.pending_wrap = false;
        }
    }

    fn reverse_index(&mut self) {
        if self.cursor.row == self.scroll_top {
            self.scroll_region_down(self.scroll_top, 1);
            self.pending_wrap = false;
        } else if self.cursor.row > 0 {
            self.move_cursor(self.cursor.row - 1, self.cursor.col);
        } else {
            self.pending_wrap = false;
        }
    }

    /// The row that addressing counts from: the top of the region with DECOM, else 0.
    fn origin_row(&self) -> usize {
        if self.origin_mode { self.scroll_top } else { 0 }
    }

    /// The row an absolute address (`CUP`, `HVP`, `VPA`) goes to. With DECOM it is
    /// relative to the region and cannot leave it.
    fn addressed_row(&self, row: usize) -> usize {
        let row = self.origin_row() + row;
        if self.origin_mode {
            row.min(self.scroll_bottom)
        } else {
            row
        }
    }

    /// Where moving `n` rows up from `row` ends: the cursor does not cross the top
    /// margin when it starts on or below it.
    fn up_target(&self, row: usize, n: usize) -> usize {
        let floor = if row >= self.scroll_top {
            self.scroll_top
        } else {
            0
        };
        row.saturating_sub(n).max(floor)
    }

    /// Where moving `n` rows down from `row` ends: the cursor does not cross the bottom
    /// margin when it starts on or above it.
    fn down_target(&self, row: usize, n: usize) -> usize {
        let ceiling = if row <= self.scroll_bottom {
            self.scroll_bottom
        } else {
            self.rows() - 1
        };
        (row + n).min(ceiling)
    }

    /// DECSTBM: `CSI top ; bottom r`, counted from 1. A region of fewer than two rows is
    /// ignored; a valid one sends the cursor to the origin.
    fn set_scroll_region(&mut self, params: &Params) {
        let rows = self.rows();
        let top = param(params, 0, 1);
        let bottom = param(params, 1, rows).min(rows);
        if top >= bottom {
            return;
        }
        self.scroll_top = top - 1;
        self.scroll_bottom = bottom - 1;
        let row = self.origin_row();
        self.move_cursor(row, 0);
    }

    /// DECSC: saves the cursor, the pen and the modes that go with them.
    fn save_cursor(&mut self) {
        self.saved = SavedCursor {
            cursor: self.cursor,
            pen: self.pen,
            pending_wrap: self.pending_wrap,
            origin_mode: self.origin_mode,
            charsets: self.charsets,
        };
    }

    /// DECRC: restores what [`Self::save_cursor`] saved, or the defaults if nothing was.
    fn restore_cursor(&mut self) {
        let saved = self.saved;
        self.origin_mode = saved.origin_mode;
        self.charsets = saved.charsets;
        // The hyperlink is not part of what is saved: it goes on.
        self.pen = Style {
            link: self.pen.link,
            ..saved.pen
        };
        self.pen_index = None;
        self.move_cursor(saved.cursor.row, saved.cursor.col);
        // The wrap is only pending on the last column, which a resize may have moved.
        self.pending_wrap = saved.pending_wrap && self.cursor.col + 1 == self.cols();
    }

    /// The column of the next tab stop after `col`, or the last column when there is none.
    fn next_tab_stop(&self, col: usize) -> usize {
        (col + 1..self.cols())
            .find(|&candidate| self.tab_stops[candidate])
            .unwrap_or(self.cols() - 1)
    }

    /// The column of the previous tab stop before `col`, or the first column.
    fn previous_tab_stop(&self, col: usize) -> usize {
        (0..col)
            .rev()
            .find(|&candidate| self.tab_stops[candidate])
            .unwrap_or(0)
    }

    /// `HT` and `CHT`: forward `count` tab stops.
    fn tab_forward(&mut self, count: usize) {
        let mut col = self.cursor.col;
        for _ in 0..count {
            col = self.next_tab_stop(col);
        }
        self.move_cursor(self.cursor.row, col);
    }

    /// `CBT`: backward `count` tab stops.
    fn tab_backward(&mut self, count: usize) {
        let mut col = self.cursor.col;
        for _ in 0..count {
            col = self.previous_tab_stop(col);
        }
        self.move_cursor(self.cursor.row, col);
    }

    fn tab(&mut self) {
        self.tab_forward(1);
    }

    /// `TBC`: `0` clears the stop at the cursor, `3` clears them all; others do nothing.
    fn clear_tab_stops(&mut self, mode: usize) {
        match mode {
            0 => {
                let col = self.cursor.col;
                self.tab_stops[col] = false;
            }
            3 => self.tab_stops.fill(false),
            _ => {}
        }
    }

    fn reset(&mut self) {
        if let Some(inactive) = self.inactive.take() {
            // Back to the normal screen; the alternate one is dropped.
            self.grid = inactive.grid;
        }
        self.grid.clear(Cell::BLANK);
        self.clear_history();
        self.pen = Style::default();
        self.pen_index = Some(0);
        self.cursor = Cursor::default();
        self.saved = SavedCursor::default();
        self.scroll_top = 0;
        self.scroll_bottom = self.rows() - 1;
        self.auto_wrap = true;
        self.origin_mode = false;
        self.protect_new = false;
        self.allow_column_mode = false;
        self.tab_stops = default_tab_stops(self.cols());
        self.reverse_screen = false;
        self.synchronized = false;
        self.saved_modes.clear();
        self.charsets = Charsets::default();
        self.input_modes = InputModes::default();
        self.keyboard = KeyboardStack::default();
        self.title = None;
        self.icon_name = None;
        self.pending_wrap = false;
        self.cursor_visible = true;
        self.cursor_style = self.default_cursor_style;
        self.damage_all();
    }

    /// `ED` (`selective` false) and `DECSED` (`selective` true), which spares the
    /// protected cells.
    fn erase_in_display(&mut self, mode: usize, selective: bool) {
        // Erasing from or up to the cursor keeps the marks of the rows (a line editor
        // draws its prompt again so); the whole screen does not.
        let kept: Vec<(usize, u16)> = if mode < 2 {
            (0..self.rows())
                .map(|row| (row, self.row_marks(row)))
                .filter(|&(_, marks)| marks != 0)
                .collect()
        } else {
            Vec::new()
        };
        self.erase_display_cells(mode, selective);
        for (row, marks) in kept {
            self.restore_marks(row, marks);
        }
    }

    fn erase_display_cells(&mut self, mode: usize, selective: bool) {
        let (row, col) = self.cursor();
        let blank = self.blank();
        match mode {
            0 => {
                erase(&mut self.grid.row_mut(row)[col..], blank, selective);
                for below in row + 1..self.rows() {
                    erase(self.grid.row_mut(below), blank, selective);
                }
                self.damage_from(row);
            }
            1 => {
                for above in 0..row {
                    erase(self.grid.row_mut(above), blank, selective);
                }
                erase(&mut self.grid.row_mut(row)[..=col], blank, selective);
                self.damaged[..=row].fill(true);
            }
            2 => {
                for any in 0..self.rows() {
                    erase(self.grid.row_mut(any), blank, selective);
                }
                self.damage_all();
            }
            3 => {
                self.clear_history();
                return;
            }
            _ => return,
        }
        // The erased range can cut a wide character at its edge; a selective erase can
        // also leave half of one in any row.
        let touched = match mode {
            0 => row..self.rows(),
            1 => 0..row + 1,
            _ => 0..self.rows(),
        };
        if selective {
            for row in touched {
                self.fix_wide(row);
            }
        } else if mode < 2 {
            self.fix_wide(row);
        }
    }

    /// `EL` (`selective` false) and `DECSEL` (`selective` true).
    fn erase_in_line(&mut self, mode: usize, selective: bool) {
        let (row, col) = self.cursor();
        let marks = self.row_marks(row);
        let blank = self.blank();
        match mode {
            0 => erase(&mut self.grid.row_mut(row)[col..], blank, selective),
            1 => erase(&mut self.grid.row_mut(row)[..=col], blank, selective),
            2 => erase(self.grid.row_mut(row), blank, selective),
            _ => return,
        }
        self.fix_wide(row);
        self.restore_marks(row, marks);
        self.damage_row(row);
    }

    fn insert_blanks(&mut self, count: usize) {
        let (row, col) = self.cursor();
        let marks = self.row_marks(row);
        let blank = self.blank();
        let cells = &mut self.grid.row_mut(row)[col..];
        let count = count.min(cells.len());
        cells.copy_within(..cells.len() - count, count);
        cells[..count].fill(blank);
        self.fix_wide(row);
        self.restore_marks(row, marks);
        self.damage_row(row);
    }

    fn delete_chars(&mut self, count: usize) {
        let (row, col) = self.cursor();
        let marks = self.row_marks(row);
        let blank = self.blank();
        let cells = &mut self.grid.row_mut(row)[col..];
        let count = count.min(cells.len());
        cells.copy_within(count.., 0);
        let len = cells.len();
        cells[len - count..].fill(blank);
        self.fix_wide(row);
        self.restore_marks(row, marks);
        self.damage_row(row);
    }

    fn erase_chars(&mut self, count: usize) {
        let (row, col) = self.cursor();
        let marks = self.row_marks(row);
        let blank = self.blank();
        let cells = &mut self.grid.row_mut(row)[col..];
        let count = count.min(cells.len());
        cells[..count].fill(blank);
        self.fix_wide(row);
        self.restore_marks(row, marks);
        self.damage_row(row);
    }

    /// Queues a reply for the shell, or drops it whole if it does not fit.
    /// The kitty keyboard protocol (H3.5): `CSI > flags u` pushes, `CSI < n u` pops,
    /// `CSI = flags ; mode u` sets and `CSI ? u` asks for the flags. Returns whether the
    /// sequence was one of them; `CSI u` alone is not, it restores the cursor.
    fn keyboard_protocol(&mut self, params: &Params, intermediates: &[u8]) -> bool {
        match intermediates {
            b">" => self.keyboard.push(raw(params, 0)),
            b"<" => self.keyboard.pop(param(params, 0, 1)),
            b"=" => self.keyboard.set(raw(params, 0), param(params, 1, 1)),
            b"?" => {
                let reply = format!("\x1b[?{}u", self.keyboard.flags());
                self.reply(reply.as_bytes());
            }
            _ => return false,
        }
        true
    }

    /// DECRQM (`CSI ? Ps $ p` and `CSI Ps $ p`): replies whether the mode is set (`1`),
    /// reset (`2`) or not known (`0`).
    fn report_mode(&mut self, private: bool, mode: u16) {
        let (marker, state) = if private {
            ("?", self.private_mode_state(mode))
        } else {
            let state = match mode {
                20 => Some(self.input_modes.newline),
                _ => None,
            };
            ("", state)
        };
        let value = match state {
            Some(true) => 1,
            Some(false) => 2,
            None => 0,
        };
        let reply = format!("\x1b[{marker}{mode};{value}$y");
        self.reply(reply.as_bytes());
    }

    /// Whether a private mode is set, for DECRQM; `None` if it is not kept as a state.
    /// A mode added to [`Self::set_private_mode`] is added here too.
    fn private_mode_state(&self, mode: u16) -> Option<bool> {
        let modes = &self.input_modes;
        Some(match mode {
            1 => modes.cursor_keys,
            5 => self.reverse_screen,
            6 => self.origin_mode,
            7 => self.auto_wrap,
            25 => self.cursor_visible,
            40 => self.allow_column_mode,
            47 | 1047 | 1049 => self.inactive.is_some(),
            1000 => modes.mouse_level == MouseLevel::Click,
            1002 => modes.mouse_level == MouseLevel::Drag,
            1003 => modes.mouse_level == MouseLevel::Motion,
            1004 => modes.focus_reporting,
            1006 => modes.mouse_format == MouseFormat::Sgr,
            1007 => modes.alternate_scroll,
            2004 => modes.bracketed_paste,
            2026 => self.synchronized,
            _ => return None,
        })
    }

    fn reply(&mut self, bytes: &[u8]) {
        if self.replies.len() + bytes.len() <= REPLY_LIMIT {
            self.replies.extend_from_slice(bytes);
        } else {
            tracing::debug!("reply queue full, dropping a reply");
        }
    }

    /// DECALN: fills the screen with `E` in the default style, makes the scrolling region
    /// the whole screen and homes the cursor. It is how the alignment of a screen is tested.
    fn screen_alignment(&mut self) {
        let cell = Cell {
            ch: 'E',
            ..Cell::BLANK
        };
        for row in 0..self.rows() {
            self.grid.row_mut(row).fill(cell);
        }
        self.scroll_top = 0;
        self.scroll_bottom = self.rows() - 1;
        self.origin_mode = false;
        self.move_cursor(0, 0);
        self.damage_all();
    }

    /// `CSI Ps n`: device status reports.
    fn report_status(&mut self, which: usize) {
        match which {
            5 => self.reply(b"\x1b[0n"),
            6 => {
                // With DECOM the row is relative to the top of the region.
                let row = self.cursor.row + 1 - self.origin_row();
                let reply = format!("\x1b[{};{}R", row, self.cursor.col + 1);
                self.reply(reply.as_bytes());
            }
            _ => {}
        }
    }

    /// `CSI Ps t`: only the size reports are answered; no window is ever moved or resized.
    fn report_size(&mut self, which: usize) {
        let (rows, cols) = (self.rows(), self.cols());
        let reply = match (which, self.cell_pixels) {
            (18, _) => format!("\x1b[8;{rows};{cols}t"),
            (19, _) => format!("\x1b[9;{rows};{cols}t"),
            (14, Some((width, height))) => {
                format!("\x1b[4;{};{}t", rows as u32 * height, cols as u32 * width)
            }
            (16, Some((width, height))) => format!("\x1b[6;{height};{width}t"),
            _ => return,
        };
        self.reply(reply.as_bytes());
    }

    /// Puts the scrolling region, DECOM and the pending wrap back to their defaults, as
    /// happens on every change of screen.
    fn reset_screen_modes(&mut self) {
        self.scroll_top = 0;
        self.scroll_bottom = self.rows() - 1;
        self.origin_mode = false;
        self.pending_wrap = false;
    }

    /// Switches to a blank alternate screen, optionally saving the cursor of the normal
    /// one first (`?1049`). Ignored when it is already active.
    fn enter_alternate(&mut self, save_cursor: bool) {
        if self.inactive.is_some() {
            return;
        }
        if save_cursor {
            self.save_cursor();
        }
        let alternate = Grid::new(self.rows(), self.cols());
        self.inactive = Some(Inactive {
            grid: std::mem::replace(&mut self.grid, alternate),
            // The alternate screen starts with its own, default, saved cursor.
            saved: std::mem::take(&mut self.saved),
            // Each screen has its own keyboard flags; the alternate one starts without.
            keyboard: std::mem::take(&mut self.keyboard),
        });
        self.reset_screen_modes();
        // The alternate screen has no history to look at: the view goes back to the live
        // screen, and the history is as it was when the program leaves.
        self.display_offset = 0;
        self.history.release_cache();
        self.selection = None;
        self.forget_search_match();
        self.damage_all();
    }

    /// Drops the alternate screen and goes back to the normal one, optionally restoring
    /// its saved cursor (`?1049`). Ignored when the normal screen is already active.
    fn leave_alternate(&mut self, restore_cursor: bool) {
        let Some(inactive) = self.inactive.take() else {
            return;
        };
        // Assigning drops the alternate grid, which frees its memory.
        self.grid = inactive.grid;
        self.saved = inactive.saved;
        self.keyboard = inactive.keyboard;
        self.selection = None;
        self.forget_search_match();
        self.reset_screen_modes();
        if restore_cursor {
            self.restore_cursor();
        }
        self.damage_all();
    }

    /// `IL`: inserts blank lines at the cursor, inside the region, and goes to column 0.
    fn insert_lines(&mut self, count: usize) {
        let row = self.cursor.row;
        if row < self.scroll_top || row > self.scroll_bottom {
            return;
        }
        self.scroll_region_down(row, count);
        self.move_cursor(row, 0);
    }

    /// `DL`: deletes lines at the cursor, inside the region, and goes to column 0.
    fn delete_lines(&mut self, count: usize) {
        let row = self.cursor.row;
        if row < self.scroll_top || row > self.scroll_bottom {
            return;
        }
        self.scroll_region_up(row, count);
        self.move_cursor(row, 0);
    }

    /// Applies an SGR sequence (`CSI … m`) to the pen.
    ///
    /// Extended colors accept both the semicolon form (`38;2;r;g;b`, `38;5;n`) and the
    /// colon form (`38:2::r:g:b`, `38:2:r:g:b`, `38:5:n`). Unknown codes are ignored.
    fn select_graphic_rendition(&mut self, params: &Params) {
        let before = self.pen;
        let mut iter = params.iter();
        // A reset of the attributes keeps the hyperlink, which is not one (OSC 8).
        let link = self.pen.link;
        if params.is_empty() {
            self.pen = Style {
                link,
                ..Style::default()
            };
        }
        while let Some(values) = iter.next() {
            let code = values.first().copied().unwrap_or(0);
            let pen = &mut self.pen;
            match code {
                0 => {
                    *pen = Style {
                        link,
                        ..Style::default()
                    };
                }
                1 => pen.attrs.set(Attrs::BOLD, true),
                2 => pen.attrs.set(Attrs::DIM, true),
                3 => pen.attrs.set(Attrs::ITALIC, true),
                4 => {
                    pen.underline = match values.get(1) {
                        None | Some(1) => Underline::Single,
                        Some(0) => Underline::None,
                        Some(2) => Underline::Double,
                        Some(3) => Underline::Curly,
                        Some(4) => Underline::Dotted,
                        Some(5) => Underline::Dashed,
                        Some(_) => pen.underline,
                    }
                }
                5 | 6 => pen.attrs.set(Attrs::BLINK, true),
                7 => pen.attrs.set(Attrs::INVERSE, true),
                8 => pen.attrs.set(Attrs::HIDDEN, true),
                9 => pen.attrs.set(Attrs::STRIKETHROUGH, true),
                21 => pen.underline = Underline::Double,
                22 => {
                    pen.attrs.set(Attrs::BOLD, false);
                    pen.attrs.set(Attrs::DIM, false);
                }
                23 => pen.attrs.set(Attrs::ITALIC, false),
                24 => pen.underline = Underline::None,
                25 => pen.attrs.set(Attrs::BLINK, false),
                27 => pen.attrs.set(Attrs::INVERSE, false),
                28 => pen.attrs.set(Attrs::HIDDEN, false),
                29 => pen.attrs.set(Attrs::STRIKETHROUGH, false),
                30..=37 => pen.fg = Color::Indexed((code - 30) as u8),
                39 => pen.fg = Color::Default,
                40..=47 => pen.bg = Color::Indexed((code - 40) as u8),
                49 => pen.bg = Color::Default,
                59 => pen.underline_color = Color::Default,
                90..=97 => pen.fg = Color::Indexed((code - 90 + 8) as u8),
                100..=107 => pen.bg = Color::Indexed((code - 100 + 8) as u8),
                38 | 48 | 58 => {
                    let color = if values.len() > 1 {
                        extended_color(&values[1..])
                    } else {
                        extended_color_from_params(&mut iter)
                    };
                    if let Some(color) = color {
                        match code {
                            38 => self.pen.fg = color,
                            48 => self.pen.bg = color,
                            _ => self.pen.underline_color = color,
                        }
                    }
                }
                _ => {}
            }
        }
        if self.pen != before {
            self.pen_index = None;
        }
    }

    /// The last level set wins; turning one off only matters if it is the active one.
    fn set_mouse_level(&mut self, level: MouseLevel, enable: bool) {
        if enable {
            self.input_modes.mouse_level = level;
        } else if self.input_modes.mouse_level == level {
            self.input_modes.mouse_level = MouseLevel::None;
        }
    }

    /// `CSI Pm h` and `l`: only LNM (20) is supported; the other ANSI modes are ignored.
    fn set_ansi_mode(&mut self, params: &Params, enable: bool) {
        for mode in params.iter().filter_map(|param| param.first()) {
            if *mode == 20 {
                self.input_modes.newline = enable;
            } else {
                unsupported::log(&Seq::Mode {
                    private: false,
                    mode: *mode,
                    enable,
                });
            }
        }
    }

    fn set_private_mode(&mut self, params: &Params, enable: bool) {
        for &mode in params.iter().filter_map(|param| param.first()) {
            self.set_one_private_mode(mode, enable);
        }
    }

    /// XTSAVE (`CSI ? Pm s`): keeps the state of each mode that DECRQM reports, to be put
    /// back by XTRESTORE. Saving a mode again replaces what was kept.
    fn save_private_modes(&mut self, params: &Params) {
        for &mode in params.iter().filter_map(|param| param.first()) {
            let Some(state) = self.private_mode_state(mode) else {
                unsupported::log(&Seq::Mode {
                    private: true,
                    mode,
                    enable: true,
                });
                continue;
            };
            match self
                .saved_modes
                .iter_mut()
                .find(|(saved, _)| *saved == mode)
            {
                Some(saved) => saved.1 = state,
                None => self.saved_modes.push((mode, state)),
            }
        }
    }

    /// XTRESTORE (`CSI ? Pm r`): sets each mode back to the state XTSAVE kept. A mode that
    /// was never saved is left as it is.
    fn restore_private_modes(&mut self, params: &Params) {
        for &mode in params.iter().filter_map(|param| param.first()) {
            let saved = self.saved_modes.iter().find(|(saved, _)| *saved == mode);
            if let Some(&(_, state)) = saved
                && self.private_mode_state(mode) != Some(state)
            {
                self.set_one_private_mode(mode, state);
            }
        }
    }

    fn set_one_private_mode(&mut self, mode: u16, enable: bool) {
        match mode {
            6 => {
                self.origin_mode = enable;
                let row = self.origin_row();
                self.move_cursor(row, 0);
            }
            7 => {
                self.auto_wrap = enable;
                if !enable {
                    self.pending_wrap = false;
                }
            }
            // DECCOLM: 132 or 80 columns, and a clear screen. The window does not
            // change, so the grid is drawn clipped or with room to spare until the
            // window is resized. Only once the program allowed it with `?40`.
            3 if self.allow_column_mode => {
                self.resize(self.rows(), if enable { 132 } else { 80 });
                self.grid.clear(Cell::BLANK);
                self.scroll_top = 0;
                self.scroll_bottom = self.rows() - 1;
                self.origin_mode = false;
                self.move_cursor(0, 0);
                self.damage_all();
            }
            5 if enable != self.reverse_screen => {
                self.reverse_screen = enable;
                self.damage_all();
            }
            40 => self.allow_column_mode = enable,
            1 => self.input_modes.cursor_keys = enable,
            1000 => self.set_mouse_level(MouseLevel::Click, enable),
            1002 => self.set_mouse_level(MouseLevel::Drag, enable),
            1003 => self.set_mouse_level(MouseLevel::Motion, enable),
            1004 => self.input_modes.focus_reporting = enable,
            2004 => self.input_modes.bracketed_paste = enable,
            1006 => {
                self.input_modes.mouse_format = if enable {
                    MouseFormat::Sgr
                } else {
                    MouseFormat::Normal
                }
            }
            1007 => self.input_modes.alternate_scroll = enable,
            25 => {
                self.cursor_visible = enable;
                self.damage_row(self.cursor.row);
            }
            47 | 1047 if enable => self.enter_alternate(false),
            47 | 1047 => self.leave_alternate(false),
            1048 if enable => self.save_cursor(),
            1048 => self.restore_cursor(),
            1049 if enable => self.enter_alternate(true),
            1049 => self.leave_alternate(true),
            2026 => self.synchronized = enable,
            // Without `?40`, `?3` is ignored on purpose; `?5` that changes nothing too.
            3 | 5 => {}
            _ => unsupported::log(&Seq::Mode {
                private: true,
                mode,
                enable,
            }),
        }
    }
}

/// Feeds bytes written by a program into a [`Terminal`].
///
/// It keeps the parser state between calls, so a sequence may be split across chunks.
#[derive(Default)]
pub struct Processor {
    parser: vte::Parser,
}

impl Processor {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn advance(&mut self, terminal: &mut Terminal, bytes: &[u8]) {
        self.parser.advance(terminal, bytes);
    }
}

/// Parses the part of an extended color after `38`, `48` or `58` in colon form:
/// `5:n`, `2:r:g:b` or `2:colorspace:r:g:b`.
fn extended_color(values: &[u16]) -> Option<Color> {
    match values {
        [5, n, ..] => Some(Color::Indexed(clamp(*n))),
        [2, r, g, b] | [2, _, r, g, b, ..] => Some(Color::Rgb(clamp(*r), clamp(*g), clamp(*b))),
        _ => None,
    }
}

/// Parses an extended color written with semicolons, consuming its parameters:
/// `5;n` or `2;r;g;b`.
fn extended_color_from_params(iter: &mut vte::ParamsIter<'_>) -> Option<Color> {
    let mut next = || iter.next().and_then(|values| values.first().copied());
    match next()? {
        5 => Some(Color::Indexed(clamp(next()?))),
        2 => {
            let (r, g, b) = (next()?, next()?, next()?);
            Some(Color::Rgb(clamp(r), clamp(g), clamp(b)))
        }
        _ => None,
    }
}

fn clamp(value: u16) -> u8 {
    value.min(255) as u8
}

/// Blanks `cells`. A selective erase keeps the protected ones.
fn erase(cells: &mut [Cell], blank: Cell, selective: bool) {
    if selective {
        for cell in cells
            .iter_mut()
            .filter(|cell| cell.flags & Cell::PROTECTED == 0)
        {
            *cell = blank;
        }
    } else {
        cells.fill(blank);
    }
}

/// The first value of the `index`-th parameter, or `default` when it is missing or zero.
/// The default tab stops: every eight columns.
fn default_tab_stops(cols: usize) -> Vec<bool> {
    (0..cols).map(|col| col % TAB_WIDTH == 0).collect()
}

fn param(params: &Params, index: usize, default: usize) -> usize {
    params
        .iter()
        .nth(index)
        .and_then(|values| values.first())
        .map_or(default, |&value| match value {
            0 => default,
            value => usize::from(value),
        })
}

/// Like [`param`] but a zero is kept, for the erase modes where `0` is meaningful.
/// The parameter at `index` as it came, `0` when it is missing. Unlike [`param`], `0` is
/// not replaced by a default.
fn raw(params: &Params, index: usize) -> u16 {
    params
        .iter()
        .nth(index)
        .and_then(|values| values.first())
        .copied()
        .unwrap_or(0)
}

fn mode(params: &Params) -> usize {
    params
        .iter()
        .next()
        .and_then(|values| values.first())
        .map_or(0, |&value| usize::from(value))
}

impl Perform for Terminal {
    fn print(&mut self, c: char) {
        if self.pending_wrap {
            self.mark_wrapped(self.cursor.row, 0);
            self.move_cursor(self.cursor.row, 0);
            self.line_feed();
        }
        let ch = match self.charsets.active() {
            Charset::Ascii => c,
            Charset::DecGraphics => dec_graphics(c),
        };
        let wide = UnicodeWidthChar::width(ch) == Some(2);
        if wide && self.cursor.col + 1 >= self.cols() {
            // A wide character does not fit in the last column. With DECAWM the column is
            // left blank and the character goes to the next line; without it, or in a
            // screen one column wide, it is dropped.
            if !self.auto_wrap || self.cols() < 2 {
                return;
            }
            let Cursor { row, col } = self.cursor;
            self.clear_wide_at(row, col);
            let blank = self.blank();
            self.grid.set(row, col, blank);
            self.damage_row(row);
            self.mark_wrapped(row, Cell::WRAP_PAD);
            self.move_cursor(row, 0);
            self.line_feed();
        }
        let style = self.pen_style();
        let Cursor { row, col } = self.cursor;
        let protected = if self.protect_new { Cell::PROTECTED } else { 0 };
        // Writing over the first cell keeps the marks of the row.
        let marks = self.row_marks(row);
        self.clear_wide_at(row, col);
        if wide {
            self.clear_wide_at(row, col + 1);
            self.grid.set(
                row,
                col,
                Cell {
                    ch,
                    style,
                    flags: protected | Cell::WIDE,
                },
            );
            self.grid.set(
                row,
                col + 1,
                Cell {
                    ch: ' ',
                    style,
                    flags: protected | Cell::SPACER,
                },
            );
        } else {
            self.grid.set(
                row,
                col,
                Cell {
                    ch,
                    style,
                    flags: protected,
                },
            );
        }
        self.restore_marks(row, marks);
        self.damage_row(row);
        let end = col + if wide { 2 } else { 1 };
        if end == self.cols() {
            // Without DECAWM the cursor stays on the last column and the next character
            // overwrites this one.
            self.cursor.col = end - 1;
            self.pending_wrap = self.auto_wrap;
        } else {
            self.cursor.col = end;
        }
    }

    fn execute(&mut self, byte: u8) {
        match byte {
            0x08 => self.move_cursor(self.cursor.row, self.cursor.col.saturating_sub(1)),
            0x09 => self.tab(),
            0x0e => self.charsets.shifted = true,
            0x0f => self.charsets.shifted = false,
            0x0a..=0x0c => {
                self.line_feed();
                if self.input_modes.newline {
                    self.move_cursor(self.cursor.row, 0);
                }
            }
            0x0d => self.move_cursor(self.cursor.row, 0),
            _ => {}
        }
    }

    fn csi_dispatch(&mut self, params: &Params, intermediates: &[u8], ignore: bool, action: char) {
        let unsupported = || {
            unsupported::log(&Seq::Csi {
                params,
                intermediates,
                action,
            });
        };
        if ignore {
            unsupported();
            return;
        }
        if action == 'u' && self.keyboard_protocol(params, intermediates) {
            return;
        }
        // DECRQM: whether a mode is set.
        if action == 'p' && matches!(intermediates, b"?$" | b"$") && params.len() <= 1 {
            self.report_mode(intermediates == b"?$", raw(params, 0));
            return;
        }
        if intermediates == b"?" {
            match action {
                'h' => self.set_private_mode(params, true),
                'l' => self.set_private_mode(params, false),
                'J' => self.erase_in_display(mode(params), true),
                'K' => self.erase_in_line(mode(params), true),
                's' => self.save_private_modes(params),
                'r' => self.restore_private_modes(params),
                _ => unsupported(),
            }
            return;
        }
        if intermediates == b" " {
            // DECSCUSR: a missing parameter means 0, and an unknown value is ignored.
            if action == 'q'
                && let Some(style) = CursorStyle::from_decscusr(mode(params) as u16)
            {
                // 0 asks for the terminal's own default, which the configuration sets.
                let style = if mode(params) == 0 {
                    self.default_cursor_style
                } else {
                    style
                };
                if style != self.cursor_style {
                    self.cursor_style = style;
                    self.damage_row(self.cursor.row);
                }
            } else {
                unsupported();
            }
            return;
        }
        if intermediates == b">" {
            // Secondary device attributes and the version of the terminal.
            if params.len() <= 1 && mode(params) == 0 {
                match action {
                    'c' => self.reply(b"\x1b[>1;10;0c"),
                    'q' => {
                        let version = format!("\x1bP>|Bamboo {}\x1b\\", env!("CARGO_PKG_VERSION"));
                        self.reply(version.as_bytes());
                    }
                    _ => unsupported(),
                }
            } else {
                unsupported();
            }
            return;
        }
        if intermediates == b"\"" {
            // DECSCA: 1 protects what is written next, 0 and 2 do not. Others are ignored.
            if action == 'q' {
                match mode(params) {
                    1 => self.protect_new = true,
                    0 | 2 => self.protect_new = false,
                    _ => unsupported(),
                }
            } else {
                unsupported();
            }
            return;
        }
        if !intermediates.is_empty() {
            unsupported();
            return;
        }

        let (row, col) = self.cursor();
        let n = param(params, 0, 1);
        match action {
            'A' => self.move_cursor(self.up_target(row, n), col),
            'B' => self.move_cursor(self.down_target(row, n), col),
            'C' => self.move_cursor(row, col + n),
            'D' => self.move_cursor(row, col.saturating_sub(n)),
            'E' => self.move_cursor(self.down_target(row, n), 0),
            'F' => self.move_cursor(self.up_target(row, n), 0),
            'G' => self.move_cursor(row, n - 1),
            'h' => self.set_ansi_mode(params, true),
            'l' => self.set_ansi_mode(params, false),
            'I' => self.tab_forward(n),
            'Z' => self.tab_backward(n),
            'g' => self.clear_tab_stops(mode(params)),
            'H' | 'f' => self.move_cursor(self.addressed_row(n - 1), param(params, 1, 1) - 1),
            'd' => self.move_cursor(self.addressed_row(n - 1), col),
            'J' => self.erase_in_display(mode(params), false),
            'K' => self.erase_in_line(mode(params), false),
            '@' => self.insert_blanks(n),
            'P' => self.delete_chars(n),
            'X' => self.erase_chars(n),
            'L' => self.insert_lines(n),
            'M' => self.delete_lines(n),
            'S' => self.scroll_region_up(self.scroll_top, n),
            // `CSI T` with several parameters is xterm's mouse tracking, not a scroll.
            'T' if params.len() <= 1 => self.scroll_region_down(self.scroll_top, n),
            'r' => self.set_scroll_region(params),
            // Primary device attributes: a VT220 with color.
            'c' if params.len() <= 1 && mode(params) == 0 => self.reply(b"\x1b[?62;22c"),
            'n' if params.len() <= 1 => self.report_status(mode(params)),
            't' if params.len() == 1 => self.report_size(mode(params)),
            's' => self.save_cursor(),
            'u' => self.restore_cursor(),
            'm' => self.select_graphic_rendition(params),
            _ => unsupported(),
        }
    }

    fn osc_dispatch(&mut self, params: &[&[u8]], bell_terminated: bool) {
        if let [kind @ (b"0" | b"1" | b"2"), text @ ..] = params {
            let text = title_text(text);
            if *kind != b"1" {
                self.title.clone_from(&text);
            }
            if *kind != b"2" {
                self.icon_name = text;
            }
            return;
        }
        if let [b"133", kind, ..] = params {
            // Where a prompt and the output of a command start; the end of the prompt (B)
            // and of the command (D) are accepted and not used.
            match *kind {
                b"A" => self.mark_row(Cell::PROMPT),
                b"C" => self.mark_row(Cell::OUTPUT),
                _ => {}
            }
            return;
        }
        if let [b"8", link_params, uri @ ..] = params {
            self.set_hyperlink(link_params, uri);
            return;
        }
        if let [b"7", url @ ..] = params {
            // A malformed one leaves the directory as it was.
            if let Some(directory) = directory::parse(url) {
                self.current_directory = Some(directory);
            }
            return;
        }
        // Only the queries for the default colors are answered; setting them and every
        // other OSC are ignored.
        let [kind @ (b"10" | b"11"), b"?"] = params else {
            unsupported::log(&Seq::Osc { params });
            return;
        };
        let Some((foreground, background)) = self.default_colors else {
            return;
        };
        let (code, [r, g, b]) = match *kind {
            b"10" => (10, foreground),
            b"11" => (11, background),
            _ => return,
        };
        // Each 8-bit channel is reported as 16 bits by repeating it, and the reply ends
        // like the query did.
        let end = if bell_terminated { "\x07" } else { "\x1b\\" };
        let reply = format!("\x1b]{code};rgb:{r:02x}{r:02x}/{g:02x}{g:02x}/{b:02x}{b:02x}{end}");
        self.reply(reply.as_bytes());
    }

    fn esc_dispatch(&mut self, intermediates: &[u8], ignore: bool, byte: u8) {
        let unsupported = || {
            unsupported::log(&Seq::Esc {
                intermediates,
                byte,
            });
        };
        if ignore {
            unsupported();
            return;
        }
        if intermediates == b"#" {
            if byte == b'8' {
                self.screen_alignment();
            } else {
                unsupported();
            }
            return;
        }
        // `ESC ( x` designates G0 and `ESC ) x` G1: `0` is the DEC special graphics set and
        // `B` is ASCII. Any other set is not supported and leaves things as they are.
        if let [slot @ (b'(' | b')')] = intermediates {
            let charset = match byte {
                b'0' => Some(Charset::DecGraphics),
                b'B' => Some(Charset::Ascii),
                _ => None,
            };
            if let Some(charset) = charset {
                self.charsets.g[usize::from(*slot == b')')] = charset;
            } else {
                unsupported();
            }
            return;
        }
        if !intermediates.is_empty() {
            unsupported();
            return;
        }
        match byte {
            b'7' => self.save_cursor(),
            b'8' => self.restore_cursor(),
            b'D' => self.line_feed(),
            b'E' => {
                self.move_cursor(self.cursor.row, 0);
                self.line_feed();
            }
            b'M' => self.reverse_index(),
            b'H' => {
                let col = self.cursor.col;
                self.tab_stops[col] = true;
            }
            b'c' => self.reset(),
            b'=' => self.input_modes.keypad = true,
            b'>' => self.input_modes.keypad = false,
            // ST: the end of an OSC or a DCS, already dispatched.
            b'\\' => {}
            _ => unsupported(),
        }
    }

    fn hook(&mut self, params: &Params, intermediates: &[u8], _ignore: bool, action: char) {
        // No DCS is supported; its data is dropped by the parser.
        unsupported::log(&Seq::Dcs {
            params,
            intermediates,
            action,
        });
    }
}

/// The most characters a title keeps.
const TITLE_MAX_CHARS: usize = 256;

/// The title in the parameters after `OSC 0` or `OSC 2`: they were split at each `;`,
/// which is part of the text. Control characters are dropped and the text is cut at
/// [`TITLE_MAX_CHARS`]; an empty text clears the title.
fn title_text(parts: &[&[u8]]) -> Option<String> {
    let bytes = parts.join(&b';');
    let title: String = String::from_utf8_lossy(&bytes)
        .chars()
        .filter(|ch| !ch.is_control())
        .take(TITLE_MAX_CHARS)
        .collect();
    (!title.is_empty()).then_some(title)
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use vte::Parser;

    use super::*;
    use crate::CursorShape;

    fn term(input: &str) -> Terminal {
        let mut terminal = Terminal::new(24, 80);
        feed(&mut terminal, input);
        terminal
    }

    fn feed(terminal: &mut Terminal, input: &str) {
        Parser::new().advance(terminal, input.as_bytes());
    }

    fn text(terminal: &Terminal, row: usize) -> String {
        terminal.grid().row_text(row)
    }

    #[test]
    fn printing_writes_cells_and_moves_the_cursor() {
        let terminal = term("hola");
        assert_eq!(text(&terminal, 0), "hola");
        assert_eq!(terminal.cursor(), (0, 4));
    }

    #[test]
    fn unicode_characters_take_one_cell_each_unless_they_are_wide() {
        let terminal = term("áé€");
        assert_eq!(text(&terminal, 0), "áé€");
        assert_eq!(terminal.cursor(), (0, 3));
    }

    #[test]
    fn wrapping_is_deferred_until_the_next_character() {
        let mut terminal = term(&"x".repeat(80));
        assert_eq!(terminal.cursor(), (0, 79));
        feed(&mut terminal, "y");
        assert_eq!(terminal.cursor(), (1, 1));
        assert_eq!(text(&terminal, 1), "y");
    }

    #[test]
    fn an_explicit_move_cancels_the_pending_wrap() {
        let terminal = term(&format!("{}\x1b[Dz", "x".repeat(80)));
        assert_eq!(terminal.cursor(), (0, 79));
        assert_eq!(terminal.grid().cell(0, 78).ch, 'z');
        assert_eq!(terminal.grid().cell(0, 79).ch, 'x');
    }

    #[test]
    fn line_feed_keeps_the_column_and_carriage_return_resets_it() {
        let terminal = term("ab\ncd\r\nef");
        assert_eq!(text(&terminal, 0), "ab");
        assert_eq!(text(&terminal, 1), "  cd");
        assert_eq!(text(&terminal, 2), "ef");
    }

    #[test]
    fn line_feed_on_the_last_row_scrolls() {
        let mut terminal = Terminal::new(3, 10);
        feed(&mut terminal, "one\r\ntwo\r\nthree\r\nfour");
        assert_eq!(text(&terminal, 0), "two");
        assert_eq!(text(&terminal, 1), "three");
        assert_eq!(text(&terminal, 2), "four");
        assert_eq!(terminal.cursor(), (2, 4));
    }

    #[test]
    fn backspace_then_erase_removes_a_typed_character() {
        // What zsh sends when the user deletes a character.
        let terminal = term("abc\x08\x1b[K");
        assert_eq!(text(&terminal, 0), "ab");
        assert_eq!(terminal.cursor(), (0, 2));
    }

    #[test]
    fn tabs_stop_every_eight_columns() {
        let terminal = term("a\tb\t\tc");
        assert_eq!(terminal.grid().cell(0, 8).ch, 'b');
        assert_eq!(terminal.grid().cell(0, 24).ch, 'c');
    }

    #[test]
    fn tab_stops_at_the_last_column() {
        let terminal = term(&format!("{}\t", " ".repeat(78)));
        assert_eq!(terminal.cursor(), (0, 79));
    }

    #[test]
    fn cursor_movement_defaults_to_one_and_is_clamped() {
        let terminal = term("\x1b[5;10H");
        assert_eq!(terminal.cursor(), (4, 9));
        let terminal = term("\x1b[999;999H");
        assert_eq!(terminal.cursor(), (23, 79));
        let terminal = term("\x1b[H\x1b[B\x1b[C");
        assert_eq!(terminal.cursor(), (1, 1));
        let terminal = term("\x1b[10;10H\x1b[3A\x1b[2D");
        assert_eq!(terminal.cursor(), (6, 7));
        let terminal = term("\x1b[2;2H\x1b[99A\x1b[99D");
        assert_eq!(terminal.cursor(), (0, 0));
    }

    #[test]
    fn cursor_zero_parameter_means_one() {
        let terminal = term("\x1b[0;0H");
        assert_eq!(terminal.cursor(), (0, 0));
        let terminal = term("\x1b[5;5H\x1b[0C");
        assert_eq!(terminal.cursor(), (4, 5));
    }

    #[test]
    fn absolute_column_and_row() {
        let terminal = term("\x1b[7G\x1b[4d");
        assert_eq!(terminal.cursor(), (3, 6));
    }

    #[test]
    fn next_and_previous_line_reset_the_column() {
        let terminal = term("\x1b[5;5H\x1b[2E");
        assert_eq!(terminal.cursor(), (6, 0));
        let terminal = term("\x1b[5;5H\x1b[2F");
        assert_eq!(terminal.cursor(), (2, 0));
    }

    #[test]
    fn erase_in_line_modes() {
        let terminal = term("abcdef\x1b[3G\x1b[K");
        assert_eq!(text(&terminal, 0), "ab");
        let terminal = term("abcdef\x1b[3G\x1b[1K");
        assert_eq!(text(&terminal, 0), "   def");
        let terminal = term("abcdef\x1b[3G\x1b[2K");
        assert_eq!(text(&terminal, 0), "");
    }

    #[test]
    fn erase_in_display_modes() {
        let rows = "aaa\r\nbbb\r\nccc";
        let terminal = term(&format!("{rows}\x1b[2;2H\x1b[J"));
        assert_eq!(
            (text(&terminal, 0), text(&terminal, 1), text(&terminal, 2)),
            ("aaa".into(), "b".into(), "".into())
        );
        let terminal = term(&format!("{rows}\x1b[2;2H\x1b[1J"));
        assert_eq!(
            (text(&terminal, 0), text(&terminal, 1), text(&terminal, 2)),
            ("".into(), "  b".into(), "ccc".into())
        );
        let terminal = term(&format!("{rows}\x1b[2J"));
        assert!((0..3).all(|row| text(&terminal, row).is_empty()));
        // Erasing the display does not move the cursor.
        assert_eq!(terminal.cursor(), (2, 3));
    }

    #[test]
    fn clearing_the_scrollback_leaves_the_screen_alone() {
        let terminal = term("abc\x1b[3J");
        assert_eq!(text(&terminal, 0), "abc");
    }

    #[test]
    fn insert_delete_and_erase_characters() {
        let terminal = term("abcdef\x1b[3G\x1b[2@");
        assert_eq!(text(&terminal, 0), "ab  cdef");
        let terminal = term("abcdef\x1b[3G\x1b[2P");
        assert_eq!(text(&terminal, 0), "abef");
        let terminal = term("abcdef\x1b[3G\x1b[2X");
        assert_eq!(text(&terminal, 0), "ab  ef");
    }

    #[test]
    fn inserting_characters_pushes_the_end_of_the_line_off() {
        let terminal = term(&format!("{}\x1b[1G\x1b[5@", "x".repeat(80)));
        assert_eq!(terminal.grid().cell(0, 79).ch, 'x');
        assert_eq!(terminal.grid().cell(0, 4).ch, ' ');
        assert_eq!(terminal.grid().cell(0, 5).ch, 'x');
    }

    #[test]
    fn character_edits_with_huge_counts_do_not_panic() {
        let terminal = term("abc\x1b[1G\x1b[9999@\x1b[9999P\x1b[9999X");
        assert_eq!(text(&terminal, 0), "");
    }

    #[test]
    fn insert_and_delete_lines() {
        let mut terminal = Terminal::new(4, 10);
        feed(&mut terminal, "a\r\nb\r\nc\r\nd\x1b[2;1H\x1b[L");
        assert_eq!(
            (0..4).map(|row| text(&terminal, row)).collect::<Vec<_>>(),
            ["a", "", "b", "c"]
        );
        feed(&mut terminal, "\x1b[M");
        assert_eq!(
            (0..4).map(|row| text(&terminal, row)).collect::<Vec<_>>(),
            ["a", "b", "c", ""]
        );
    }

    #[test]
    fn save_and_restore_the_cursor() {
        let terminal = term("\x1b[3;4H\x1b7\x1b[10;10H\x1b8");
        assert_eq!(terminal.cursor(), (2, 3));
        let terminal = term("\x1b[3;4H\x1b[s\x1b[10;10H\x1b[u");
        assert_eq!(terminal.cursor(), (2, 3));
    }

    #[test]
    fn index_next_line_and_reverse_index() {
        let terminal = term("ab\x1bDcd");
        assert_eq!(text(&terminal, 1), "  cd");
        let terminal = term("ab\x1bEcd");
        assert_eq!(text(&terminal, 1), "cd");
        let mut terminal = Terminal::new(3, 10);
        feed(&mut terminal, "a\r\nb\x1b[H\x1bM");
        assert_eq!(text(&terminal, 0), "");
        assert_eq!(text(&terminal, 1), "a");
        assert_eq!(text(&terminal, 2), "b");
    }

    #[test]
    fn osc_0_and_2_set_the_title_ended_by_bel_or_st() {
        let mut terminal = Terminal::new(24, 80);
        assert_eq!(terminal.title(), None);
        feed(&mut terminal, "\x1b]0;vim main.rs\x07");
        assert_eq!(terminal.title(), Some("vim main.rs"));
        feed(&mut terminal, "\x1b]2;user@host: ~/dev\x1b\\");
        assert_eq!(terminal.title(), Some("user@host: ~/dev"));
        assert!(terminal.take_replies().is_empty());
        assert_eq!(
            text(&terminal, 0),
            "",
            "the title is not written on the screen"
        );
    }

    #[test]
    fn the_semicolons_of_a_title_are_part_of_it() {
        let terminal = term("\x1b]2;a;b;;c\x07");
        assert_eq!(terminal.title(), Some("a;b;;c"));
    }

    #[test]
    fn an_empty_title_clears_it() {
        let mut terminal = term("\x1b]2;gone\x07");
        feed(&mut terminal, "\x1b]2;\x07");
        assert_eq!(terminal.title(), None);
        feed(&mut terminal, "\x1b]0;x\x07\x1b]0\x07");
        assert_eq!(terminal.title(), None, "no text at all clears it too");
        assert_eq!(terminal.icon_name(), None);
    }

    #[test]
    fn osc_1_names_the_icon_osc_2_the_window_and_osc_0_both() {
        let mut terminal = term("\x1b]2;user@host: ~/dev\x07\x1b]1;~/dev\x07");
        assert_eq!(terminal.title(), Some("user@host: ~/dev"));
        assert_eq!(terminal.icon_name(), Some("~/dev"));
        assert_eq!(
            terminal.tab_title(),
            Some("user@host: ~/dev"),
            "the title first"
        );
        feed(&mut terminal, "\x1b]0;vim\x07");
        assert_eq!(
            (terminal.title(), terminal.icon_name()),
            (Some("vim"), Some("vim"))
        );
        feed(&mut terminal, "\x1b]2;\x07");
        assert_eq!(terminal.title(), None);
        assert_eq!(
            terminal.tab_title(),
            Some("vim"),
            "without it, the icon name"
        );
    }

    #[test]
    fn a_title_drops_control_characters_keeps_utf8_and_is_cut() {
        let mut terminal = Terminal::new(24, 80);
        Parser::new().advance(&mut terminal, b"\x1b]2;a\x7fb\xc3\xa9\xff\x07");
        assert_eq!(terminal.title(), Some("ab\u{e9}\u{fffd}"));
        feed(&mut terminal, &format!("\x1b]2;{}\x07", "x".repeat(1000)));
        assert_eq!(
            terminal.title().map(|title| title.chars().count()),
            Some(256)
        );
    }

    #[test]
    fn a_full_reset_clears_the_title() {
        let terminal = term("\x1b]0;gone\x07\x1bc");
        assert_eq!(terminal.title(), None);
        assert_eq!(terminal.icon_name(), None);
    }

    #[test]
    fn full_reset_clears_everything() {
        let terminal = term("abc\x1b[?25l\x1bc");
        assert_eq!(text(&terminal, 0), "");
        assert_eq!(terminal.cursor(), (0, 0));
        assert!(terminal.cursor_visible());
    }

    #[test]
    fn cursor_visibility_follows_the_private_mode() {
        let mut terminal = term("\x1b[?25l");
        assert!(!terminal.cursor_visible());
        feed(&mut terminal, "\x1b[?25h");
        assert!(terminal.cursor_visible());
    }

    #[test]
    fn unsupported_sequences_are_ignored_without_breaking_the_stream() {
        let terminal = term(concat!(
            "a\x1b[1;31m",               // SGR
            "b\x1b]0;a title\x07",       // OSC terminated by BEL
            "c\x1b]7;file:///tmp\x1b\\", // OSC terminated by ST
            "d\x1b[?2004h",              // bracketed paste
            "e\x1b(B",                   // charset
            "f\x1b[?1004h",              // focus reporting
            "g\x1b[?u",                  // kitty keyboard query
            "h\x07",                     // bell
        ));
        assert_eq!(text(&terminal, 0), "abcdefgh");
        assert_eq!(terminal.cursor(), (0, 8));
    }

    #[test]
    fn a_zsh_prompt_and_command_round_trip() {
        let mut terminal = Terminal::new(24, 80);
        let mut parser = Parser::new();
        let mut send = |terminal: &mut Terminal, bytes: &str| {
            parser.advance(terminal, bytes.as_bytes());
        };
        // Prompt, then the shell echoes the typed command, a deleted character and Enter.
        send(
            &mut terminal,
            "\x1b[1m\x1b[7m%\x1b[27m\x1b[1m\x1b[0m   \r \r~ % ",
        );
        send(&mut terminal, "lss");
        send(&mut terminal, "\x08\x1b[K");
        assert_eq!(text(&terminal, 0), "~ % ls");
        send(&mut terminal, "\r\nREADME  src\r\n~ % ");
        assert_eq!(text(&terminal, 1), "README  src");
        assert_eq!(text(&terminal, 2), "~ %");
        assert_eq!(terminal.cursor(), (2, 4));
    }

    #[test]
    fn partial_escape_sequences_across_calls_are_handled() {
        let mut terminal = Terminal::new(24, 80);
        let mut processor = Processor::new();
        processor.advance(&mut terminal, b"ab\x1b[");
        processor.advance(&mut terminal, b"2");
        processor.advance(&mut terminal, b"Dc");
        // Cursor back two columns, then `c` overwrites the `a`.
        assert_eq!(text(&terminal, 0), "cb");
    }

    #[test]
    fn new_terminal_starts_fully_damaged() {
        let terminal = Terminal::new(4, 10);
        assert_eq!(terminal.damaged_rows().collect::<Vec<_>>(), [0, 1, 2, 3]);
    }

    #[test]
    fn writing_damages_only_its_row() {
        let mut terminal = Terminal::new(4, 10);
        terminal.clear_damage();
        feed(&mut terminal, "\x1b[3;1Hx");
        terminal.clear_damage();
        feed(&mut terminal, "yz");
        assert_eq!(terminal.damaged_rows().collect::<Vec<_>>(), [2]);
    }

    #[test]
    fn moving_the_cursor_damages_the_old_and_new_rows() {
        let mut terminal = Terminal::new(6, 10);
        terminal.clear_damage();
        feed(&mut terminal, "\x1b[5;1H");
        assert_eq!(terminal.damaged_rows().collect::<Vec<_>>(), [0, 4]);
    }

    #[test]
    fn scrolling_damages_everything() {
        let mut terminal = Terminal::new(3, 10);
        feed(&mut terminal, "a\r\nb\r\nc");
        terminal.clear_damage();
        feed(&mut terminal, "\r\nd");
        assert_eq!(terminal.damaged_rows().count(), 3);
    }

    #[test]
    fn hiding_the_cursor_damages_its_row() {
        let mut terminal = Terminal::new(4, 10);
        feed(&mut terminal, "\x1b[2;1H");
        terminal.clear_damage();
        feed(&mut terminal, "\x1b[?25l");
        assert_eq!(terminal.damaged_rows().collect::<Vec<_>>(), [1]);
    }

    #[test]
    fn growing_keeps_the_content_and_the_cursor() {
        let mut terminal = term("one\r\ntwo");
        terminal.resize(6, 12);
        assert_eq!((terminal.rows(), terminal.cols()), (6, 12));
        assert_eq!(terminal.grid().row_text(0), "one");
        assert_eq!(terminal.grid().row_text(1), "two");
        assert_eq!(terminal.cursor(), (1, 3));
    }

    #[test]
    fn shrinking_rows_drops_the_top_to_keep_the_cursor_visible() {
        let mut terminal = Terminal::new(5, 10);
        feed(&mut terminal, "a\r\nb\r\nc\r\nd\r\ne");
        terminal.resize(3, 10);
        assert_eq!(terminal.grid().row_text(0), "c");
        assert_eq!(terminal.grid().row_text(2), "e");
        assert_eq!(terminal.cursor(), (2, 1));
    }

    #[test]
    fn shrinking_rows_keeps_the_top_when_the_cursor_is_there() {
        let mut terminal = Terminal::new(5, 10);
        feed(&mut terminal, "a\r\nb\r\nc\r\nd\r\ne\x1b[1;1H");
        terminal.resize(3, 10);
        assert_eq!(terminal.grid().row_text(0), "a");
        assert_eq!(terminal.grid().row_text(2), "c");
        assert_eq!(terminal.cursor(), (0, 0));
    }

    #[test]
    fn shrinking_columns_wraps_the_line_and_the_cursor_follows_it() {
        let mut terminal = term("abcdefgh");
        terminal.resize(24, 4);
        assert_eq!(terminal.grid().row_text(0), "abcd");
        assert_eq!(terminal.grid().row_text(1), "efgh");
        assert_eq!(terminal.cursor(), (2, 0));
    }

    #[test]
    fn a_column_change_cancels_the_pending_wrap() {
        let mut terminal = Terminal::new(3, 4);
        feed(&mut terminal, "abcd");
        terminal.resize(3, 6);
        feed(&mut terminal, "e");
        // Without the cancel, `e` would wrap to the next line.
        assert_eq!(terminal.grid().row_text(0), "abcde");
    }

    #[test]
    fn resizing_keeps_the_saved_cursor_inside_the_screen() {
        let mut terminal = Terminal::new(10, 10);
        feed(&mut terminal, "\x1b[9;9H\x1b7");
        terminal.resize(4, 4);
        feed(&mut terminal, "\x1b8");
        let (row, col) = terminal.cursor();
        assert!(row < 4 && col < 4);
    }

    #[test]
    fn resizing_damages_everything_and_the_same_size_does_not() {
        let mut terminal = Terminal::new(4, 10);
        terminal.clear_damage();
        terminal.resize(4, 10);
        assert_eq!(terminal.damaged_rows().count(), 0);
        terminal.resize(6, 12);
        assert_eq!(terminal.damaged_rows().count(), 6);
    }

    #[test]
    fn the_terminal_keeps_working_after_a_resize() {
        let mut terminal = term("hello");
        terminal.resize(2, 3);
        feed(&mut terminal, "\r\nxyz\r\nw");
        assert_eq!(terminal.grid().row_text(1), "w");
    }

    // --- SGR and styles ---

    fn style_at(terminal: &Terminal, row: usize, col: usize) -> Style {
        terminal.styles().get(terminal.grid().cell(row, col).style)
    }

    #[test]
    fn plain_text_uses_the_default_style() {
        let terminal = term("abc");
        assert_eq!(terminal.grid().cell(0, 0).style, 0);
        assert_eq!(terminal.styles().len(), 1);
    }

    #[test]
    fn basic_and_bright_colors() {
        let terminal = term("\x1b[31ma\x1b[1;92mb\x1b[44mc\x1b[105md");
        assert_eq!(style_at(&terminal, 0, 0).fg, Color::Indexed(1));
        let b = style_at(&terminal, 0, 1);
        assert_eq!(b.fg, Color::Indexed(10));
        assert!(b.attrs.contains(Attrs::BOLD));
        assert_eq!(style_at(&terminal, 0, 2).bg, Color::Indexed(4));
        assert_eq!(style_at(&terminal, 0, 3).bg, Color::Indexed(13));
    }

    #[test]
    fn indexed_256_colors_in_both_forms() {
        let terminal = term("\x1b[38;5;208ma\x1b[48;5;17mb\x1b[38:5:99mc");
        assert_eq!(style_at(&terminal, 0, 0).fg, Color::Indexed(208));
        assert_eq!(style_at(&terminal, 0, 1).bg, Color::Indexed(17));
        assert_eq!(style_at(&terminal, 0, 2).fg, Color::Indexed(99));
    }

    #[test]
    fn truecolor_in_every_form() {
        let terminal =
            term("\x1b[38;2;1;2;3ma\x1b[48;2;4;5;6mb\x1b[38:2:7:8:9mc\x1b[38:2::10:11:12md");
        assert_eq!(style_at(&terminal, 0, 0).fg, Color::Rgb(1, 2, 3));
        assert_eq!(style_at(&terminal, 0, 1).bg, Color::Rgb(4, 5, 6));
        assert_eq!(style_at(&terminal, 0, 2).fg, Color::Rgb(7, 8, 9));
        assert_eq!(style_at(&terminal, 0, 3).fg, Color::Rgb(10, 11, 12));
    }

    #[test]
    fn a_semicolon_color_does_not_swallow_the_following_codes() {
        let terminal = term("\x1b[38;2;1;2;3;1;4mx");
        let style = style_at(&terminal, 0, 0);
        assert_eq!(style.fg, Color::Rgb(1, 2, 3));
        assert!(style.attrs.contains(Attrs::BOLD));
        assert_eq!(style.underline, Underline::Single);
    }

    #[test]
    fn out_of_range_components_are_clamped_and_truncated_colors_ignored() {
        let terminal = term("\x1b[38;2;300;0;0ma\x1b[0m\x1b[38;2;1mb");
        assert_eq!(style_at(&terminal, 0, 0).fg, Color::Rgb(255, 0, 0));
        assert_eq!(style_at(&terminal, 0, 1), Style::default());
    }

    #[test]
    fn underline_color_and_shapes() {
        let terminal = term(
            "\x1b[4ma\x1b[4:3mb\x1b[21mc\x1b[4:4md\x1b[4:5me\x1b[4:0mf\x1b[4;58;2;9;8;7mg\x1b[58:5:3mh\x1b[59mi",
        );
        let underlines: Vec<_> = (0..9)
            .map(|col| style_at(&terminal, 0, col).underline)
            .collect();
        assert_eq!(
            underlines,
            [
                Underline::Single,
                Underline::Curly,
                Underline::Double,
                Underline::Dotted,
                Underline::Dashed,
                Underline::None,
                Underline::Single,
                Underline::Single,
                Underline::Single,
            ]
        );
        assert_eq!(
            style_at(&terminal, 0, 6).underline_color,
            Color::Rgb(9, 8, 7)
        );
        assert_eq!(style_at(&terminal, 0, 7).underline_color, Color::Indexed(3));
        assert_eq!(style_at(&terminal, 0, 8).underline_color, Color::Default);
    }

    #[test]
    fn each_attribute_turns_on_and_off() {
        let on = term("\x1b[1;2;3;4;5;7;8;9mx");
        let style = style_at(&on, 0, 0);
        for attr in [
            Attrs::BOLD,
            Attrs::DIM,
            Attrs::ITALIC,
            Attrs::BLINK,
            Attrs::INVERSE,
            Attrs::HIDDEN,
            Attrs::STRIKETHROUGH,
        ] {
            assert!(style.attrs.contains(attr), "{attr:?}");
        }
        assert_eq!(style.underline, Underline::Single);

        let off = term("\x1b[1;2;3;4;5;7;8;9m\x1b[22;23;24;25;27;28;29mx");
        assert_eq!(style_at(&off, 0, 0), Style::default());
    }

    #[test]
    fn reset_default_colors_and_empty_sgr() {
        let terminal = term("\x1b[31;42ma\x1b[39mb\x1b[49mc\x1b[1m\x1b[md\x1b[1m\x1b[0me");
        assert_eq!(style_at(&terminal, 0, 1).fg, Color::Default);
        assert_eq!(style_at(&terminal, 0, 1).bg, Color::Indexed(2));
        assert_eq!(style_at(&terminal, 0, 2), Style::default());
        assert_eq!(style_at(&terminal, 0, 3), Style::default());
        assert_eq!(style_at(&terminal, 0, 4), Style::default());
    }

    #[test]
    fn the_style_table_deduplicates_repeated_styles() {
        let mut terminal = Terminal::new(24, 80);
        let mut text = String::new();
        for _ in 0..500 {
            text.push_str("\x1b[31;1mred\x1b[0m plain \x1b[38;2;1;2;3mrgb\x1b[0m ");
        }
        feed(&mut terminal, &text);
        // default + red bold + truecolor
        assert_eq!(terminal.styles().len(), 3);
    }

    #[test]
    fn unused_pen_changes_are_not_interned() {
        let terminal = term("\x1b[31m\x1b[32m\x1b[33m\x1b[0mabc");
        assert_eq!(terminal.styles().len(), 1);
    }

    #[test]
    fn unknown_sgr_codes_and_chunked_sequences_are_harmless() {
        let mut terminal = Terminal::new(24, 80);
        let mut processor = Processor::new();
        processor.advance(&mut terminal, b"\x1b[38;2;1");
        processor.advance(&mut terminal, b"0;20;30m\x1b[999;53mx");
        assert_eq!(style_at(&terminal, 0, 0).fg, Color::Rgb(10, 20, 30));
    }

    #[test]
    fn erasing_uses_the_pen_background() {
        let terminal = term("abc\x1b[44m\x1b[2K");
        let cell = terminal.grid().cell(0, 0);
        assert_eq!(cell.ch, ' ');
        assert_eq!(terminal.styles().get(cell.style).bg, Color::Indexed(4));
        let style = terminal.styles().get(terminal.grid().cell(0, 79).style);
        assert_eq!(style.bg, Color::Indexed(4));
    }

    #[test]
    fn erasing_keeps_only_the_background_of_the_pen() {
        let terminal = term("\x1b[31;1;4;44m\x1b[K");
        let style = terminal.styles().get(terminal.grid().cell(0, 0).style);
        assert_eq!(
            style,
            Style {
                bg: Color::Indexed(4),
                ..Style::default()
            }
        );
    }

    #[test]
    fn erasing_with_the_default_background_leaves_plain_blanks() {
        let terminal = term("\x1b[31mabc\x1b[2J");
        assert_eq!(terminal.grid().cell(0, 0), Cell::BLANK);
    }

    #[test]
    fn scrolling_fills_new_lines_with_the_pen_background() {
        let mut terminal = Terminal::new(3, 4);
        feed(&mut terminal, "a\r\nb\r\nc\x1b[42m\n");
        let style = terminal.styles().get(terminal.grid().cell(2, 0).style);
        assert_eq!(style.bg, Color::Indexed(2));
        assert_eq!(terminal.grid().row_text(0), "b");
    }

    #[test]
    fn delete_and_insert_chars_fill_with_the_pen_background() {
        let terminal = term("abcdef\x1b[1G\x1b[41m\x1b[2P\x1b[2@");
        let style = terminal.styles().get(terminal.grid().cell(0, 0).style);
        assert_eq!(style.bg, Color::Indexed(1));
        assert_eq!(terminal.grid().cell(0, 0).ch, ' ');
        assert_eq!(terminal.grid().cell(0, 2).ch, 'c');
    }

    #[test]
    fn a_full_reset_clears_the_pen() {
        let terminal = term("\x1b[31m\x1bcx");
        assert_eq!(style_at(&terminal, 0, 0), Style::default());
    }

    #[test]
    fn a_zsh_colored_prompt_and_ls_output() {
        let terminal = term(
            "\x1b[1m\x1b[32m~/dev\x1b[39m\x1b[22m % ls\r\n\x1b[01;34mdocs\x1b[0m  \x1b[0;32mrun.sh\x1b[0m",
        );
        assert_eq!(terminal.grid().row_text(0), "~/dev % ls");
        assert_eq!(style_at(&terminal, 0, 0).fg, Color::Indexed(2));
        assert!(style_at(&terminal, 0, 0).attrs.contains(Attrs::BOLD));
        assert_eq!(style_at(&terminal, 0, 5), Style::default());
        assert_eq!(style_at(&terminal, 1, 0).fg, Color::Indexed(4));
        assert_eq!(style_at(&terminal, 1, 6).fg, Color::Indexed(2));
    }

    // --- cursor style (DECSCUSR) ---

    fn cursor_style(terminal: &Terminal) -> (CursorShape, bool) {
        let style = terminal.cursor_style();
        (style.shape, style.blinking)
    }

    #[test]
    fn the_cursor_starts_as_a_blinking_block() {
        let terminal = Terminal::new(24, 80);
        assert_eq!(cursor_style(&terminal), (CursorShape::Block, true));
    }

    #[test]
    fn decscusr_sets_the_shape_and_blinking() {
        for (sequence, expected) in [
            ("\x1b[1 q", (CursorShape::Block, true)),
            ("\x1b[2 q", (CursorShape::Block, false)),
            ("\x1b[3 q", (CursorShape::Underline, true)),
            ("\x1b[4 q", (CursorShape::Underline, false)),
            ("\x1b[5 q", (CursorShape::Bar, true)),
            ("\x1b[6 q", (CursorShape::Bar, false)),
        ] {
            assert_eq!(cursor_style(&term(sequence)), expected, "{sequence:?}");
        }
    }

    #[test]
    fn decscusr_zero_and_a_missing_parameter_restore_the_default() {
        assert_eq!(
            cursor_style(&term("\x1b[6 q\x1b[0 q")),
            (CursorShape::Block, true)
        );
        assert_eq!(
            cursor_style(&term("\x1b[6 q\x1b[ q")),
            (CursorShape::Block, true)
        );
    }

    #[test]
    fn an_unknown_decscusr_value_changes_nothing() {
        assert_eq!(
            cursor_style(&term("\x1b[6 q\x1b[7 q")),
            (CursorShape::Bar, false)
        );
        assert_eq!(
            cursor_style(&term("\x1b[5 q\x1b[99 q")),
            (CursorShape::Bar, true)
        );
    }

    #[test]
    fn other_intermediates_do_not_change_the_cursor() {
        // `CSI Ps ! q` and `CSI Ps " q` are different sequences; `CSI ? Ps SP q` is private.
        for sequence in ["\x1b[6!q", "\x1b[6\"q", "\x1b[?6 q", "\x1b[6 p"] {
            assert_eq!(
                cursor_style(&term(sequence)),
                (CursorShape::Block, true),
                "{sequence:?}"
            );
        }
    }

    #[test]
    fn decscusr_split_across_chunks() {
        let mut terminal = Terminal::new(24, 80);
        let mut processor = Processor::new();
        processor.advance(&mut terminal, b"\x1b[");
        processor.advance(&mut terminal, b"5");
        processor.advance(&mut terminal, b" ");
        processor.advance(&mut terminal, b"q");
        assert_eq!(cursor_style(&terminal), (CursorShape::Bar, true));
    }

    #[test]
    fn a_full_reset_restores_the_cursor_style() {
        assert_eq!(
            cursor_style(&term("\x1b[6 q\x1bc")),
            (CursorShape::Block, true)
        );
    }

    #[test]
    fn hiding_the_cursor_keeps_its_style_and_showing_it_again_restores_it() {
        let terminal = term("\x1b[5 q\x1b[?25l");
        assert!(!terminal.cursor_visible());
        assert_eq!(cursor_style(&terminal), (CursorShape::Bar, true));
        let terminal = term("\x1b[5 q\x1b[?25l\x1b[?25h");
        assert!(terminal.cursor_visible());
        assert_eq!(cursor_style(&terminal), (CursorShape::Bar, true));
    }

    #[test]
    fn changing_the_style_damages_only_the_cursor_row() {
        let mut terminal = term("one\r\ntwo\r\nthree");
        terminal.clear_damage();
        feed(&mut terminal, "\x1b[6 q");
        assert_eq!(terminal.damaged_rows().collect::<Vec<_>>(), [2]);
    }

    #[test]
    fn repeating_the_same_style_damages_nothing() {
        let mut terminal = term("\x1b[6 q");
        terminal.clear_damage();
        feed(&mut terminal, "\x1b[6 q");
        assert_eq!(terminal.damaged_rows().count(), 0);
    }

    #[test]
    fn the_style_survives_text_and_cursor_movement() {
        let terminal = term("\x1b[3 qhello\x1b[2;5H\x1b[31mred");
        assert_eq!(cursor_style(&terminal), (CursorShape::Underline, true));
    }

    // --- scrolling regions, modes and selective erase (H3.1) ---

    /// A 6×10 screen whose row `n` reads `r{n}`, with the cursor at (5, 2).
    fn screen() -> Terminal {
        let mut terminal = Terminal::new(6, 10);
        for row in 0..6 {
            feed(&mut terminal, &format!("\x1b[{};1Hr{row}", row + 1));
        }
        terminal
    }

    /// The text of every row.
    fn rows_of(terminal: &Terminal) -> Vec<String> {
        (0..terminal.rows())
            .map(|row| text(terminal, row))
            .collect()
    }

    fn damaged(terminal: &Terminal) -> Vec<usize> {
        terminal.damaged_rows().collect()
    }

    #[test]
    fn the_region_is_the_whole_screen_by_default() {
        let terminal = Terminal::new(6, 10);
        assert_eq!((terminal.scroll_top, terminal.scroll_bottom), (0, 5));
    }

    #[test]
    fn decstbm_sets_the_region_and_homes_the_cursor() {
        let mut terminal = screen();
        feed(&mut terminal, "\x1b[2;4r");
        assert_eq!((terminal.scroll_top, terminal.scroll_bottom), (1, 3));
        assert_eq!(terminal.cursor(), (0, 0));
    }

    #[test]
    fn decstbm_defaults_missing_and_zero_parameters() {
        let mut terminal = screen();
        feed(&mut terminal, "\x1b[3r");
        assert_eq!((terminal.scroll_top, terminal.scroll_bottom), (2, 5));
        feed(&mut terminal, "\x1b[r");
        assert_eq!((terminal.scroll_top, terminal.scroll_bottom), (0, 5));
        feed(&mut terminal, "\x1b[2;4r\x1b[0;0r");
        assert_eq!((terminal.scroll_top, terminal.scroll_bottom), (0, 5));
    }

    #[test]
    fn decstbm_clips_the_bottom_to_the_screen() {
        let mut terminal = screen();
        feed(&mut terminal, "\x1b[2;99r");
        assert_eq!((terminal.scroll_top, terminal.scroll_bottom), (1, 5));
    }

    #[test]
    fn an_invalid_region_changes_nothing_and_leaves_the_cursor() {
        for invalid in ["\x1b[4;4r", "\x1b[5;2r", "\x1b[9;12r", "\x1b[6;6r"] {
            let mut terminal = screen();
            feed(&mut terminal, "\x1b[2;4r\x1b[3;5H");
            feed(&mut terminal, invalid);
            assert_eq!(
                (terminal.scroll_top, terminal.scroll_bottom),
                (1, 3),
                "{invalid:?}"
            );
            assert_eq!(terminal.cursor(), (2, 4), "{invalid:?}");
        }
    }

    #[test]
    fn decstbm_with_intermediates_is_ignored() {
        let mut terminal = screen();
        feed(&mut terminal, "\x1b[?2;4r\x1b[2;4 r");
        assert_eq!((terminal.scroll_top, terminal.scroll_bottom), (0, 5));
    }

    #[test]
    fn resizing_and_a_full_reset_restore_the_whole_screen() {
        let mut terminal = screen();
        feed(&mut terminal, "\x1b[2;4r");
        terminal.resize(8, 10);
        assert_eq!((terminal.scroll_top, terminal.scroll_bottom), (0, 7));
        feed(&mut terminal, "\x1b[2;4r\x1bc");
        assert_eq!((terminal.scroll_top, terminal.scroll_bottom), (0, 7));
    }

    #[test]
    fn a_line_feed_on_the_bottom_margin_scrolls_only_the_region() {
        let mut terminal = screen();
        feed(&mut terminal, "\x1b[2;4r\x1b[4;1H\n");
        assert_eq!(rows_of(&terminal), ["r0", "r2", "r3", "", "r4", "r5"]);
        assert_eq!(terminal.cursor(), (3, 0), "the cursor stays on the margin");
    }

    #[test]
    fn a_line_feed_elsewhere_moves_down_and_never_scrolls_below_the_region() {
        let mut terminal = screen();
        feed(&mut terminal, "\x1b[2;4r\x1b[1;1H\n");
        assert_eq!(terminal.cursor(), (1, 0), "above the region it moves down");
        feed(&mut terminal, "\x1b[5;1H\n");
        assert_eq!(terminal.cursor(), (5, 0), "below the region it moves down");
        feed(&mut terminal, "\n");
        assert_eq!(terminal.cursor(), (5, 0), "on the last row it stays");
        assert_eq!(rows_of(&terminal), ["r0", "r1", "r2", "r3", "r4", "r5"]);
    }

    #[test]
    fn wrapping_on_the_bottom_margin_scrolls_the_region() {
        let mut terminal = screen();
        feed(&mut terminal, "\x1b[2;4r\x1b[4;1H0123456789x");
        assert_eq!(
            rows_of(&terminal),
            ["r0", "r2", "0123456789", "x", "r4", "r5"]
        );
    }

    #[test]
    fn a_reverse_index_on_the_top_margin_scrolls_the_region_down() {
        let mut terminal = screen();
        feed(&mut terminal, "\x1b[2;4r\x1b[2;1H\x1bM");
        assert_eq!(rows_of(&terminal), ["r0", "", "r1", "r2", "r4", "r5"]);
        assert_eq!(terminal.cursor(), (1, 0));
    }

    #[test]
    fn a_reverse_index_elsewhere_moves_up() {
        let mut terminal = screen();
        feed(&mut terminal, "\x1b[2;4r\x1b[1;1H\x1bM");
        assert_eq!(terminal.cursor(), (0, 0), "on the first row it stays");
        feed(&mut terminal, "\x1b[5;1H\x1bM");
        assert_eq!(terminal.cursor(), (3, 0), "below the region it moves up");
        assert_eq!(rows_of(&terminal), ["r0", "r1", "r2", "r3", "r4", "r5"]);
    }

    #[test]
    fn insert_line_works_inside_the_region_and_goes_to_column_zero() {
        let mut terminal = screen();
        feed(&mut terminal, "\x1b[2;4r\x1b[3;5H\x1b[L");
        assert_eq!(rows_of(&terminal), ["r0", "r1", "", "r2", "r4", "r5"]);
        assert_eq!(terminal.cursor(), (2, 0));
    }

    #[test]
    fn delete_line_works_inside_the_region_and_goes_to_column_zero() {
        let mut terminal = screen();
        feed(&mut terminal, "\x1b[2;4r\x1b[2;5H\x1b[M");
        assert_eq!(rows_of(&terminal), ["r0", "r2", "r3", "", "r4", "r5"]);
        assert_eq!(terminal.cursor(), (1, 0));
    }

    #[test]
    fn insert_and_delete_line_outside_the_region_do_nothing() {
        let mut terminal = screen();
        feed(&mut terminal, "\x1b[2;4r\x1b[6;5H\x1b[L\x1b[M");
        assert_eq!(rows_of(&terminal), ["r0", "r1", "r2", "r3", "r4", "r5"]);
        assert_eq!(terminal.cursor(), (5, 4), "the cursor does not move either");
    }

    #[test]
    fn insert_line_with_a_large_count_blanks_the_rest_of_the_region() {
        let mut terminal = screen();
        feed(&mut terminal, "\x1b[2;4r\x1b[3;1H\x1b[99L");
        assert_eq!(rows_of(&terminal), ["r0", "r1", "", "", "r4", "r5"]);
    }

    #[test]
    fn insert_line_at_the_end_of_a_default_region_still_scrolls_the_screen_part() {
        let mut terminal = screen();
        feed(&mut terminal, "\x1b[2;1H\x1b[L");
        assert_eq!(rows_of(&terminal), ["r0", "", "r1", "r2", "r3", "r4"]);
    }

    #[test]
    fn scroll_up_and_down_move_the_region_without_moving_the_cursor() {
        let mut terminal = screen();
        feed(&mut terminal, "\x1b[2;4r\x1b[5;3H\x1b[S");
        assert_eq!(rows_of(&terminal), ["r0", "r2", "r3", "", "r4", "r5"]);
        assert_eq!(terminal.cursor(), (4, 2));
        feed(&mut terminal, "\x1b[2T");
        assert_eq!(rows_of(&terminal), ["r0", "", "", "r2", "r4", "r5"]);
        assert_eq!(terminal.cursor(), (4, 2));
    }

    #[test]
    fn scroll_by_more_than_the_region_blanks_it() {
        let mut terminal = screen();
        feed(&mut terminal, "\x1b[2;4r\x1b[99S");
        assert_eq!(rows_of(&terminal), ["r0", "", "", "", "r4", "r5"]);
    }

    #[test]
    fn csi_t_with_several_parameters_is_not_a_scroll() {
        let mut terminal = screen();
        feed(&mut terminal, "\x1b[1;2;3;4;5T");
        assert_eq!(rows_of(&terminal), ["r0", "r1", "r2", "r3", "r4", "r5"]);
    }

    #[test]
    fn cursor_up_and_down_stop_at_the_margins_inside_the_region() {
        let mut terminal = screen();
        feed(&mut terminal, "\x1b[2;4r\x1b[3;1H\x1b[99A");
        assert_eq!(terminal.cursor().0, 1);
        feed(&mut terminal, "\x1b[99B");
        assert_eq!(terminal.cursor().0, 3);
    }

    #[test]
    fn cursor_up_and_down_cross_the_margin_they_are_not_inside() {
        let mut terminal = screen();
        feed(&mut terminal, "\x1b[2;4r\x1b[1;1H\x1b[99B");
        assert_eq!(
            terminal.cursor().0,
            3,
            "from above, it stops at the bottom margin"
        );
        feed(&mut terminal, "\x1b[6;1H\x1b[99B");
        assert_eq!(terminal.cursor().0, 5, "from below, only the screen edge");
        feed(&mut terminal, "\x1b[1;1H\x1b[99A");
        assert_eq!(terminal.cursor().0, 0, "from above, only the screen edge");
        feed(&mut terminal, "\x1b[6;1H\x1b[99A");
        assert_eq!(
            terminal.cursor().0,
            1,
            "from below, it stops at the top margin"
        );
    }

    #[test]
    fn next_and_previous_line_respect_the_margins_and_go_to_column_zero() {
        let mut terminal = screen();
        feed(&mut terminal, "\x1b[2;4r\x1b[3;5H\x1b[99E");
        assert_eq!(terminal.cursor(), (3, 0));
        feed(&mut terminal, "\x1b[3;5H\x1b[99F");
        assert_eq!(terminal.cursor(), (1, 0));
    }

    #[test]
    fn long_text_wraps_by_default() {
        let mut terminal = Terminal::new(3, 10);
        feed(&mut terminal, "abcdefghijk");
        assert_eq!(rows_of(&terminal), ["abcdefghij", "k", ""]);
    }

    #[test]
    fn without_autowrap_the_last_column_is_overwritten() {
        let mut terminal = Terminal::new(3, 10);
        feed(&mut terminal, "\x1b[?7labcdefghijk");
        assert_eq!(rows_of(&terminal), ["abcdefghik", "", ""]);
        assert_eq!(terminal.cursor(), (0, 9));
        feed(&mut terminal, "\x1b[?7hxy");
        assert_eq!(
            rows_of(&terminal),
            ["abcdefghix", "y", ""],
            "wrapping is back"
        );
    }

    #[test]
    fn turning_autowrap_off_cancels_a_pending_wrap() {
        let mut terminal = Terminal::new(3, 10);
        feed(&mut terminal, "abcdefghij\x1b[?7lx");
        assert_eq!(rows_of(&terminal), ["abcdefghix", "", ""]);
    }

    #[test]
    fn a_full_reset_turns_autowrap_back_on() {
        let mut terminal = Terminal::new(3, 10);
        feed(&mut terminal, "\x1b[?7l\x1bcabcdefghijk");
        assert_eq!(rows_of(&terminal), ["abcdefghij", "k", ""]);
    }

    #[test]
    fn origin_mode_makes_addressing_relative_to_the_region() {
        let mut terminal = screen();
        feed(&mut terminal, "\x1b[2;4r\x1b[?6h");
        assert_eq!(terminal.cursor(), (1, 0), "enabling it homes the cursor");
        feed(&mut terminal, "\x1b[1;1H");
        assert_eq!(terminal.cursor(), (1, 0));
        feed(&mut terminal, "\x1b[3;5H");
        assert_eq!(terminal.cursor(), (3, 4));
        feed(&mut terminal, "\x1b[99;1H");
        assert_eq!(terminal.cursor(), (3, 0), "it cannot leave the region");
        feed(&mut terminal, "\x1b[2d");
        assert_eq!(terminal.cursor(), (2, 0), "VPA too");
        feed(&mut terminal, "\x1b[1;1f");
        assert_eq!(terminal.cursor(), (1, 0), "and HVP");
    }

    #[test]
    fn leaving_origin_mode_homes_the_cursor_to_the_screen() {
        let mut terminal = screen();
        feed(&mut terminal, "\x1b[2;4r\x1b[?6h\x1b[3;3H\x1b[?6l");
        assert_eq!(terminal.cursor(), (0, 0));
        feed(&mut terminal, "\x1b[3;3H");
        assert_eq!(terminal.cursor(), (2, 2), "addressing is absolute again");
    }

    #[test]
    fn setting_a_region_in_origin_mode_goes_to_its_top() {
        let mut terminal = screen();
        feed(&mut terminal, "\x1b[?6h\x1b[3;5r");
        assert_eq!(terminal.cursor(), (2, 0));
    }

    #[test]
    fn a_full_reset_leaves_origin_mode() {
        let mut terminal = screen();
        feed(&mut terminal, "\x1b[2;4r\x1b[?6h\x1bc\x1b[3;3H");
        assert_eq!(terminal.cursor(), (2, 2));
    }

    #[test]
    fn save_and_restore_bring_back_the_position() {
        let mut terminal = screen();
        feed(&mut terminal, "\x1b[3;4H\x1b7\x1b[6;9H\x1b8");
        assert_eq!(terminal.cursor(), (2, 3));
    }

    #[test]
    fn save_and_restore_bring_back_the_pen() {
        let mut terminal = Terminal::new(3, 10);
        feed(&mut terminal, "\x1b[31m\x1b7\x1b[0m\x1b8x");
        let cell = terminal.grid().cell(0, 0);
        assert_eq!(terminal.styles().get(cell.style).fg, Color::Indexed(1));
    }

    #[test]
    fn save_and_restore_keep_a_pending_wrap() {
        let mut terminal = Terminal::new(3, 10);
        feed(&mut terminal, "abcdefghij\x1b7\x1b[2;1H\x1b8x");
        assert_eq!(rows_of(&terminal), ["abcdefghij", "x", ""]);
    }

    #[test]
    fn save_and_restore_keep_origin_mode() {
        let mut terminal = screen();
        feed(&mut terminal, "\x1b[2;4r\x1b[?6h\x1b7\x1b[?6l\x1b8");
        assert!(terminal.origin_mode);
    }

    #[test]
    fn restoring_without_saving_goes_to_the_defaults() {
        let mut terminal = Terminal::new(6, 10);
        feed(&mut terminal, "\x1b[31m\x1b[4;4H\x1b8x");
        assert_eq!(terminal.cursor(), (0, 1));
        let cell = terminal.grid().cell(0, 0);
        assert_eq!(terminal.styles().get(cell.style).fg, Color::Default);
    }

    #[test]
    fn csi_s_and_u_share_the_saved_state_with_esc_7_and_8() {
        let mut terminal = screen();
        feed(&mut terminal, "\x1b[3;3H\x1b[s\x1b[1;1H\x1b8");
        assert_eq!(terminal.cursor(), (2, 2));
        feed(&mut terminal, "\x1b[4;4H\x1b7\x1b[1;1H\x1b[u");
        assert_eq!(terminal.cursor(), (3, 3));
    }

    #[test]
    fn the_cursor_shape_is_not_saved() {
        let mut terminal = Terminal::new(3, 10);
        feed(&mut terminal, "\x1b[5 q\x1b7\x1b[2 q\x1b8");
        assert_eq!(
            terminal.cursor_style(),
            CursorStyle {
                shape: CursorShape::Block,
                blinking: false
            }
        );
    }

    #[test]
    fn a_full_reset_forgets_the_saved_cursor() {
        let mut terminal = screen();
        feed(&mut terminal, "\x1b[3;3H\x1b7\x1bc\x1b8");
        assert_eq!(terminal.cursor(), (0, 0));
    }

    fn flags_of(terminal: &Terminal, row: usize, col: usize) -> u16 {
        terminal.grid().cell(row, col).flags
    }

    #[test]
    fn decsca_protects_what_is_written_next() {
        let mut terminal = Terminal::new(3, 10);
        feed(&mut terminal, "\x1b[1\"qAB\x1b[0\"qCD");
        assert_eq!(flags_of(&terminal, 0, 0), Cell::PROTECTED);
        assert_eq!(flags_of(&terminal, 0, 1), Cell::PROTECTED);
        assert_eq!(flags_of(&terminal, 0, 2), 0);
        assert_eq!(flags_of(&terminal, 0, 3), 0);
    }

    #[test]
    fn decsca_two_and_a_missing_parameter_unprotect_and_other_values_are_ignored() {
        let mut terminal = Terminal::new(3, 10);
        feed(
            &mut terminal,
            "\x1b[1\"q\x1b[2\"qA\x1b[1\"q\x1b[\"qB\x1b[1\"q\x1b[7\"qC",
        );
        assert_eq!(flags_of(&terminal, 0, 0), 0, "2 unprotects");
        assert_eq!(flags_of(&terminal, 0, 1), 0, "a missing parameter is 0");
        assert_eq!(
            flags_of(&terminal, 0, 2),
            Cell::PROTECTED,
            "7 changes nothing"
        );
    }

    #[test]
    fn selective_erase_in_display_keeps_the_protected_cells() {
        let mut terminal = Terminal::new(3, 10);
        feed(&mut terminal, "\x1b[1\"qAB\x1b[0\"qCD\x1b[?2J");
        assert_eq!(text(&terminal, 0), "AB");
        assert_eq!(flags_of(&terminal, 0, 2), 0, "the blanks are not protected");
    }

    #[test]
    fn selective_erase_in_display_modes_zero_and_one() {
        let setup = "\x1b[1\"qA\x1b[0\"qB\x1b[2;1H\x1b[1\"qC\x1b[0\"qD";
        let mut terminal = Terminal::new(3, 10);
        feed(&mut terminal, setup);
        feed(&mut terminal, "\x1b[1;2H\x1b[?0J");
        assert_eq!(
            rows_of(&terminal),
            ["A", "C", ""],
            "from the cursor to the end"
        );
        let mut terminal = Terminal::new(3, 10);
        feed(&mut terminal, setup);
        feed(&mut terminal, "\x1b[2;1H\x1b[?1J");
        assert_eq!(
            rows_of(&terminal),
            ["A", "CD", ""],
            "from the start to the cursor"
        );
    }

    #[test]
    fn selective_erase_in_line_keeps_the_protected_cells() {
        let mut terminal = Terminal::new(3, 10);
        feed(&mut terminal, "\x1b[1\"qA\x1b[0\"qBC\x1b[1;1H\x1b[?2K");
        assert_eq!(text(&terminal, 0), "A", "the whole line");
        let mut terminal = Terminal::new(3, 10);
        feed(&mut terminal, "\x1b[1\"qA\x1b[0\"qBC\x1b[1;2H\x1b[?0K");
        assert_eq!(text(&terminal, 0), "A", "to the end of the line");
        let mut terminal = Terminal::new(3, 10);
        feed(
            &mut terminal,
            "\x1b[0\"qA\x1b[1\"qB\x1b[0\"qC\x1b[1;3H\x1b[?1K",
        );
        assert_eq!(text(&terminal, 0), " B", "from the start of the line");
    }

    #[test]
    fn plain_erase_ignores_the_protection() {
        let mut terminal = Terminal::new(3, 10);
        feed(&mut terminal, "\x1b[1\"qAB\x1b[1;1H\x1b[2J");
        assert_eq!(text(&terminal, 0), "");
        feed(&mut terminal, "\x1b[1\"qAB\x1b[1;1H\x1b[2K");
        assert_eq!(text(&terminal, 0), "");
        feed(&mut terminal, "\x1b[1\"qAB\x1b[1;1H\x1b[2X");
        assert_eq!(text(&terminal, 0), "");
    }

    #[test]
    fn scrolling_keeps_the_protection_of_the_cells() {
        let mut terminal = Terminal::new(3, 10);
        feed(&mut terminal, "\x1b[3;1H\x1b[1\"qA\x1b[0\"q\n\x1b[?2J");
        assert_eq!(text(&terminal, 1), "A");
        assert_eq!(
            flags_of(&terminal, 2, 0),
            0,
            "the row that scrolled in is blank"
        );
    }

    #[test]
    fn a_full_reset_stops_protecting() {
        let mut terminal = Terminal::new(3, 10);
        feed(&mut terminal, "\x1b[1\"q\x1bcA");
        assert_eq!(flags_of(&terminal, 0, 0), 0);
    }

    #[test]
    fn scrolling_a_region_damages_only_its_rows() {
        let mut terminal = screen();
        feed(&mut terminal, "\x1b[2;4r\x1b[4;1H");
        terminal.clear_damage();
        feed(&mut terminal, "\n");
        assert_eq!(damaged(&terminal), [1, 2, 3]);
        terminal.clear_damage();
        feed(&mut terminal, "\x1b[S");
        assert_eq!(damaged(&terminal), [1, 2, 3]);
    }

    #[test]
    fn insert_and_delete_line_damage_from_the_cursor_to_the_margin() {
        let mut terminal = screen();
        feed(&mut terminal, "\x1b[2;4r\x1b[3;1H");
        terminal.clear_damage();
        feed(&mut terminal, "\x1b[L");
        assert_eq!(damaged(&terminal), [2, 3]);
        terminal.clear_damage();
        feed(&mut terminal, "\x1b[M");
        assert_eq!(damaged(&terminal), [2, 3]);
    }

    #[test]
    fn scrolling_the_whole_screen_damages_every_row() {
        let mut terminal = screen();
        feed(&mut terminal, "\x1b[6;1H");
        terminal.clear_damage();
        feed(&mut terminal, "\n");
        assert_eq!(damaged(&terminal), [0, 1, 2, 3, 4, 5]);
    }

    // --- alternate screen (H3.2) ---

    const MAIN: [&str; 6] = ["r0", "r1", "r2", "r3", "r4", "r5"];

    #[test]
    fn entering_gives_a_blank_screen_and_keeps_the_cursor() {
        let mut terminal = screen();
        assert!(!terminal.alternate_screen());
        feed(&mut terminal, "\x1b[?1049h");
        assert!(terminal.alternate_screen());
        assert_eq!(rows_of(&terminal), ["", "", "", "", "", ""]);
        assert_eq!(terminal.cursor(), (5, 2));
    }

    #[test]
    fn leaving_brings_back_the_normal_screen_and_its_cursor() {
        let mut terminal = screen();
        feed(&mut terminal, "\x1b[3;4H\x1b[?1049h");
        feed(&mut terminal, "\x1b[1;1Hvim\x1b[5;5Hmore\x1b[?1049l");
        assert!(!terminal.alternate_screen());
        assert_eq!(rows_of(&terminal), MAIN);
        assert_eq!(terminal.cursor(), (2, 3), "the cursor saved on entering");
    }

    #[test]
    fn leaving_restores_the_pen_the_wrap_and_origin_mode() {
        let mut terminal = Terminal::new(6, 10);
        feed(
            &mut terminal,
            "\x1b[31mabcdefghij\x1b[?1049h\x1b[0m\x1b[2;1Hxyz\x1b[?1049l",
        );
        feed(&mut terminal, "k");
        assert_eq!(text(&terminal, 1), "k", "the pending wrap came back");
        let cell = terminal.grid().cell(1, 0);
        assert_eq!(
            terminal.styles().get(cell.style).fg,
            Color::Indexed(1),
            "and the pen"
        );

        let mut terminal = screen();
        feed(&mut terminal, "\x1b[2;4r\x1b[?6h\x1b[?1049h");
        assert!(!terminal.origin_mode, "off in the alternate screen");
        feed(&mut terminal, "\x1b[?1049l");
        assert!(terminal.origin_mode, "restored with the cursor");
    }

    #[test]
    fn entering_and_leaving_reset_the_region_and_cancel_a_pending_wrap() {
        let mut terminal = screen();
        feed(&mut terminal, "\x1b[2;4r\x1b[?1049h");
        assert_eq!((terminal.scroll_top, terminal.scroll_bottom), (0, 5));
        feed(&mut terminal, "\x1b[2;3r\x1b[?1049l");
        assert_eq!((terminal.scroll_top, terminal.scroll_bottom), (0, 5));

        let mut terminal = Terminal::new(6, 10);
        feed(&mut terminal, "abcdefghij\x1b[?1047h");
        feed(&mut terminal, "x");
        assert_eq!(
            text(&terminal, 0),
            "         x",
            "it landed on the last column"
        );
        assert_eq!(text(&terminal, 1), "", "and did not wrap");
    }

    #[test]
    fn the_pen_the_cursor_shape_and_its_visibility_do_not_change() {
        let mut terminal = screen();
        feed(&mut terminal, "\x1b[31m\x1b[5 q\x1b[?25l\x1b[?1049h");
        assert_eq!(terminal.cursor_style().shape, CursorShape::Bar);
        assert!(!terminal.cursor_visible());
        feed(&mut terminal, "x");
        let cell = terminal.grid().cell(5, 2);
        assert_eq!(terminal.styles().get(cell.style).fg, Color::Indexed(1));
    }

    #[test]
    fn modes_1047_and_47_switch_screens_without_touching_the_cursor() {
        for (enter, leave) in [("\x1b[?1047h", "\x1b[?1047l"), ("\x1b[?47h", "\x1b[?47l")] {
            let mut terminal = screen();
            feed(&mut terminal, "\x1b[3;3H\x1b7\x1b[4;4H");
            feed(&mut terminal, enter);
            assert_eq!(rows_of(&terminal), ["", "", "", "", "", ""], "{enter:?}");
            assert_eq!(terminal.cursor(), (3, 3), "{enter:?} keeps the cursor");
            feed(&mut terminal, "\x1b[1;1Hzz");
            feed(&mut terminal, leave);
            assert_eq!(rows_of(&terminal), MAIN, "{leave:?}");
            assert_eq!(
                terminal.cursor(),
                (0, 2),
                "{leave:?} does not restore the cursor"
            );
            feed(&mut terminal, "\x1b8");
            assert_eq!(terminal.cursor(), (2, 2), "the saved cursor is still there");
        }
    }

    #[test]
    fn mode_1048_saves_and_restores_the_cursor() {
        let mut terminal = screen();
        feed(&mut terminal, "\x1b[3;3H\x1b[?1048h\x1b[1;1H\x1b[?1048l");
        assert_eq!(terminal.cursor(), (2, 2));
    }

    #[test]
    fn every_entry_is_a_blank_screen() {
        let mut terminal = screen();
        feed(&mut terminal, "\x1b[?1049h\x1b[1;1Hleft behind\x1b[?1049l");
        feed(&mut terminal, "\x1b[?1049h");
        assert_eq!(rows_of(&terminal), ["", "", "", "", "", ""]);
    }

    #[test]
    fn each_screen_has_its_own_saved_cursor() {
        let mut terminal = screen();
        feed(&mut terminal, "\x1b[2;2H\x1b[?1049h");
        feed(&mut terminal, "\x1b[4;4H\x1b7\x1b[1;1H\x1b[?1049l");
        assert_eq!(
            terminal.cursor(),
            (1, 1),
            "what ?1049 saved, not the ESC 7 inside"
        );
    }

    #[test]
    fn the_alternate_screen_starts_with_a_default_saved_cursor() {
        let mut terminal = screen();
        feed(&mut terminal, "\x1b[3;3H\x1b7\x1b[?1049h\x1b[5;5H\x1b8");
        assert_eq!(
            terminal.cursor(),
            (0, 0),
            "nothing saved in the alternate screen"
        );
    }

    #[test]
    fn entering_twice_or_leaving_without_entering_does_nothing() {
        let mut terminal = screen();
        feed(&mut terminal, "\x1b[2;2H\x1b[?1049h\x1b[4;4H\x1b[?1049h");
        assert_eq!(terminal.cursor(), (3, 3), "the second entry saved nothing");
        feed(&mut terminal, "\x1b[?1049l");
        assert_eq!(
            terminal.cursor(),
            (1, 1),
            "the first save is the one restored"
        );

        let mut terminal = screen();
        feed(&mut terminal, "\x1b[3;3H\x1b7\x1b[5;5H\x1b[?1049l");
        assert_eq!(
            terminal.cursor(),
            (4, 4),
            "leaving the normal screen restores nothing"
        );
        feed(&mut terminal, "\x1b[?1047l\x1b[?47l");
        assert_eq!(rows_of(&terminal), MAIN);
    }

    #[test]
    fn resizing_in_the_alternate_screen_resizes_both() {
        let mut terminal = screen();
        feed(&mut terminal, "\x1b[2;2H\x1b[?1049h");
        terminal.resize(8, 12);
        assert_eq!((terminal.rows(), terminal.cols()), (8, 12));
        feed(&mut terminal, "\x1b[?1049l");
        assert_eq!((terminal.rows(), terminal.cols()), (8, 12));
        assert_eq!(text(&terminal, 0), "r0");
        assert_eq!(terminal.cursor(), (1, 1));
    }

    #[test]
    fn shrinking_in_the_alternate_screen_keeps_the_saved_cursor_row_visible() {
        let mut terminal = screen();
        feed(&mut terminal, "\x1b[?1049h");
        terminal.resize(4, 6);
        feed(&mut terminal, "\x1b[?1049l");
        assert_eq!(rows_of(&terminal), ["r2", "r3", "r4", "r5"]);
        assert_eq!(terminal.cursor(), (3, 2));
    }

    #[test]
    fn a_full_reset_leaves_the_alternate_screen_and_clears_the_normal_one() {
        let mut terminal = screen();
        feed(&mut terminal, "\x1b[?1049hhello\x1bc");
        assert!(!terminal.alternate_screen());
        assert_eq!(rows_of(&terminal), ["", "", "", "", "", ""]);
        assert_eq!(terminal.cursor(), (0, 0));
        feed(&mut terminal, "\x1b8");
        assert_eq!(terminal.cursor(), (0, 0), "the saved cursor is gone too");
    }

    #[test]
    fn changing_screens_damages_every_row() {
        let mut terminal = screen();
        terminal.clear_damage();
        feed(&mut terminal, "\x1b[?1049h");
        assert_eq!(damaged(&terminal), [0, 1, 2, 3, 4, 5]);
        terminal.clear_damage();
        feed(&mut terminal, "\x1b[?1049l");
        assert_eq!(damaged(&terminal), [0, 1, 2, 3, 4, 5]);
    }

    #[test]
    fn scrolling_in_the_alternate_screen_leaves_the_normal_one_alone() {
        let mut terminal = screen();
        feed(&mut terminal, "\x1b[?1049h\x1b[6;1H\n\n\n\x1b[?1049l");
        assert_eq!(rows_of(&terminal), MAIN);
    }

    // --- queries and replies (H3.3) ---

    /// The replies a fresh 24×80 terminal gives to `input`.
    fn replies(input: &str) -> String {
        let mut terminal = Terminal::new(24, 80);
        terminal.set_default_colors([0xc0, 0xca, 0xf5], [0x1a, 0x1b, 0x26]);
        feed(&mut terminal, input);
        String::from_utf8(terminal.take_replies()).unwrap()
    }

    const DA1: &str = "\x1b[?62;22c";
    const DA2: &str = "\x1b[>1;10;0c";

    #[test]
    fn primary_device_attributes() {
        assert_eq!(replies("\x1b[c"), DA1);
        assert_eq!(replies("\x1b[0c"), DA1);
        assert_eq!(replies("\x1b[1c"), "");
        assert_eq!(replies("\x1b[0;1c"), "");
    }

    #[test]
    fn secondary_device_attributes() {
        assert_eq!(replies("\x1b[>c"), DA2);
        assert_eq!(replies("\x1b[>0c"), DA2);
        assert_eq!(replies("\x1b[>1c"), "");
    }

    #[test]
    fn the_terminal_reports_its_name_and_version() {
        let expected = format!("\x1bP>|Bamboo {}\x1b\\", env!("CARGO_PKG_VERSION"));
        assert_eq!(replies("\x1b[>q"), expected);
        assert_eq!(replies("\x1b[>0q"), expected);
        assert_eq!(replies("\x1b[>1q"), "");
    }

    #[test]
    fn other_forms_of_the_attribute_queries_get_no_reply() {
        for input in ["\x1b[?c", "\x1b[=c", "\x1b[ c", "\x1b[>1;2c", "\x1b[?0c"] {
            assert_eq!(replies(input), "", "{input:?}");
        }
    }

    #[test]
    fn device_status_reports_that_all_is_well() {
        assert_eq!(replies("\x1b[5n"), "\x1b[0n");
    }

    #[test]
    fn the_cursor_position_report_counts_from_one() {
        assert_eq!(replies("\x1b[6n"), "\x1b[1;1R");
        assert_eq!(replies("\x1b[5;10H\x1b[6n"), "\x1b[5;10R");
        assert_eq!(replies("hello\x1b[6n"), "\x1b[1;6R");
    }

    #[test]
    fn the_cursor_position_report_on_the_last_column_with_a_pending_wrap() {
        let line = "x".repeat(80);
        assert_eq!(replies(&format!("{line}\x1b[6n")), "\x1b[1;80R");
    }

    #[test]
    fn the_cursor_position_report_is_relative_to_the_region_with_origin_mode() {
        assert_eq!(replies("\x1b[3;10r\x1b[?6h\x1b[2;4H\x1b[6n"), "\x1b[2;4R");
        assert_eq!(
            replies("\x1b[3;10r\x1b[?6l\x1b[4;4H\x1b[6n"),
            "\x1b[4;4R",
            "absolute without DECOM"
        );
    }

    #[test]
    fn other_status_requests_get_no_reply() {
        for input in ["\x1b[7n", "\x1b[?6n", "\x1b[5;1n", "\x1b[n", "\x1b[>5n"] {
            assert_eq!(replies(input), "", "{input:?}");
        }
    }

    #[test]
    fn the_size_in_characters() {
        assert_eq!(replies("\x1b[18t"), "\x1b[8;24;80t");
        assert_eq!(replies("\x1b[19t"), "\x1b[9;24;80t");
    }

    #[test]
    fn the_size_in_pixels_needs_the_cell_size() {
        let mut terminal = Terminal::new(24, 80);
        feed(&mut terminal, "\x1b[14t\x1b[16t");
        assert!(
            terminal.take_replies().is_empty(),
            "the cell size is unknown"
        );
        terminal.set_cell_pixels(10, 20);
        feed(&mut terminal, "\x1b[14t\x1b[16t");
        assert_eq!(
            String::from_utf8(terminal.take_replies()).unwrap(),
            "\x1b[4;480;800t\x1b[6;20;10t"
        );
    }

    #[test]
    fn window_actions_are_not_performed_or_answered() {
        let mut terminal = Terminal::new(24, 80);
        terminal.set_cell_pixels(10, 20);
        feed(
            &mut terminal,
            "\x1b[8;30;100t\x1b[22;0t\x1b[1t\x1b[t\x1b[3;0;0t",
        );
        assert!(terminal.take_replies().is_empty());
        assert_eq!((terminal.rows(), terminal.cols()), (24, 80));
    }

    #[test]
    fn the_default_colors_are_reported_with_16_bits_per_channel() {
        assert_eq!(replies("\x1b]10;?\x07"), "\x1b]10;rgb:c0c0/caca/f5f5\x07");
        assert_eq!(replies("\x1b]11;?\x07"), "\x1b]11;rgb:1a1a/1b1b/2626\x07");
    }

    #[test]
    fn the_color_reply_ends_like_the_query() {
        assert_eq!(
            replies("\x1b]11;?\x1b\\"),
            "\x1b]11;rgb:1a1a/1b1b/2626\x1b\\"
        );
        assert_eq!(replies("\x1b]11;?\x07"), "\x1b]11;rgb:1a1a/1b1b/2626\x07");
    }

    #[test]
    fn the_colors_are_not_reported_until_the_application_sets_them() {
        let mut terminal = Terminal::new(24, 80);
        feed(&mut terminal, "\x1b]10;?\x07\x1b]11;?\x07");
        assert!(terminal.take_replies().is_empty());
    }

    #[test]
    fn setting_the_colors_and_other_osc_commands_get_no_reply_and_change_nothing() {
        let mut terminal = Terminal::new(24, 80);
        terminal.set_default_colors([1, 2, 3], [4, 5, 6]);
        feed(
            &mut terminal,
            "\x1b]11;rgb:ff/00/00\x07\x1b]4;1;?\x07\x1b]12;?\x07\x1b]10;?;?\x07\x1b]0;a title\x07",
        );
        assert!(terminal.take_replies().is_empty());
        feed(&mut terminal, "\x1b]11;?\x07");
        assert_eq!(
            String::from_utf8(terminal.take_replies()).unwrap(),
            "\x1b]11;rgb:0404/0505/0606\x07"
        );
    }

    #[test]
    fn queries_do_not_change_the_screen_the_cursor_or_the_pen() {
        let mut terminal = Terminal::new(24, 80);
        terminal.set_default_colors([1, 2, 3], [4, 5, 6]);
        terminal.set_cell_pixels(10, 20);
        feed(&mut terminal, "\x1b[31mabc\x1b[2;3H");
        let before = (terminal.cursor(), terminal.pen, text(&terminal, 0));
        terminal.clear_damage();
        feed(
            &mut terminal,
            "\x1b[c\x1b[>c\x1b[>q\x1b[5n\x1b[6n\x1b[18t\x1b[14t\x1b]10;?\x07",
        );
        assert!(!terminal.take_replies().is_empty());
        assert_eq!(
            (terminal.cursor(), terminal.pen, text(&terminal, 0)),
            before
        );
        assert!(damaged(&terminal).is_empty());
    }

    #[test]
    fn replies_come_out_in_the_order_of_the_queries() {
        assert_eq!(
            replies("\x1b[5n\x1b[c\x1b[3;4H\x1b[6n"),
            format!("\x1b[0n{DA1}\x1b[3;4R")
        );
    }

    #[test]
    fn taking_the_replies_empties_the_queue() {
        let mut terminal = Terminal::new(24, 80);
        feed(&mut terminal, "\x1b[c");
        assert_eq!(terminal.take_replies(), DA1.as_bytes());
        assert!(terminal.take_replies().is_empty());
    }

    #[test]
    fn the_queue_is_bounded_and_drops_whole_replies() {
        let mut terminal = Terminal::new(24, 80);
        feed(&mut terminal, &"\x1b[c".repeat(200));
        let replies = terminal.take_replies();
        assert_eq!(
            replies.len(),
            113 * DA1.len(),
            "113 whole replies fit in 1 024 bytes"
        );
        assert!(
            replies
                .chunks(DA1.len())
                .all(|reply| reply == DA1.as_bytes())
        );

        // A long reply that no longer fits is dropped whole, and a short one still fits.
        feed(&mut terminal, &"\x1b[c".repeat(113));
        feed(&mut terminal, "\x1b[>q\x1b[5n");
        let replies = terminal.take_replies();
        assert_eq!(replies.len(), 113 * DA1.len() + "\x1b[0n".len());
        assert!(replies.ends_with(b"\x1b[0n"));
        // It accepts replies again once emptied.
        feed(&mut terminal, "\x1b[5n");
        assert_eq!(terminal.take_replies(), b"\x1b[0n");
    }

    #[test]
    fn a_full_reset_keeps_the_pending_replies_and_what_the_application_set() {
        let mut terminal = Terminal::new(24, 80);
        terminal.set_default_colors([1, 2, 3], [4, 5, 6]);
        terminal.set_cell_pixels(10, 20);
        feed(&mut terminal, "\x1b[c\x1bc\x1b]10;?\x07\x1b[16t");
        assert_eq!(
            String::from_utf8(terminal.take_replies()).unwrap(),
            format!("{DA1}\x1b]10;rgb:0101/0202/0303\x07\x1b[6;20;10t")
        );
    }

    #[test]
    fn the_screen_alignment_test_fills_the_screen_with_e() {
        let mut terminal = Terminal::new(4, 6);
        feed(&mut terminal, "\x1b[31mabc\x1b[2;3r\x1b[?6h\x1b[2;2H\x1b#8");
        for row in 0..4 {
            assert_eq!(text(&terminal, row), "EEEEEE");
        }
        assert_eq!(terminal.cursor(), (0, 0));
        // The region is the whole screen again and DECOM is off, so a line feed at the
        // bottom scrolls the whole screen.
        feed(&mut terminal, "\x1b[4;1H\n");
        assert_eq!(text(&terminal, 0), "EEEEEE");
        assert_eq!(text(&terminal, 3), "");
        // The fill is in the default style, whatever the pen was.
        assert_eq!(terminal.grid().row(0)[0].style, 0);
    }

    #[test]
    fn the_screen_alignment_test_damages_every_row_and_other_hash_sequences_are_ignored() {
        let mut terminal = Terminal::new(4, 6);
        feed(&mut terminal, "abc");
        terminal.clear_damage();
        feed(&mut terminal, "\x1b#3\x1b#4\x1b#5\x1b#6");
        assert_eq!(text(&terminal, 0), "abc");
        assert!(damaged(&terminal).is_empty());
        feed(&mut terminal, "\x1b#8");
        assert_eq!(damaged(&terminal), vec![0, 1, 2, 3]);
    }

    #[test]
    fn column_mode_clears_the_screen_only_after_it_is_allowed() {
        let mut terminal = Terminal::new(4, 6);
        feed(&mut terminal, "abc\x1b[2;3r\x1b[3;2H\x1b[?3h");
        assert_eq!(text(&terminal, 0), "abc", "ignored until ?40");
        assert_eq!(terminal.cursor(), (2, 1));

        feed(&mut terminal, "\x1b[?40h\x1b[?6h\x1b[?3h");
        assert_eq!(text(&terminal, 0), "");
        assert_eq!(terminal.cursor(), (0, 0));
        assert_eq!((terminal.rows(), terminal.cols()), (4, 132));
        // The region is the whole screen again and DECOM is off.
        feed(&mut terminal, "\x1b[4;1H\nx");
        assert_eq!(text(&terminal, 2), "");
        feed(&mut terminal, "\x1b[2;2Hq\x1b[?3l");
        assert_eq!(text(&terminal, 1), "");
        assert_eq!((terminal.rows(), terminal.cols()), (4, 80));
        // The cursor stops at the new last column.
        feed(&mut terminal, "\x1b[200C");
        assert_eq!(terminal.cursor(), (0, 79));

        feed(&mut terminal, "\x1b[Hab\x1b[?40l\x1b[?3h");
        assert_eq!(text(&terminal, 0), "ab", "ignored again after ?40l");
    }

    #[test]
    fn a_full_reset_forgets_that_column_mode_was_allowed() {
        let mut terminal = Terminal::new(4, 6);
        feed(&mut terminal, "\x1b[?40h\x1bcab\x1b[?3h");
        assert_eq!(text(&terminal, 0), "ab");
    }

    #[test]
    fn input_modes_start_with_only_the_wheel_scroll() {
        let modes = Terminal::new(24, 80).input_modes();
        assert_eq!(modes, InputModes::default());
        assert!(modes.alternate_scroll);
        assert!(!modes.cursor_keys && !modes.keypad && !modes.focus_reporting);
        assert_eq!(modes.mouse_level, MouseLevel::None);
        assert_eq!(modes.mouse_format, MouseFormat::Normal);
    }

    #[test]
    fn each_input_mode_turns_on_and_off() {
        let mut terminal = term("\x1b[?1h\x1b=\x1b[?1004h\x1b[?1007l\x1b[?1006h");
        let modes = terminal.input_modes();
        assert!(modes.cursor_keys && modes.keypad && modes.focus_reporting);
        assert!(!modes.alternate_scroll);
        assert_eq!(modes.mouse_format, MouseFormat::Sgr);
        feed(
            &mut terminal,
            "\x1b[?1l\x1b>\x1b[?1004l\x1b[?1007h\x1b[?1006l",
        );
        assert_eq!(terminal.input_modes(), InputModes::default());
    }

    #[test]
    fn the_last_mouse_level_wins() {
        let mut terminal = term("\x1b[?1000h");
        assert_eq!(terminal.input_modes().mouse_level, MouseLevel::Click);
        feed(&mut terminal, "\x1b[?1003h");
        assert_eq!(terminal.input_modes().mouse_level, MouseLevel::Motion);
        feed(&mut terminal, "\x1b[?1002h");
        assert_eq!(terminal.input_modes().mouse_level, MouseLevel::Drag);
    }

    #[test]
    fn turning_off_another_mouse_level_keeps_the_active_one() {
        let mut terminal = term("\x1b[?1002h\x1b[?1000l");
        assert_eq!(terminal.input_modes().mouse_level, MouseLevel::Drag);
        feed(&mut terminal, "\x1b[?1002l");
        assert_eq!(terminal.input_modes().mouse_level, MouseLevel::None);
    }

    #[test]
    fn the_mouse_format_does_not_depend_on_the_level() {
        let mut terminal = term("\x1b[?1006h");
        assert_eq!(terminal.input_modes().mouse_level, MouseLevel::None);
        feed(&mut terminal, "\x1b[?1000h\x1b[?1000l");
        assert_eq!(terminal.input_modes().mouse_format, MouseFormat::Sgr);
    }

    #[test]
    fn a_full_reset_restores_the_input_modes() {
        let terminal = term("\x1b[?1h\x1b=\x1b[?1004h\x1b[?1007l\x1b[?1003h\x1b[?1006h\x1bc");
        assert_eq!(terminal.input_modes(), InputModes::default());
    }

    #[test]
    fn switching_screens_keeps_the_input_modes() {
        let mut terminal = term("\x1b[?1h\x1b[?1000h\x1b[?1049h");
        assert!(terminal.input_modes().cursor_keys);
        assert_eq!(terminal.input_modes().mouse_level, MouseLevel::Click);
        feed(&mut terminal, "\x1b[?1049l");
        assert!(terminal.input_modes().cursor_keys);
        assert_eq!(terminal.input_modes().mouse_level, MouseLevel::Click);
    }

    #[test]
    fn input_modes_do_not_damage_rows_or_move_the_cursor() {
        let mut terminal = term("hola");
        terminal.clear_damage();
        feed(
            &mut terminal,
            "\x1b[?1h\x1b=\x1b[?1000h\x1b[?1006h\x1b[?1004h\x1b[?1007l",
        );
        assert_eq!(terminal.damaged_rows().count(), 0);
        assert_eq!(terminal.cursor(), (0, 4));
    }

    #[test]
    fn vim_style_mouse_sequences_with_several_modes_at_once() {
        let mut terminal = term("\x1b[?1006;1000h\x1b[?1002h");
        let modes = terminal.input_modes();
        assert_eq!(modes.mouse_level, MouseLevel::Drag);
        assert_eq!(modes.mouse_format, MouseFormat::Sgr);
        feed(&mut terminal, "\x1b[?1006;1000l\x1b[?1002l");
        assert_eq!(terminal.input_modes().mouse_level, MouseLevel::None);
        assert_eq!(terminal.input_modes().mouse_format, MouseFormat::Normal);
    }

    #[test]
    fn the_configured_default_cursor_style_is_where_resets_go_back_to() {
        let bar = CursorStyle {
            shape: CursorShape::Bar,
            blinking: false,
        };
        let mut terminal = Terminal::new(24, 80);
        terminal.set_default_cursor_style(bar);
        assert_eq!(cursor_style(&terminal), (CursorShape::Bar, false));
        feed(&mut terminal, "\x1b[2 q");
        assert_eq!(cursor_style(&terminal), (CursorShape::Block, false));
        feed(&mut terminal, "\x1b[0 q");
        assert_eq!(
            cursor_style(&terminal),
            (CursorShape::Bar, false),
            "DECSCUSR 0"
        );
        feed(&mut terminal, "\x1b[3 q\x1bc");
        assert_eq!(cursor_style(&terminal), (CursorShape::Bar, false), "ESC c");
        feed(&mut terminal, "\x1b[ q");
        assert_eq!(
            cursor_style(&terminal),
            (CursorShape::Bar, false),
            "no parameter"
        );
    }

    #[test]
    fn a_program_can_still_change_the_cursor_after_a_configured_default() {
        let mut terminal = Terminal::new(24, 80);
        terminal.set_default_cursor_style(CursorStyle {
            shape: CursorShape::Underline,
            blinking: true,
        });
        feed(&mut terminal, "\x1b[6 q");
        assert_eq!(cursor_style(&terminal), (CursorShape::Bar, false));
    }

    #[test]
    fn a_new_default_moves_the_cursor_style_when_no_program_changed_it() {
        let mut terminal = Terminal::new(24, 80);
        terminal.set_default_cursor_style(CursorStyle {
            shape: CursorShape::Bar,
            blinking: false,
        });
        terminal.set_default_cursor_style(CursorStyle {
            shape: CursorShape::Underline,
            blinking: true,
        });
        assert_eq!(cursor_style(&terminal), (CursorShape::Underline, true));
    }

    #[test]
    fn a_new_default_does_not_override_what_a_program_asked_for() {
        let mut terminal = Terminal::new(24, 80);
        terminal.set_default_cursor_style(CursorStyle {
            shape: CursorShape::Bar,
            blinking: false,
        });
        feed(&mut terminal, "\x1b[4 q");
        terminal.set_default_cursor_style(CursorStyle {
            shape: CursorShape::Block,
            blinking: true,
        });
        assert_eq!(cursor_style(&terminal), (CursorShape::Underline, false));
        feed(&mut terminal, "\x1b[0 q");
        assert_eq!(
            cursor_style(&terminal),
            (CursorShape::Block, true),
            "DECSCUSR 0 goes to the new default"
        );
    }

    #[test]
    fn the_reloaded_default_is_where_a_full_reset_goes_back_to() {
        let mut terminal = Terminal::new(24, 80);
        feed(&mut terminal, "\x1b[6 q");
        terminal.set_default_cursor_style(CursorStyle {
            shape: CursorShape::Underline,
            blinking: false,
        });
        feed(&mut terminal, "\x1bc");
        assert_eq!(cursor_style(&terminal), (CursorShape::Underline, false));
    }

    #[test]
    fn setting_the_same_default_again_changes_nothing() {
        let mut terminal = Terminal::new(24, 80);
        feed(&mut terminal, "\x1b[6 q");
        terminal.set_default_cursor_style(CursorStyle::DEFAULT);
        assert_eq!(cursor_style(&terminal), (CursorShape::Bar, false));
    }

    fn stops(terminal: &Terminal) -> Vec<usize> {
        (0..terminal.cols())
            .filter(|&col| terminal.tab_stops[col])
            .collect()
    }

    #[test]
    fn the_default_tab_stops_are_every_eight_columns() {
        let terminal = Terminal::new(24, 80);
        assert_eq!(stops(&terminal), (0..80).step_by(8).collect::<Vec<_>>());
    }

    #[test]
    fn hts_sets_a_stop_at_the_cursor() {
        let mut terminal = term("\x1b[1;4H\x1bH");
        assert!(stops(&terminal).contains(&3));
        feed(&mut terminal, "\r\t");
        assert_eq!(terminal.cursor(), (0, 3));
        feed(&mut terminal, "\t");
        assert_eq!(terminal.cursor(), (0, 8));
    }

    #[test]
    fn tbc_0_clears_the_stop_at_the_cursor() {
        let terminal = term("\x1b[1;9H\x1b[g\r\t");
        assert!(!stops(&terminal).contains(&8));
        assert_eq!(terminal.cursor(), (0, 16), "the tab skips the cleared stop");
        let terminal = term("\x1b[1;9H\x1b[0g");
        assert!(!stops(&terminal).contains(&8));
    }

    #[test]
    fn tbc_does_nothing_at_a_column_without_a_stop() {
        let terminal = term("\x1b[1;4H\x1b[g");
        assert_eq!(stops(&terminal), (0..80).step_by(8).collect::<Vec<_>>());
    }

    #[test]
    fn tbc_3_clears_every_stop() {
        let terminal = term("\x1b[3g");
        assert!(stops(&terminal).is_empty());
    }

    #[test]
    fn tbc_with_other_values_is_ignored() {
        let terminal = term("\x1b[1;9H\x1b[1g\x1b[2g\x1b[4g\x1b[5g");
        assert_eq!(stops(&terminal), (0..80).step_by(8).collect::<Vec<_>>());
    }

    #[test]
    fn without_stops_a_tab_goes_to_the_last_column() {
        let terminal = term("\x1b[3g\t");
        assert_eq!(terminal.cursor(), (0, 79));
    }

    #[test]
    fn cht_moves_forward_by_stops_and_defaults_to_one() {
        assert_eq!(term("\x1b[I").cursor(), (0, 8));
        assert_eq!(term("\x1b[3I").cursor(), (0, 24));
        assert_eq!(term("\x1b[0I").cursor(), (0, 8));
        assert_eq!(term("\x1b[99I").cursor(), (0, 79));
        assert_eq!(term("\x1b[1;4H\x1b[I").cursor(), (0, 8));
    }

    #[test]
    fn cbt_moves_backward_by_stops_and_defaults_to_one() {
        assert_eq!(term("\x1b[1;20H\x1b[Z").cursor(), (0, 16));
        assert_eq!(term("\x1b[1;20H\x1b[2Z").cursor(), (0, 8));
        assert_eq!(term("\x1b[1;9H\x1b[Z").cursor(), (0, 0));
        assert_eq!(term("\x1b[1;20H\x1b[99Z").cursor(), (0, 0));
        assert_eq!(term("\x1b[Z").cursor(), (0, 0));
    }

    #[test]
    fn cht_and_cbt_do_not_change_the_text() {
        let mut terminal = term("hola");
        feed(&mut terminal, "\x1b[2I\x1b[Z");
        assert_eq!(text(&terminal, 0), "hola");
    }

    #[test]
    fn resizing_keeps_the_stops_and_gives_the_new_columns_the_defaults() {
        let mut terminal = term("\x1b[1;4H\x1bH\x1b[1;9H\x1b[g");
        terminal.resize(24, 100);
        let found = stops(&terminal);
        assert!(found.contains(&3), "a stop that was set stays");
        assert!(!found.contains(&8), "a stop that was cleared stays cleared");
        assert!(
            found.contains(&80) && found.contains(&96),
            "new columns get the default"
        );
        terminal.resize(24, 40);
        assert_eq!(terminal.tab_stops.len(), 40);
        terminal.resize(24, 80);
        assert!(
            stops(&terminal).contains(&72),
            "grown again: the default is back"
        );
    }

    #[test]
    fn a_full_reset_restores_the_default_stops() {
        let terminal = term("\x1b[3g\x1b[1;4H\x1bH\x1bc");
        assert_eq!(stops(&terminal), (0..80).step_by(8).collect::<Vec<_>>());
    }

    #[test]
    fn both_screens_share_the_stops() {
        let mut terminal = term("\x1b[1;4H\x1bH\x1b[?1049h");
        assert!(stops(&terminal).contains(&3));
        feed(&mut terminal, "\x1b[3g\x1b[?1049l");
        assert!(stops(&terminal).is_empty());
    }

    #[test]
    fn a_tab_at_the_last_column_stays_there_and_clears_the_pending_wrap() {
        let terminal = term(&format!("{}x\t", " ".repeat(79)));
        assert_eq!(terminal.cursor(), (0, 79));
        assert!(!terminal.pending_wrap);
    }

    #[test]
    fn the_screen_is_not_reversed_at_first() {
        assert!(!Terminal::new(24, 80).reverse_screen());
    }

    #[test]
    fn decscnm_turns_the_reversed_screen_on_and_off() {
        let mut terminal = term("\x1b[?5h");
        assert!(terminal.reverse_screen());
        feed(&mut terminal, "\x1b[?5l");
        assert!(!terminal.reverse_screen());
    }

    #[test]
    fn changing_decscnm_damages_every_row_and_repeating_it_does_not() {
        let mut terminal = Terminal::new(24, 80);
        terminal.clear_damage();
        feed(&mut terminal, "\x1b[?5h");
        assert_eq!(terminal.damaged_rows().count(), 24);
        terminal.clear_damage();
        feed(&mut terminal, "\x1b[?5h");
        assert_eq!(terminal.damaged_rows().count(), 0);
        feed(&mut terminal, "\x1b[?5l");
        assert_eq!(terminal.damaged_rows().count(), 24);
    }

    #[test]
    fn decscnm_does_not_change_the_text_or_the_cursor() {
        let terminal = term("hola\x1b[?5h");
        assert_eq!(text(&terminal, 0), "hola");
        assert_eq!(terminal.cursor(), (0, 4));
    }

    #[test]
    fn a_full_reset_turns_the_reversed_screen_off() {
        let terminal = term("\x1b[?5h\x1bc");
        assert!(!terminal.reverse_screen());
    }

    #[test]
    fn switching_screens_keeps_the_reversed_screen() {
        let mut terminal = term("\x1b[?5h\x1b[?1049h");
        assert!(terminal.reverse_screen());
        feed(&mut terminal, "\x1b[?1049l");
        assert!(terminal.reverse_screen());
    }

    #[test]
    fn decscnm_does_not_change_what_osc_11_answers() {
        let mut terminal = Terminal::new(24, 80);
        terminal.set_default_colors([1, 2, 3], [4, 5, 6]);
        feed(&mut terminal, "\x1b[?5h\x1b]11;?\x07");
        assert_eq!(terminal.take_replies(), b"\x1b]11;rgb:0404/0505/0606\x07");
    }

    // --- character sets (R17) ---

    #[test]
    fn dec_graphics_in_g0_draws_the_special_characters() {
        let terminal = term("\x1b(0lqk\x1b(B");
        assert_eq!(text(&terminal, 0), "┌─┐");
    }

    #[test]
    fn every_character_of_the_dec_graphics_table() {
        let expected = [
            ('_', ' '),
            ('`', '◆'),
            ('a', '▒'),
            ('b', '␉'),
            ('c', '␌'),
            ('d', '␍'),
            ('e', '␊'),
            ('f', '°'),
            ('g', '±'),
            ('h', '␤'),
            ('i', '␋'),
            ('j', '┘'),
            ('k', '┐'),
            ('l', '┌'),
            ('m', '└'),
            ('n', '┼'),
            ('o', '⎺'),
            ('p', '⎻'),
            ('q', '─'),
            ('r', '⎼'),
            ('s', '⎽'),
            ('t', '├'),
            ('u', '┤'),
            ('v', '┴'),
            ('w', '┬'),
            ('x', '│'),
            ('y', '≤'),
            ('z', '≥'),
            ('{', 'π'),
            ('|', '≠'),
            ('}', '£'),
            ('~', '·'),
        ];
        for (input, shown) in expected {
            let terminal = term(&format!("\x1b(0{input}"));
            assert_eq!(terminal.grid().cell(0, 0).ch, shown, "{input:?}");
        }
    }

    #[test]
    fn characters_outside_the_table_are_written_as_they_come() {
        let terminal = term("\x1b(0AZ^09 \x7f");
        assert_eq!(terminal.grid().cell(0, 0).ch, 'A');
        assert_eq!(terminal.grid().cell(0, 1).ch, 'Z');
        assert_eq!(terminal.grid().cell(0, 2).ch, '^');
        assert_eq!(terminal.grid().cell(0, 3).ch, '0');
        assert_eq!(terminal.grid().cell(0, 4).ch, '9');
    }

    #[test]
    fn characters_that_are_not_ascii_are_written_as_they_come() {
        let terminal = term("\x1b(0é日");
        assert_eq!(text(&terminal, 0), "é日");
    }

    #[test]
    fn esc_paren_b_goes_back_to_ascii() {
        let terminal = term("\x1b(0q\x1b(Bq");
        assert_eq!(text(&terminal, 0), "─q");
    }

    #[test]
    fn so_and_si_switch_between_g0_and_g1() {
        let terminal = term("\x1b)0q\x0eq\x0fq");
        assert_eq!(text(&terminal, 0), "q─q");
        let terminal = term("\x1b(0\x1b)B\x0eq\x0fq");
        assert_eq!(text(&terminal, 0), "q─");
    }

    #[test]
    fn designating_g1_does_not_change_g0() {
        let terminal = term("\x1b)0q");
        assert_eq!(text(&terminal, 0), "q");
    }

    #[test]
    fn other_designations_are_ignored() {
        let terminal = term("\x1b(0\x1b(Aq\x1b(1q\x1b(2q\x1b*0q\x1b+0q");
        assert_eq!(text(&terminal, 0), "─────", "only `0` and `B` designate");
    }

    #[test]
    fn save_and_restore_keep_the_character_sets() {
        let terminal = term("\x1b(0\x1b7\x1b(B\x1b8q");
        assert_eq!(text(&terminal, 0), "─");
        let terminal = term("\x1b7\x1b(0\x1b8q");
        assert_eq!(text(&terminal, 0), "q", "restoring puts ASCII back");
        let terminal = term("\x1b)0\x0e\x1b7\x0f\x1b8q");
        assert_eq!(text(&terminal, 0), "─", "the shift is saved too");
    }

    #[test]
    fn a_full_reset_goes_back_to_ascii_in_g0() {
        let terminal = term("\x1b(0\x1b)0\x0e\x1bcq");
        assert_eq!(text(&terminal, 0), "q");
        let terminal = term("\x1b)0\x1bc\x0eq");
        assert_eq!(text(&terminal, 0), "q");
    }

    #[test]
    fn switching_screens_keeps_the_character_sets() {
        let mut terminal = term("\x1b(0\x1b[?1049h");
        feed(&mut terminal, "q");
        assert_eq!(text(&terminal, 0), "─");
        feed(&mut terminal, "\x1b[?1049l\x1b[1;1Hq");
        assert_eq!(text(&terminal, 0), "─");
    }

    #[test]
    fn dec_graphics_text_keeps_the_pen_and_wraps_as_usual() {
        let terminal = term(&format!("\x1b(0\x1b[31m{}", "q".repeat(81)));
        assert_eq!(terminal.cursor(), (1, 1));
        assert_eq!(terminal.grid().cell(1, 0).ch, '─');
        assert_ne!(
            terminal.grid().cell(0, 0).style,
            0,
            "the red pen is still used"
        );
    }

    #[test]
    fn designating_a_set_does_not_move_the_cursor_or_damage_rows() {
        let mut terminal = term("hola");
        terminal.clear_damage();
        feed(&mut terminal, "\x1b(0\x1b)0\x0e\x0f\x1b(B");
        assert_eq!(terminal.cursor(), (0, 4));
        assert_eq!(terminal.damaged_rows().count(), 0);
    }

    #[test]
    fn lnm_is_off_at_first_and_switches_with_csi_20() {
        assert!(!Terminal::new(24, 80).input_modes().newline);
        let mut terminal = term("\x1b[20h");
        assert!(terminal.input_modes().newline);
        feed(&mut terminal, "\x1b[20l");
        assert!(!terminal.input_modes().newline);
    }

    #[test]
    fn without_lnm_a_line_feed_keeps_the_column() {
        let terminal = term("abc\nd");
        assert_eq!(terminal.grid().cell(1, 3).ch, 'd');
    }

    #[test]
    fn with_lnm_lf_vt_and_ff_also_return_the_carriage() {
        for control in ["\n", "\x0b", "\x0c"] {
            let terminal = term(&format!("\x1b[20habc{control}d"));
            assert_eq!(terminal.grid().cell(1, 0).ch, 'd', "{control:?}");
        }
    }

    #[test]
    fn lnm_does_not_change_ind() {
        let terminal = term("\x1b[20habc\x1bDd");
        assert_eq!(terminal.grid().cell(1, 3).ch, 'd');
    }

    #[test]
    fn nel_returns_the_carriage_with_and_without_lnm() {
        let terminal = term("abc\x1bEd");
        assert_eq!(terminal.grid().cell(1, 0).ch, 'd');
    }

    #[test]
    fn lnm_scrolls_at_the_bottom_like_a_line_feed() {
        let terminal = term(&format!("\x1b[20h{}\nx", "\n".repeat(23)));
        assert_eq!(terminal.grid().cell(23, 0).ch, 'x');
    }

    #[test]
    fn other_ansi_modes_are_ignored() {
        let terminal = term("\x1b[4h\x1b[2h\x1b[12l");
        assert_eq!(terminal.input_modes(), InputModes::default());
    }

    #[test]
    fn lnm_can_be_set_with_other_modes_in_one_sequence() {
        let terminal = term("\x1b[4;20h");
        assert!(terminal.input_modes().newline);
    }

    #[test]
    fn a_full_reset_turns_lnm_off_and_switching_screens_keeps_it() {
        let terminal = term("\x1b[20h\x1bc");
        assert!(!terminal.input_modes().newline);
        let mut terminal = term("\x1b[20h\x1b[?1049h");
        assert!(terminal.input_modes().newline);
        feed(&mut terminal, "\x1b[?1049l");
        assert!(terminal.input_modes().newline);
    }

    #[test]
    fn lnm_does_not_damage_rows() {
        let mut terminal = term("hola");
        terminal.clear_damage();
        feed(&mut terminal, "\x1b[20h");
        assert_eq!(terminal.damaged_rows().count(), 0);
    }

    // --- wide characters (H5.3) ---

    fn small(cols: usize, input: &str) -> Terminal {
        let mut terminal = Terminal::new(4, cols);
        feed(&mut terminal, input);
        terminal
    }

    fn halves(terminal: &Terminal, row: usize) -> String {
        terminal
            .grid()
            .row(row)
            .iter()
            .map(|cell| match cell.flags & (Cell::WIDE | Cell::SPACER) {
                Cell::WIDE => 'L',
                Cell::SPACER => 'R',
                _ => '.',
            })
            .collect()
    }

    #[test]
    fn a_wide_character_takes_two_cells_and_moves_the_cursor_two() {
        let terminal = small(10, "a日b");
        assert_eq!(terminal.cursor(), (0, 4));
        assert_eq!(text(&terminal, 0), "a日b");
        assert_eq!(halves(&terminal, 0), ".LR.......");
        assert_eq!(terminal.grid().cell(0, 1).ch, '日');
        assert_eq!(terminal.grid().cell(0, 2).ch, ' ');
        assert_eq!(terminal.grid().cell(0, 3).ch, 'b');
    }

    #[test]
    fn both_halves_have_the_style_and_the_protection_of_the_character() {
        let terminal = small(10, "\x1b[1;31m\x1b[1\"q日");
        let (left, right) = (terminal.grid().cell(0, 0), terminal.grid().cell(0, 1));
        assert_eq!(left.style, right.style);
        assert_ne!(left.style, 0);
        assert_eq!(left.flags, Cell::PROTECTED | Cell::WIDE);
        assert_eq!(right.flags, Cell::PROTECTED | Cell::SPACER);
    }

    #[test]
    fn emoji_and_hangul_are_wide_and_narrow_symbols_are_not() {
        let terminal = small(12, "😀한→é");
        assert_eq!(halves(&terminal, 0), "LRLR........");
        assert_eq!(terminal.cursor(), (0, 6));
    }

    #[test]
    fn zero_width_characters_keep_taking_a_cell() {
        // Combining marks are not stored with their base yet (see the spec of H5.3).
        let terminal = small(10, "e\u{0301}x");
        assert_eq!(terminal.cursor(), (0, 3));
        assert_eq!(halves(&terminal, 0), "..........");
    }

    #[test]
    fn a_wide_character_that_ends_the_line_defers_the_wrap_like_any_other() {
        let mut terminal = small(10, "12345678日");
        assert_eq!(terminal.cursor(), (0, 9));
        assert_eq!(halves(&terminal, 0), "........LR");
        feed(&mut terminal, "x");
        assert_eq!(terminal.cursor(), (1, 1));
        assert_eq!(text(&terminal, 1), "x");
    }

    #[test]
    fn a_wide_character_in_the_last_column_wraps_leaving_it_blank() {
        let terminal = small(10, "123456789日b");
        assert_eq!(text(&terminal, 0), "123456789");
        // Blank, but marked as the end of a wrapped row that copying skips.
        let pad = terminal.grid().cell(0, 9);
        assert_eq!((pad.ch, pad.style), (' ', 0));
        assert_eq!(pad.flags, Cell::WRAPLINE | Cell::WRAP_PAD);
        assert_eq!(halves(&terminal, 1), "LR........");
        assert_eq!(text(&terminal, 1), "日b");
        assert_eq!(terminal.cursor(), (1, 3));
    }

    #[test]
    fn without_autowrap_a_wide_character_in_the_last_column_is_dropped() {
        let terminal = small(10, "\x1b[?7l123456789日b");
        assert_eq!(terminal.cursor(), (0, 9));
        assert_eq!(text(&terminal, 0), "123456789b");
        assert_eq!(halves(&terminal, 0), "..........");
        assert_eq!(text(&terminal, 1), "");
    }

    #[test]
    fn a_wide_character_never_fits_in_one_column() {
        let terminal = small(1, "日a");
        assert_eq!(text(&terminal, 0), "a");
        assert_eq!(halves(&terminal, 0), ".");
    }

    #[test]
    fn writing_over_either_half_blanks_the_other() {
        // On the left half...
        let terminal = small(10, "日\x1b[1Gx");
        assert_eq!(text(&terminal, 0), "x");
        assert_eq!(halves(&terminal, 0), "..........");
        // ...and on the right half.
        let terminal = small(10, "日\x1b[2Gx");
        assert_eq!(terminal.grid().cell(0, 0), Cell::BLANK);
        assert_eq!(terminal.grid().cell(0, 1).ch, 'x');
        assert_eq!(halves(&terminal, 0), "..........");
    }

    #[test]
    fn a_wide_character_over_two_wide_ones_leaves_no_halves() {
        // 日本 is LRLR; one wide character at column 1 covers the right half of the first
        // and the left half of the second.
        let terminal = small(10, "日本\x1b[2G語");
        assert_eq!(halves(&terminal, 0), ".LR.......");
        assert_eq!(terminal.grid().cell(0, 0), Cell::BLANK);
        assert_eq!(terminal.grid().cell(0, 3), Cell::BLANK);
        assert_eq!(text(&terminal, 0), " 語");
    }

    #[test]
    fn erase_characters_over_part_of_a_pair_blanks_the_whole_pair() {
        let terminal = small(10, "日本語\x1b[2G\x1b[1X");
        // The right half of 日 went, so its left half goes too.
        assert_eq!(halves(&terminal, 0), "..LRLR....");
        assert_eq!(terminal.grid().cell(0, 0), Cell::BLANK);
        // Two erased cells cut 日 and 本: both pairs go and 語 stays.
        let terminal = small(10, "日本語\x1b[2G\x1b[2X");
        assert_eq!(halves(&terminal, 0), "....LR....");
        assert_eq!(terminal.grid().cell(0, 3), Cell::BLANK);
    }

    #[test]
    fn erase_in_line_through_the_middle_of_a_pair_blanks_the_pair() {
        // EL 0 from the right half, EL 1 up to the left half.
        let terminal = small(10, "日本語\x1b[2G\x1b[K");
        assert_eq!(halves(&terminal, 0), "..........");
        let terminal = small(10, "日本語\x1b[3G\x1b[1K");
        assert_eq!(halves(&terminal, 0), "....LR....");
    }

    #[test]
    fn erase_in_display_through_the_middle_of_a_pair_blanks_the_pair() {
        let mut terminal = small(10, "日本語\r\n日本語");
        feed(&mut terminal, "\x1b[1;4H\x1b[J");
        assert_eq!(halves(&terminal, 0), "LR........");
        assert_eq!(text(&terminal, 1), "");
        let mut terminal = small(10, "日本語\r\n日本語");
        feed(&mut terminal, "\x1b[2;2H\x1b[1J");
        assert_eq!(halves(&terminal, 1), "..LRLR....");
        assert_eq!(text(&terminal, 0), "");
    }

    #[test]
    fn inserting_and_deleting_characters_never_leaves_a_lone_half() {
        // ICH at the right half pushes the left half away from it.
        let terminal = small(10, "日本\x1b[2G\x1b[1@");
        assert_eq!(halves(&terminal, 0), "...LR.....");
        // DCH at the right half takes it, and so its left half goes.
        let terminal = small(10, "日本\x1b[2G\x1b[1P");
        assert_no_lone_half(&terminal, 0);
        // The right edge: a pair pushed off by ICH leaves no left half at the edge.
        let terminal = small(6, "1234日\x1b[1G\x1b[1@");
        assert_no_lone_half(&terminal, 0);
        assert_eq!(text(&terminal, 0), " 1234");
    }

    fn assert_no_lone_half(terminal: &Terminal, row: usize) {
        let cells = terminal.grid().row(row);
        for (col, cell) in cells.iter().enumerate() {
            if cell.flags & Cell::WIDE != 0 {
                assert!(
                    cells
                        .get(col + 1)
                        .is_some_and(|c| c.flags & Cell::SPACER != 0),
                    "a left half alone at column {col}"
                );
            }
            if cell.flags & Cell::SPACER != 0 {
                assert!(
                    col > 0 && cells[col - 1].flags & Cell::WIDE != 0,
                    "a right half alone at column {col}"
                );
            }
        }
    }

    #[test]
    fn a_blanked_half_takes_the_background_of_the_erase() {
        let terminal = small(10, "日\x1b[44m\x1b[2G\x1b[1X");
        let left = terminal.grid().cell(0, 0);
        assert_eq!(left.ch, ' ');
        assert_eq!(left.flags, 0);
        assert_ne!(left.style, 0, "it has the blue background of the erase");
    }

    #[test]
    fn a_selective_erase_keeps_a_protected_pair_whole_and_cuts_an_unprotected_one() {
        let terminal = small(10, "\x1b[1\"q日\x1b[0\"q本\x1b[2G\x1b[?1K");
        // The protected pair is not erased even though the range ends in its middle.
        assert_eq!(halves(&terminal, 0), "LRLR......");
        assert_eq!(terminal.grid().cell(0, 0).ch, '日');
        let terminal = small(10, "\x1b[1\"q日\x1b[0\"q本\x1b[4G\x1b[?1K");
        assert_eq!(halves(&terminal, 0), "LR........");
    }

    #[test]
    fn selective_erase_in_display_never_leaves_a_lone_half() {
        let mut terminal = small(10, "\x1b[1\"q日\x1b[0\"q本語\r\n\x1b[1\"q日\x1b[0\"q本語");
        feed(&mut terminal, "\x1b[4;1H\x1b[?2J");
        for row in 0..4 {
            assert_no_lone_half(&terminal, row);
        }
        assert_eq!(text(&terminal, 0), "日");
    }

    #[test]
    fn shrinking_the_width_through_a_pair_blanks_the_left_half() {
        let mut terminal = small(10, "12345678日");
        terminal.resize(4, 9);
        // The pair does not fit in the last column: it goes whole to the next row.
        assert_eq!(text(&terminal, 0), "12345678");
        assert_eq!(halves(&terminal, 0), ".........");
        assert_eq!(text(&terminal, 1), "日");
        assert_eq!(halves(&terminal, 1), "LR.......");
        terminal.resize(4, 10);
        assert_eq!(text(&terminal, 0), "12345678日");
        assert_eq!(halves(&terminal, 0), "........LR");
    }

    #[test]
    fn growing_the_width_keeps_the_pairs() {
        let mut terminal = small(10, "日本");
        terminal.resize(4, 20);
        assert_eq!(halves(&terminal, 0), "LRLR................");
    }

    #[test]
    fn the_cursor_moves_by_cells_over_wide_characters() {
        let mut terminal = small(10, "日本");
        feed(&mut terminal, "\x1b[2D");
        assert_eq!(terminal.cursor(), (0, 2));
        feed(&mut terminal, "\x1b[C");
        assert_eq!(terminal.cursor(), (0, 3));
        feed(&mut terminal, "\x1b7\x1b[H\x1b8");
        assert_eq!(terminal.cursor(), (0, 3));
        feed(&mut terminal, "\x1b[6n");
        assert_eq!(terminal.take_replies(), b"\x1b[1;4R");
    }

    #[test]
    fn printing_a_wide_character_damages_only_its_row() {
        let mut terminal = small(10, "\r\n");
        terminal.clear_damage();
        feed(&mut terminal, "日");
        assert_eq!(terminal.damaged_rows().collect::<Vec<_>>(), [1]);
    }

    #[test]
    fn a_wide_character_survives_scrolling_and_line_editing() {
        let mut terminal = small(10, "日本\r\nx");
        feed(&mut terminal, "\x1b[1;1H\x1b[L");
        assert_eq!(halves(&terminal, 1), "LRLR......");
        feed(&mut terminal, "\x1b[M\x1b[S");
        for row in 0..4 {
            assert_no_lone_half(&terminal, row);
        }
    }

    // --- history and the view (H6.1) ---

    /// The text of one row of the view.
    fn view_text(terminal: &Terminal, row: usize) -> String {
        let text: String = (0..terminal.cols())
            .map(|col| terminal.view_cell(row, col).ch)
            .collect();
        text.trim_end().to_owned()
    }

    fn view(terminal: &Terminal) -> Vec<String> {
        (0..terminal.rows())
            .map(|row| view_text(terminal, row))
            .collect()
    }

    /// A terminal of 3 rows with the lines `l0` to `l9`: seven in the history and the last
    /// three on the screen.
    fn numbered() -> Terminal {
        let mut terminal = Terminal::new(3, 10);
        let lines: Vec<String> = (0..10).map(|n| format!("l{n}")).collect();
        feed(&mut terminal, &lines.join("\r\n"));
        terminal
    }

    #[test]
    fn clearing_the_history_keeps_the_screen_and_goes_back_to_the_live_view() {
        let mut terminal = numbered();
        terminal.scroll_to_top();
        assert!(terminal.display_offset() > 0);
        terminal.clear_history();
        assert_eq!(terminal.history_len(), 0);
        assert_eq!(terminal.display_offset(), 0);
        assert_eq!(terminal.view_cell(0, 0).ch, 'l');
        assert_eq!(terminal.view_cell(0, 1).ch, '7');
    }

    #[test]
    fn rows_that_leave_by_the_top_are_kept_in_order() {
        let mut terminal = Terminal::new(3, 10);
        feed(&mut terminal, "a\r\nb\r\nc\r\nd\r\ne");
        assert_eq!(terminal.history_len(), 2);
        terminal.scroll_to_top();
        assert_eq!(view(&terminal), ["a", "b", "c"]);
        terminal.scroll_to_bottom();
        assert_eq!(view(&terminal), ["c", "d", "e"]);
    }

    #[test]
    fn index_next_line_and_scroll_up_keep_rows_too() {
        let mut terminal = Terminal::new(3, 10);
        feed(&mut terminal, "a\r\nb\r\nc\x1bD");
        assert_eq!(terminal.history_len(), 1, "IND at the bottom");
        feed(&mut terminal, "\x1bE");
        assert_eq!(terminal.history_len(), 2, "NEL at the bottom");
        feed(&mut terminal, "\x1b[2S");
        assert_eq!(terminal.history_len(), 4, "SU of two rows");
    }

    #[test]
    fn a_scroll_bigger_than_the_screen_keeps_only_the_screen() {
        let mut terminal = Terminal::new(3, 10);
        feed(&mut terminal, "a\r\nb\r\nc\x1b[9S");
        assert_eq!(terminal.history_len(), 3);
    }

    #[test]
    fn a_partial_region_and_the_alternate_screen_keep_nothing() {
        let mut terminal = Terminal::new(4, 10);
        feed(&mut terminal, "\x1b[1;3r\x1b[3;1Ha\r\nb\r\nc\r\nd");
        assert_eq!(
            terminal.history_len(),
            0,
            "the region ends above the bottom"
        );
        let mut terminal = Terminal::new(4, 10);
        feed(&mut terminal, "\x1b[2;4r\x1b[4;1Ha\r\nb\r\nc");
        assert_eq!(terminal.history_len(), 0, "the region starts below the top");
        let mut terminal = Terminal::new(3, 10);
        feed(&mut terminal, "\x1b[?1049ha\r\nb\r\nc\r\nd\r\ne\x1b[?1049l");
        assert_eq!(terminal.history_len(), 0, "the alternate screen");
    }

    #[test]
    fn a_stored_row_keeps_its_cells_and_styles_and_loses_its_trailing_blanks() {
        let mut terminal = Terminal::new(2, 20);
        feed(&mut terminal, "\x1b[31mred\x1b[0m  x\r\n\r\n\r\n");
        terminal.scroll_to_top();
        assert_eq!(view_text(&terminal, 0), "red  x");
        assert_ne!(terminal.view_cell(0, 0).style, 0, "the style stays");
        assert_eq!(terminal.view_cell(0, 5).ch, 'x');
        assert_eq!(terminal.view_cell(0, 6), Cell::BLANK);
        assert_eq!(terminal.view_cell(0, 19), Cell::BLANK);
        assert_eq!(terminal.view_cell(0, 3).style, 0);
    }

    #[test]
    fn the_cap_keeps_the_last_rows_and_zero_keeps_none() {
        let mut terminal = numbered();
        terminal.set_scrollback_lines(3);
        assert_eq!(
            terminal.history_len(),
            3,
            "lowering drops the oldest at once"
        );
        terminal.scroll_to_top();
        assert_eq!(view(&terminal), ["l4", "l5", "l6"]);
        terminal.scroll_to_bottom();
        terminal.set_scrollback_lines(100);
        assert_eq!(terminal.history_len(), 3, "raising adds nothing");
        feed(&mut terminal, "\r\nl10\r\nl11");
        assert_eq!(terminal.history_len(), 5);
        terminal.set_scrollback_lines(0);
        assert_eq!(terminal.history_len(), 0);
        feed(&mut terminal, "\r\nl12\r\nl13");
        assert_eq!(terminal.history_len(), 0, "zero keeps nothing");
        assert_eq!(terminal.scrollback_lines(), 0);
        assert!(!terminal.scroll_up(1));
    }

    #[test]
    fn the_limit_in_bytes_keeps_the_last_rows_and_zero_keeps_none() {
        let mut terminal = numbered();
        assert_eq!(terminal.scrollback_limit(), DEFAULT_SCROLLBACK_LIMIT);
        let bytes = terminal.history_bytes();
        assert!(bytes > 0 && bytes < 1000, "{bytes} bytes");
        terminal.set_scrollback_limit(bytes / 2);
        assert!(
            terminal.history_len() < 7,
            "lowering drops the oldest at once"
        );
        assert!(terminal.history_bytes() <= bytes / 2);
        let kept = terminal.history_len();
        terminal.set_scrollback_limit(DEFAULT_SCROLLBACK_LIMIT);
        assert_eq!(terminal.history_len(), kept, "raising adds nothing");
        terminal.set_scrollback_limit(0);
        assert_eq!((terminal.history_len(), terminal.history_bytes()), (0, 0));
        feed(&mut terminal, "\r\nl12\r\nl13");
        assert_eq!(terminal.history_len(), 0, "zero keeps nothing");
        assert!(!terminal.scroll_up(1));
    }

    #[test]
    fn lowering_the_limit_keeps_the_view_inside_the_history() {
        let mut terminal = numbered();
        terminal.scroll_to_top();
        assert!(terminal.display_offset() > 0);
        terminal.set_scrollback_limit(0);
        assert_eq!(terminal.display_offset(), 0);
        assert_eq!(view(&terminal), ["l7", "l8", "l9"]);
    }

    #[test]
    fn clearing_the_scrollback_gives_back_its_bytes() {
        let mut terminal = numbered();
        assert!(terminal.history_bytes() > 0);
        feed(&mut terminal, "\x1b[3J");
        assert_eq!(terminal.history_bytes(), 0);
    }

    #[test]
    fn the_default_cap_is_ten_thousand_rows() {
        let mut terminal = Terminal::new(3, 10);
        assert_eq!(terminal.scrollback_lines(), DEFAULT_SCROLLBACK_LINES);
        let lines = "x\r\n".repeat(DEFAULT_SCROLLBACK_LINES + 50);
        feed(&mut terminal, &lines);
        assert_eq!(terminal.history_len(), DEFAULT_SCROLLBACK_LINES);
    }

    #[test]
    fn clearing_the_scrollback_and_a_reset_empty_the_history() {
        for clear in ["\x1b[3J", "\x1bc"] {
            let mut terminal = numbered();
            terminal.scroll_up(3);
            feed(&mut terminal, clear);
            assert_eq!(terminal.history_len(), 0, "{clear:?}");
            assert_eq!(terminal.display_offset(), 0, "{clear:?}");
        }
        let mut terminal = numbered();
        feed(&mut terminal, "\x1b[2J");
        assert_eq!(
            terminal.history_len(),
            7,
            "clearing the screen keeps the history"
        );
    }

    #[test]
    fn the_view_shows_the_history_followed_by_the_screen() {
        let mut terminal = numbered();
        assert_eq!(view(&terminal), ["l7", "l8", "l9"]);
        assert!(terminal.scroll_up(2));
        assert_eq!(terminal.display_offset(), 2);
        assert_eq!(view(&terminal), ["l5", "l6", "l7"]);
        assert!(terminal.scroll_up(1));
        assert_eq!(view(&terminal), ["l4", "l5", "l6"]);
        assert!(terminal.scroll_to_top());
        assert_eq!(terminal.display_offset(), 7);
        assert_eq!(view(&terminal), ["l0", "l1", "l2"]);
        assert!(terminal.scroll_down(1));
        assert_eq!(view(&terminal), ["l1", "l2", "l3"]);
    }

    #[test]
    fn the_actions_stop_at_both_ends_and_damage_only_when_they_move() {
        let mut terminal = numbered();
        terminal.clear_damage();
        assert!(!terminal.scroll_down(5), "already at the bottom");
        assert!(!terminal.scroll_to_bottom());
        assert!(damaged(&terminal).is_empty());
        assert!(terminal.scroll_up(1_000));
        assert_eq!(terminal.display_offset(), 7, "clamped to the history");
        assert_eq!(damaged(&terminal), [0, 1, 2]);
        terminal.clear_damage();
        assert!(!terminal.scroll_up(1), "already at the top");
        assert!(!terminal.scroll_to_top());
        assert!(damaged(&terminal).is_empty());
        assert!(terminal.scroll_down(1_000));
        assert_eq!(terminal.display_offset(), 0);
    }

    #[test]
    fn a_stored_row_is_wrapped_at_the_width_of_the_screen() {
        let mut terminal = Terminal::new(3, 10);
        feed(&mut terminal, "0123456789\r\n\r\n\r\n\r\n");
        terminal.resize(3, 4);
        terminal.scroll_to_top();
        assert_eq!(view_text(&terminal, 0), "0123");
        // A wide character that does not fit goes whole to the next row.
        let mut terminal = Terminal::new(2, 6);
        feed(&mut terminal, "abcd\u{6f22}\r\nx\r\ny");
        terminal.resize(2, 5);
        terminal.scroll_to_top();
        assert_eq!(terminal.view_cell(0, 3).ch, 'd');
        assert_ne!(terminal.view_cell(0, 4).flags & Cell::WRAP_PAD, 0);
        assert_eq!(terminal.view_cell(1, 0).ch, '\u{6f22}');
    }

    #[test]
    fn a_view_that_follows_keeps_following() {
        let mut terminal = numbered();
        feed(&mut terminal, "\r\nl10");
        assert_eq!(terminal.display_offset(), 0);
        assert_eq!(view(&terminal), ["l8", "l9", "l10"]);
    }

    #[test]
    fn a_view_scrolled_back_does_not_move_with_new_output() {
        let mut terminal = numbered();
        terminal.scroll_up(3);
        let before = view(&terminal);
        assert_eq!(before, ["l4", "l5", "l6"]);
        feed(&mut terminal, "\r\nl10\r\nl11");
        assert_eq!(terminal.display_offset(), 5, "one more for every new row");
        assert_eq!(view(&terminal), before);
        // Output that does not scroll leaves the offset alone.
        feed(&mut terminal, "\x1b[1;1Hzz");
        assert_eq!(terminal.display_offset(), 5);
        assert_eq!(view(&terminal), before);
    }

    #[test]
    fn a_full_history_keeps_the_offset_inside_it() {
        let mut terminal = numbered();
        terminal.set_scrollback_lines(7);
        terminal.scroll_to_top();
        assert_eq!(view(&terminal), ["l0", "l1", "l2"]);
        feed(&mut terminal, "\r\nl10");
        assert_eq!(terminal.history_len(), 7);
        assert_eq!(
            terminal.display_offset(),
            7,
            "clamped, not past the history"
        );
        assert_eq!(view(&terminal), ["l1", "l2", "l3"], "the oldest row went");
    }

    #[test]
    fn lowering_the_cap_keeps_the_offset_inside_the_history() {
        let mut terminal = numbered();
        terminal.scroll_to_top();
        terminal.set_scrollback_lines(2);
        assert_eq!(terminal.display_offset(), 2);
        assert_eq!(view(&terminal), ["l5", "l6", "l7"]);
    }

    #[test]
    fn the_alternate_screen_has_no_history_to_look_at() {
        let mut terminal = numbered();
        terminal.scroll_up(4);
        feed(&mut terminal, "\x1b[?1049h");
        assert_eq!(
            terminal.display_offset(),
            0,
            "entering goes back to the screen"
        );
        assert!(!terminal.scroll_up(1));
        assert!(!terminal.scroll_to_top());
        assert_eq!(terminal.display_offset(), 0);
        feed(&mut terminal, "\x1b[?1049l");
        assert_eq!(terminal.history_len(), 7, "the history is as it was");
        assert_eq!(terminal.display_offset(), 0);
        assert!(terminal.scroll_up(1));
    }

    #[test]
    fn a_change_of_the_live_screen_redraws_every_row_when_the_view_is_back() {
        let mut terminal = numbered();
        terminal.scroll_up(2);
        terminal.clear_damage();
        assert!(damaged(&terminal).is_empty());
        feed(&mut terminal, "\x1b[2;1Hx");
        assert_eq!(damaged(&terminal), [0, 1, 2]);
        terminal.clear_damage();
        terminal.scroll_to_bottom();
        terminal.clear_damage();
        feed(&mut terminal, "\x1b[2;1Hy");
        assert_eq!(
            damaged(&terminal),
            [1],
            "following the screen damages the row"
        );
    }

    #[test]
    fn shrinking_the_screen_sends_the_top_rows_to_the_history() {
        let mut terminal = Terminal::new(4, 10);
        feed(&mut terminal, "a\r\nb\r\nc\r\nd");
        terminal.resize(2, 10);
        assert_eq!(terminal.history_len(), 2);
        assert_eq!(view(&terminal), ["c", "d"]);
        terminal.scroll_to_top();
        assert_eq!(view(&terminal), ["a", "b"]);
    }

    #[test]
    fn shrinking_with_the_alternate_screen_open_keeps_the_rows_of_the_normal_one() {
        let mut terminal = Terminal::new(4, 10);
        feed(&mut terminal, "a\r\nb\r\nc\r\nd\x1b[?1049hvim");
        terminal.resize(2, 10);
        assert_eq!(
            terminal.history_len(),
            2,
            "from the normal screen, not vim's"
        );
        feed(&mut terminal, "\x1b[?1049l");
        terminal.scroll_to_top();
        assert_eq!(view_text(&terminal, 0), "a");
    }

    #[test]
    fn resizing_keeps_the_offset_inside_the_history() {
        let mut terminal = numbered();
        terminal.scroll_up(3);
        terminal.resize(5, 10);
        assert!(terminal.display_offset() <= terminal.history_len());
    }

    #[test]
    fn bracketed_paste_is_a_mode_that_esc_c_resets_and_screens_leave_alone() {
        let mut terminal = Terminal::new(4, 20);
        assert!(!terminal.input_modes().bracketed_paste);
        feed(&mut terminal, "\x1b[?2004h");
        assert!(terminal.input_modes().bracketed_paste);
        feed(&mut terminal, "\x1b[?1049h");
        assert!(terminal.input_modes().bracketed_paste);
        feed(&mut terminal, "\x1b[?1049l");
        assert!(terminal.input_modes().bracketed_paste);
        terminal.clear_damage();
        feed(&mut terminal, "\x1b[?2004l");
        assert!(!terminal.input_modes().bracketed_paste);
        assert_eq!(terminal.damaged_rows().count(), 0);
        feed(&mut terminal, "\x1b[?2004h\x1bc");
        assert!(!terminal.input_modes().bracketed_paste);
    }

    // --- kitty keyboard protocol (H3.5) ---

    fn keyboard_flags(terminal: &Terminal) -> u8 {
        terminal.input_modes().keyboard_flags
    }

    #[test]
    fn the_keyboard_query_reports_the_flags() {
        assert_eq!(replies("\x1b[?u"), "\x1b[?0u");
        assert_eq!(replies("\x1b[>1u\x1b[?u"), "\x1b[?1u");
        // Only the bits the terminal implements are reported.
        assert_eq!(replies("\x1b[>31u\x1b[?u"), "\x1b[?1u");
        assert_eq!(replies("\x1b[>5u\x1b[?u"), "\x1b[?1u");
        assert_eq!(replies("\x1b[>4u\x1b[?u"), "\x1b[?0u");
    }

    #[test]
    fn keyboard_flags_are_pushed_popped_and_set() {
        let mut terminal = term("\x1b[>1u");
        assert_eq!(keyboard_flags(&terminal), 1);
        feed(&mut terminal, "\x1b[>u");
        assert_eq!(keyboard_flags(&terminal), 0);
        feed(&mut terminal, "\x1b[<u");
        assert_eq!(keyboard_flags(&terminal), 1);
        feed(&mut terminal, "\x1b[<u");
        assert_eq!(keyboard_flags(&terminal), 0);
        // Popping more than there are leaves no flags.
        feed(&mut terminal, "\x1b[>1u\x1b[>1u\x1b[<9u");
        assert_eq!(keyboard_flags(&terminal), 0);
        // `=`: replace (default), add and remove.
        feed(&mut terminal, "\x1b[=1u");
        assert_eq!(keyboard_flags(&terminal), 1);
        feed(&mut terminal, "\x1b[=1;3u");
        assert_eq!(keyboard_flags(&terminal), 0);
        feed(&mut terminal, "\x1b[=1;2u");
        assert_eq!(keyboard_flags(&terminal), 1);
        feed(&mut terminal, "\x1b[=0;1u");
        assert_eq!(keyboard_flags(&terminal), 0);
    }

    #[test]
    fn what_claude_code_sends_turns_the_protocol_on_and_off() {
        // On start: pop whatever was there, push 5 (1 | 4) and modifyOtherKeys, which is
        // ignored. On exit: pop and turn modifyOtherKeys off.
        let mut terminal = term("\x1b[<u\x1b[>5u\x1b[>4;2m");
        assert_eq!(keyboard_flags(&terminal), 1);
        feed(&mut terminal, "\x1b[<u\x1b[>4m");
        assert_eq!(keyboard_flags(&terminal), 0);
        assert_eq!(text(&terminal, 0), "");
    }

    #[test]
    fn the_protocol_does_not_touch_the_screen() {
        let mut terminal = term("ab");
        terminal.clear_damage();
        feed(&mut terminal, "\x1b[>1u\x1b[=1;2u\x1b[?u\x1b[<u");
        assert_eq!(terminal.cursor(), (0, 2));
        assert_eq!(text(&terminal, 0), "ab");
        assert_eq!(terminal.damaged_rows().count(), 0);
    }

    #[test]
    fn csi_u_alone_still_restores_the_cursor() {
        let terminal = term("\x1b[3;5H\x1b[s\x1b[10;10H\x1b[u");
        assert_eq!(terminal.cursor(), (2, 4));
        assert_eq!(keyboard_flags(&terminal), 0);
    }

    #[test]
    fn each_screen_has_its_own_keyboard_flags() {
        let mut terminal = term("\x1b[>1u\x1b[?1049h");
        assert_eq!(
            keyboard_flags(&terminal),
            0,
            "the alternate screen starts without"
        );
        feed(&mut terminal, "\x1b[>1u");
        assert_eq!(keyboard_flags(&terminal), 1);
        feed(&mut terminal, "\x1b[?1049l");
        assert_eq!(
            keyboard_flags(&terminal),
            1,
            "the normal screen keeps its flags"
        );
        feed(&mut terminal, "\x1b[<u\x1b[?1049h\x1b[?1049l");
        assert_eq!(keyboard_flags(&terminal), 0);

        // A program that leaves the alternate screen without popping does not leave its
        // flags on the shell.
        let mut terminal = term("\x1b[?1049h\x1b[>1u\x1b[?1049l");
        assert_eq!(keyboard_flags(&terminal), 0);
        // And entering again starts without them.
        feed(&mut terminal, "\x1b[?1049h");
        assert_eq!(keyboard_flags(&terminal), 0);
    }

    #[test]
    fn a_reset_clears_the_keyboard_flags_of_both_screens() {
        let mut terminal = term("\x1b[>1u\x1b[?1049h\x1b[>1u\x1bc");
        assert_eq!(keyboard_flags(&terminal), 0);
        feed(&mut terminal, "\x1b[<u");
        assert_eq!(keyboard_flags(&terminal), 0);
        assert_eq!(replies("\x1b[>1u\x1bc\x1b[?u"), "\x1b[?0u");
    }

    // --- synchronized output (?2026) ---

    #[test]
    fn synchronized_updates_start_and_end_with_mode_2026() {
        let mut terminal = Terminal::new(24, 80);
        assert!(!terminal.synchronized());
        feed(&mut terminal, "\x1b[?2026h");
        assert!(terminal.synchronized());
        feed(&mut terminal, "\x1b[?2026l");
        assert!(!terminal.synchronized());
    }

    #[test]
    fn a_reset_ends_a_synchronized_update_and_switching_screens_does_not() {
        assert!(!term("\x1b[?2026h\x1bc").synchronized());
        assert!(term("\x1b[?2026h\x1b[?1049h").synchronized());
        assert!(term("\x1b[?1049h\x1b[?2026h\x1b[?1049l").synchronized());
    }

    #[test]
    fn a_synchronized_update_keeps_damaging_rows() {
        let mut terminal = term("\x1b[?2026h");
        terminal.clear_damage();
        feed(&mut terminal, "a\r\nb");
        assert_eq!(terminal.damaged_rows().collect::<Vec<_>>(), [0, 1]);
    }

    // --- DECRQM ---

    /// The private modes DECRQM reports, all of them set by `h` and reset by `l`.
    const REPORTED_MODES: [u16; 17] = [
        1, 5, 6, 7, 25, 40, 47, 1000, 1002, 1003, 1004, 1006, 1007, 1047, 1049, 2004, 2026,
    ];

    #[test]
    fn decrqm_reports_each_private_mode_set_and_reset() {
        for mode in REPORTED_MODES {
            assert_eq!(
                replies(&format!("\x1b[?{mode}h\x1b[?{mode}$p")),
                format!("\x1b[?{mode};1$y"),
                "?{mode} set"
            );
            assert_eq!(
                replies(&format!("\x1b[?{mode}h\x1b[?{mode}l\x1b[?{mode}$p")),
                format!("\x1b[?{mode};2$y"),
                "?{mode} reset"
            );
        }
    }

    #[test]
    fn decrqm_reports_the_defaults() {
        assert_eq!(replies("\x1b[?7$p"), "\x1b[?7;1$y");
        assert_eq!(replies("\x1b[?25$p"), "\x1b[?25;1$y");
        assert_eq!(replies("\x1b[?1007$p"), "\x1b[?1007;1$y");
        assert_eq!(replies("\x1b[?2026$p"), "\x1b[?2026;2$y");
        assert_eq!(replies("\x1b[?2004$p"), "\x1b[?2004;2$y");
    }

    #[test]
    fn decrqm_answers_zero_for_modes_it_does_not_keep() {
        for mode in [3, 12, 1048, 2027, 9999] {
            assert_eq!(
                replies(&format!("\x1b[?{mode}$p")),
                format!("\x1b[?{mode};0$y")
            );
        }
    }

    #[test]
    fn decrqm_for_ansi_modes_reports_only_lnm() {
        assert_eq!(replies("\x1b[20$p"), "\x1b[20;2$y");
        assert_eq!(replies("\x1b[20h\x1b[20$p"), "\x1b[20;1$y");
        assert_eq!(replies("\x1b[4$p"), "\x1b[4;0$y");
    }

    #[test]
    fn decrqm_with_several_parameters_is_not_answered_and_changes_nothing() {
        assert_eq!(replies("\x1b[?1;2$p"), "");
        let terminal = term("ab\x1b[?2026$p");
        assert_eq!(terminal.cursor(), (0, 2));
        assert_eq!(text(&terminal, 0), "ab");
    }

    // --- XTSAVE and XTRESTORE ---

    #[test]
    fn xtrestore_puts_back_the_modes_xtsave_kept() {
        // As fzf does with wrapping: save, turn off, restore.
        assert_eq!(replies("\x1b[?7s\x1b[?7l\x1b[?7r\x1b[?7$p"), "\x1b[?7;1$y");
        assert_eq!(
            replies("\x1b[?7l\x1b[?7s\x1b[?7h\x1b[?7r\x1b[?7$p"),
            "\x1b[?7;2$y"
        );
        // Several modes at once, and saving again replaces what was kept.
        let terminal = term(
            "\x1b[?2004;1004s\x1b[?2004h\x1b[?2004s\x1b[?2004;1004h\x1b[?2004l\x1b[?2004;1004r",
        );
        let modes = terminal.input_modes();
        assert!(modes.bracketed_paste);
        assert!(!modes.focus_reporting);
    }

    #[test]
    fn xtrestore_of_a_mode_never_saved_changes_nothing() {
        assert_eq!(replies("\x1b[?7l\x1b[?7r\x1b[?7$p"), "\x1b[?7;2$y");
        // A reset forgets what was saved.
        assert_eq!(
            replies("\x1b[?2004s\x1bc\x1b[?2004h\x1b[?2004r\x1b[?2004$p"),
            "\x1b[?2004;1$y"
        );
    }

    #[test]
    fn xtrestore_brings_back_the_screen_and_the_cursor() {
        let mut terminal = term("\x1b[?25s\x1b[?1049s\x1b[?25l\x1b[?1049h");
        assert!(!terminal.cursor_visible());
        feed(&mut terminal, "\x1b[?25;1049r");
        assert!(terminal.cursor_visible());
        assert_eq!(replies_of(&mut terminal, "\x1b[?1049$p"), "\x1b[?1049;2$y");
    }

    fn replies_of(terminal: &mut Terminal, input: &str) -> String {
        feed(terminal, input);
        String::from_utf8(terminal.take_replies()).unwrap()
    }

    // --- unsupported sequences are logged ---

    fn unsupported_in(input: &str) -> Vec<String> {
        unsupported::tests::recorded(|| {
            term(input);
        })
    }

    #[test]
    fn unsupported_sequences_are_logged_in_a_readable_form() {
        assert_eq!(
            unsupported_in(concat!(
                "\x1b[?2027h",       // unknown private mode
                "\x1b[4l",           // unknown ANSI mode
                "\x1b[?6n",          // DECXCPR
                "\x1b[>4;1m",        // xterm modifyOtherKeys
                "\x1b[3 x",          // unknown intermediate
                "\x1b[2;3:4z",       // unknown action, subparameters
                "\x1b]4;1;?\x07",    // palette query
                "\x1b]9;done\x1b\\", // notification
                "\x1b#3",            // double height
                "\x1b(A",            // British charset
                "\x1bP+q544e\x1b\\", // XTGETTCAP
            )),
            [
                "CSI ? 2027 h",
                "CSI 4 l",
                "CSI ? 6 n",
                "CSI > 4;1 m",
                "CSI 3 SP x",
                "CSI 2;3:4 z",
                "OSC 4 ?",
                "OSC 9",
                "ESC # 3",
                "ESC ( A",
                "DCS + q",
            ]
        );
    }

    #[test]
    fn supported_sequences_are_not_logged() {
        assert!(
            unsupported_in(concat!(
                "a\x1b[1;31mb\x1b[0m",
                "\x1b]2;title\x07\x1b]11;?\x07",
                "\x1b[?2004h\x1b[?2026h\x1b[?2026l\x1b[?1h\x1b=",
                "\x1b[6n\x1b[>c\x1b[6 q\x1b(0\x1b(B\x1b7\x1b8",
                "\x1b[?7s\x1b[?7l\x1b[?7r",
            ))
            .is_empty()
        );
    }

    #[test]
    fn the_text_of_an_osc_is_never_logged() {
        let logged = unsupported_in("\x1b]9;file://host/home/secret\x07\x1b]52;c;c2VjcmV0\x07");
        assert_eq!(logged, ["OSC 9", "OSC 52"]);
    }

    #[test]
    fn without_a_subscriber_nothing_is_formatted() {
        let before = unsupported::tests::formats();
        term("\x1b[?2027h\x1b]9;done\x07\x1b#3");
        assert_eq!(unsupported::tests::formats(), before);
    }

    // --- Prompt marks, OSC 133 (H10.5) ---

    const A: &str = "\x1b]133;A\x1b\\";
    const C: &str = "\x1b]133;C\x1b\\";

    fn marks(terminal: &Terminal, row: usize) -> u16 {
        terminal.grid().cell(row, 0).flags & Cell::MARKS
    }

    #[test]
    fn osc_133_marks_the_row_of_the_cursor() {
        let terminal = term(&format!("{A}$ ls\r\n{C}out\r\n{A}$ "));
        assert_eq!(marks(&terminal, 0), Cell::PROMPT);
        // The command printed nothing new on its row: C then A land on the same one.
        assert_eq!(marks(&terminal, 1), Cell::OUTPUT);
        assert_eq!(marks(&terminal, 2), Cell::PROMPT);
        assert_eq!(marks(&terminal, 3), 0);
        // In the middle of a row, it is still the row that is marked.
        let terminal = term(&format!("abc{A}"));
        assert_eq!(marks(&terminal, 0), Cell::PROMPT);
        assert_eq!(terminal.grid().cell(0, 3).flags, 0);
    }

    #[test]
    fn at_a_prompt_a_new_width_erases_it_for_the_shell_to_draw_again() {
        let mut terminal = Terminal::new(6, 20);
        feed(
            &mut terminal,
            &format!("{A}$ ls\r\n{C}out\r\n{A}~/some/dir $ "),
        );
        terminal.resize(6, 10);
        // What came before stays, re-wrapped; the prompt is gone, its mark kept, and the
        // cursor is where it starts.
        assert_eq!(text(&terminal, 0), "$ ls");
        assert_eq!(text(&terminal, 1), "out");
        assert_eq!(text(&terminal, 2), "");
        assert_eq!(text(&terminal, 3), "");
        assert_eq!(marks(&terminal, 2), Cell::PROMPT);
        assert_eq!(terminal.cursor(), (2, 0));
    }

    #[test]
    fn the_cursor_is_left_as_far_below_the_prompt_as_the_shell_believes() {
        // A prompt of two rows: the shell goes back up one before drawing it again.
        let mut terminal = Terminal::new(6, 20);
        feed(&mut terminal, &format!("out\r\n{A}~/some/dir\r\n$ typed"));
        terminal.resize(6, 30);
        assert_eq!(text(&terminal, 1), "");
        assert_eq!(text(&terminal, 2), "");
        assert_eq!(terminal.cursor(), (2, 0));
        // On the last row there is no row below: the screen goes up one.
        let mut terminal = Terminal::new(3, 20);
        feed(&mut terminal, &format!("out\r\nmore\r\n{A}~/dir\r\n$ "));
        assert_eq!(terminal.cursor(), (2, 2));
        terminal.resize(3, 30);
        assert_eq!(text(&terminal, 0), "more");
        assert_eq!(marks(&terminal, 0), 0);
        assert_eq!(text(&terminal, 1), "");
        assert_eq!(marks(&terminal, 1), Cell::PROMPT);
        assert_eq!(terminal.cursor(), (2, 0));
    }

    #[test]
    fn a_running_command_or_a_new_height_keeps_the_screen_as_it_is() {
        // A command runs: its output is not erased.
        let mut terminal = Terminal::new(6, 20);
        feed(&mut terminal, &format!("{A}$ ls\r\n{C}output"));
        terminal.resize(6, 10);
        assert_eq!(text(&terminal, 1), "output");
        // Without marks there is no prompt to find.
        let mut terminal = term("$ plain");
        terminal.resize(24, 40);
        assert_eq!(text(&terminal, 0), "$ plain");
        // Only the height changes: nothing re-wraps, the shell keeps its rows.
        let mut terminal = Terminal::new(6, 20);
        feed(&mut terminal, &format!("{A}$ "));
        terminal.resize(8, 20);
        assert_eq!(text(&terminal, 0), "$");
        assert_eq!(terminal.cursor(), (0, 2));
    }

    #[test]
    fn the_end_marks_and_extra_parameters_are_accepted() {
        let terminal = term("\x1b]133;B\x07\x1b]133;D;0\x07\x1b]133;D\x07");
        assert_eq!(marks(&terminal, 0), 0);
        let terminal = term("\x1b]133;A;aid=7;cl=m\x07");
        assert_eq!(marks(&terminal, 0), Cell::PROMPT);
        assert!(
            unsupported_in("\x1b]133;A\x07\x1b]133;B\x07\x1b]133;C\x07\x1b]133;D;1\x07").is_empty()
        );
    }

    #[test]
    fn the_alternate_screen_is_not_marked() {
        let mut terminal = term(&format!("\x1b[?1049h{A}"));
        assert_eq!(marks(&terminal, 0), 0);
        feed(&mut terminal, "\x1b[?1049l");
        assert_eq!(marks(&terminal, 0), 0);
    }

    #[test]
    fn writing_and_erasing_part_of_the_row_keeps_its_mark() {
        for redraw in [
            "abc",
            "\r\x1b[K",
            "\r\x1b[2K",
            "\x1b[1K",
            "\r\x1b[J",
            "\x1b[1J",
            "\r\x1b[3@",
            "\r\x1b[3P",
            "\r\x1b[3X",
            "\r\x1b[J$ again",
        ] {
            let terminal = term(&format!("{A}$ prompt{redraw}"));
            assert_eq!(marks(&terminal, 0), Cell::PROMPT, "{redraw:?}");
        }
        // The marks of other rows are kept too.
        let terminal = term(&format!("{A}one\r\n{C}two\x1b[H\x1b[J"));
        assert_eq!(
            (marks(&terminal, 0), marks(&terminal, 1)),
            (Cell::PROMPT, Cell::OUTPUT)
        );
    }

    #[test]
    fn erasing_the_whole_screen_or_a_reset_drops_the_marks() {
        for clear in ["\x1b[2J", "\x1b[H\x1b[2J\x1b[3J", "\x1bc"] {
            let terminal = term(&format!("{A}$ x\r\n{C}out{clear}"));
            assert_eq!(
                (marks(&terminal, 0), marks(&terminal, 1)),
                (0, 0),
                "{clear:?}"
            );
        }
    }

    /// `count` commands, each a prompt `$ cmdN` and three rows of output, and a last empty
    /// prompt, on a screen of 5 rows: block `n` starts at line `4 * n`.
    fn commands(count: usize) -> Terminal {
        let mut terminal = Terminal::new(5, 20);
        for n in 0..count {
            feed(
                &mut terminal,
                &format!("{A}$ cmd{n}\r\n{C}out{n}a\r\nout{n}b\r\nout{n}c\r\n"),
            );
        }
        feed(&mut terminal, &format!("{A}$ "));
        terminal
    }

    #[test]
    fn jump_to_prompt_goes_back_and_forth() {
        let mut terminal = commands(6);
        assert_eq!(view_text(&terminal, 0), "$ cmd5");
        assert!(terminal.jump_to_prompt(-1));
        assert_eq!(view_text(&terminal, 0), "$ cmd4");
        assert!(terminal.jump_to_prompt(-2));
        assert_eq!(view_text(&terminal, 0), "$ cmd2");
        assert!(terminal.jump_to_prompt(1));
        assert_eq!(view_text(&terminal, 0), "$ cmd3");
        // Past the first prompt: the first one.
        assert!(terminal.jump_to_prompt(-100));
        assert_eq!(view_text(&terminal, 0), "$ cmd0");
        assert!(!terminal.jump_to_prompt(-1), "nothing above the first");
        // The last prompts cannot go to the top: back to the live screen.
        assert!(terminal.jump_to_prompt(5));
        assert_eq!(terminal.display_offset(), 0);
        assert_eq!(view_text(&terminal, 4), "$");
        assert!(!terminal.jump_to_prompt(1), "nothing below");
    }

    #[test]
    fn without_marks_or_on_the_alternate_screen_nothing_jumps() {
        let mut terminal = Terminal::new(3, 10);
        feed(&mut terminal, &"line\r\n".repeat(20));
        assert!(!terminal.jump_to_prompt(-1));
        let mut terminal = commands(6);
        feed(&mut terminal, "\x1b[?1049h");
        assert!(!terminal.jump_to_prompt(-1));
        assert!(!terminal.select_command_output(None));
    }

    #[test]
    fn the_marks_survive_the_compressed_history() {
        // Far more than a block of history (128 rows).
        let mut terminal = commands(100);
        assert!(terminal.jump_to_prompt(-1000));
        assert_eq!(view_text(&terminal, 0), "$ cmd0");
        assert!(terminal.jump_to_prompt(50));
        assert_eq!(view_text(&terminal, 0), "$ cmd50");
    }

    #[test]
    fn the_marks_follow_their_line_through_a_reflow() {
        let mut terminal = commands(6);
        terminal.resize(5, 4);
        // `$ cmdN` is cut in two rows of 4; the mark stays on the first, so each jump
        // shows both halves.
        for _ in 0..3 {
            assert!(terminal.jump_to_prompt(-1));
            assert_eq!(view_text(&terminal, 0), "$ cm");
            assert!(
                view_text(&terminal, 1).starts_with('d'),
                "{}",
                view_text(&terminal, 1)
            );
        }
        terminal.resize(5, 30);
        assert!(terminal.jump_to_prompt(-1));
        assert!(view_text(&terminal, 0).starts_with("$ cmd"));
    }

    fn selected(terminal: &mut Terminal, row: Option<usize>) -> Option<String> {
        terminal
            .select_command_output(row)
            .then(|| terminal.selection_text())
            .flatten()
    }

    #[test]
    fn the_output_under_the_pointer_is_selected() {
        let mut terminal = commands(6);
        let out5 = Some("out5a\nout5b\nout5c".to_owned());
        // On the screen: `$ cmd5`, its three rows of output and the last prompt.
        assert_eq!(selected(&mut terminal, Some(2)), out5);
        assert_eq!(selected(&mut terminal, Some(0)), out5, "on its prompt");
        // Scrolled back to another command.
        assert!(terminal.jump_to_prompt(-3));
        assert_eq!(
            selected(&mut terminal, Some(3)).as_deref(),
            Some("out2a\nout2b\nout2c")
        );
    }

    #[test]
    fn without_a_pointer_or_output_the_last_output_is_selected() {
        let mut terminal = commands(3);
        let out2 = Some("out2a\nout2b\nout2c".to_owned());
        assert_eq!(selected(&mut terminal, None), out2);
        // The last prompt has no command yet.
        assert_eq!(selected(&mut terminal, Some(4)), out2);
        // A command without output: C and the next A on the same row.
        feed(&mut terminal, &format!("true\r\n{C}{A}$ "));
        assert_eq!(selected(&mut terminal, Some(4)), out2);
    }

    #[test]
    fn blank_rows_at_the_end_of_the_output_are_left_out() {
        let mut terminal = Terminal::new(10, 20);
        feed(
            &mut terminal,
            &format!("{A}$ x\r\n{C}one\r\n\r\ntwo\r\n\r\n\r\n{A}$ "),
        );
        assert_eq!(selected(&mut terminal, None).as_deref(), Some("one\n\ntwo"));
    }

    #[test]
    fn nothing_is_selected_without_marks() {
        let mut terminal = term("just\r\ntext\r\n");
        assert!(!terminal.select_command_output(None));
        assert!(!terminal.select_command_output(Some(0)));
        assert!(!terminal.has_selection());
    }

    // --- Current directory, OSC 7 (H10.3) ---

    fn directory(input: &str) -> Option<(String, PathBuf)> {
        term(input)
            .current_directory()
            .map(|dir| (dir.host.clone(), dir.path.clone()))
    }

    fn local(path: &str) -> Option<(String, PathBuf)> {
        Some((String::new(), PathBuf::from(path)))
    }

    #[test]
    fn osc_7_sets_the_current_directory() {
        assert_eq!(directory(""), None);
        assert_eq!(
            directory("\x1b]7;file://mac.local/Users/me\x1b\\"),
            Some(("mac.local".into(), PathBuf::from("/Users/me")))
        );
        assert_eq!(directory("\x1b]7;file:///tmp\x07"), local("/tmp"));
        // The last one wins.
        assert_eq!(
            directory("\x1b]7;file:///a\x07\x1b]7;file:///b\x07"),
            local("/b")
        );
    }

    #[test]
    fn osc_7_decodes_the_path() {
        assert_eq!(
            directory("\x1b]7;file:///a%20b%3Bc%25d/%C3%B1and%C3%BA\x07"),
            local("/a b;c%d/ñandú")
        );
        // Lowercase digits, and a `;` that was not encoded.
        assert_eq!(directory("\x1b]7;file:///x%2fy;z\x07"), local("/x/y;z"));
    }

    #[test]
    fn a_malformed_osc_7_keeps_the_directory() {
        let before = "\x1b]7;file:///kept\x07";
        for bad in [
            "\x1b]7;relative/path\x07",
            "\x1b]7;file://host\x07",
            "\x1b]7;http://host/path\x07",
            "\x1b]7;kitty-shell-cwd://host/path\x07",
            "\x1b]7;file:///bad%zz\x07",
            "\x1b]7;file:///short%2\x07",
            "\x1b]7\x07",
        ] {
            assert_eq!(
                directory(&format!("{before}{bad}")),
                local("/kept"),
                "{bad:?}"
            );
        }
    }

    #[test]
    fn a_path_too_long_is_ignored() {
        let longest = format!("/{}", "a".repeat(directory::MAX_PATH_BYTES - 1));
        let input = format!("\x1b]7;file://{longest}\x07");
        assert_eq!(directory(&input), local(&longest));
        // Encoded, it is the decoded length that counts.
        let encoded = format!("\x1b]7;file://{}\x07", longest.replace('a', "%61"));
        assert_eq!(directory(&encoded), local(&longest));
        let input = format!("\x1b]7;file:///kept\x07\x1b]7;file://{longest}a\x07");
        assert_eq!(directory(&input), local("/kept"));
    }

    #[test]
    fn a_reset_keeps_the_directory() {
        assert_eq!(directory("\x1b]7;file:///tmp\x07\x1bc"), local("/tmp"));
    }

    #[test]
    fn osc_7_is_not_logged_as_unsupported() {
        assert!(unsupported_in("\x1b]7;file:///tmp\x07").is_empty());
    }

    // --- zsh and its plugins (H10.1) ---
    // The sequences are written by hand after what zsh 5.9, powerlevel10k, fzf and the
    // plugins emit, on a narrower screen.

    /// zsh's `PROMPT_SP`: the reverse `%` mark, `columns - 1` spaces and `CR SP CR`.
    fn prompt_sp(cols: usize) -> String {
        format!(
            "\x1b[1m\x1b[7m%\x1b[27m\x1b[1m\x1b[0m{}\r \r",
            " ".repeat(cols - 1)
        )
    }

    fn rows_text(terminal: &Terminal) -> Vec<String> {
        (0..terminal.rows())
            .map(|row| text(terminal, row))
            .collect()
    }

    #[test]
    fn prompt_sp_leaves_an_empty_line_without_scrolling() {
        let terminal = term(&prompt_sp(80));
        assert_eq!(text(&terminal, 0), "");
        assert_eq!(terminal.cursor(), (0, 0));
        assert_eq!(terminal.history_len(), 0);
    }

    #[test]
    fn prompt_sp_after_output_without_a_newline_keeps_the_mark_and_moves_down() {
        let mut terminal = Terminal::new(5, 20);
        feed(&mut terminal, &format!("foo{}", prompt_sp(20)));
        assert_eq!(rows_text(&terminal), ["foo%", "", "", "", ""]);
        assert_eq!(terminal.cursor(), (1, 0));
        let mark = style_at(&terminal, 0, 3).attrs;
        assert!(mark.contains(Attrs::BOLD) && mark.contains(Attrs::INVERSE));
    }

    #[test]
    fn a_right_prompt_that_ends_in_the_last_column_does_not_scroll() {
        // ZLE_RPROMPT_INDENT=0: the right prompt reaches the last column and zsh goes back
        // to the command line with CR and CUF, or with CUB from the wrap position.
        for back in ["\r\x1b[4C", "\x1b[15D"] {
            let mut terminal = Terminal::new(5, 20);
            feed(&mut terminal, &format!("~ % \x1b[12Cmain{back}ls"));
            assert_eq!(text(&terminal, 0), "~ % ls          main", "{back:?}");
            assert_eq!(text(&terminal, 1), "");
            assert_eq!(terminal.cursor(), (0, 6));
            assert_eq!(terminal.history_len(), 0);
        }
    }

    /// A powerlevel10k prompt whose directory does not fit in one row, so it wraps: the
    /// cursor ends on the second row, column 6. The right prompt is empty.
    const P10K_PROMPT: &str = concat!(
        "\x1b[0m\x1b[27m\x1b[24m\x1b[J\x1b[0m\x1b[49m\x1b[39m\x1b[0m\x1b[49m\x1b[34m",
        "/private/tmp/scratchpad",
        "\x1b[0m\x1b[34m\x1b[49m \x1b[0m\x1b[34m\x1b[49m\x1b[35m❯\x1b[0m\x1b[35m\x1b[49m",
        "\x1b[39m \x1b[0m\x1b[49m\x1b[39m\x1b[K\x1b[10C\x1b[0m\x1b[49m\x1b[39m\x1b[10D",
    );

    /// The titles and directory zsh, oh-my-zsh and powerlevel10k set before each prompt.
    const PRECMD: &str = concat!(
        "\x1b]2;user@host:/private/tmp/scratchpad\x07\x1b]1;..scratchpad\x07",
        "\x1b]7;file://host/private/tmp/scratchpad\x1b\\",
    );

    #[test]
    fn a_wrapped_p10k_prompt_is_redrawn_in_place_by_zle() {
        let mut terminal = Terminal::new(5, 20);
        // The prompt is printed, then zle starts and draws it again from its first row.
        feed(
            &mut terminal,
            &format!("{}{PRECMD}\r{P10K_PROMPT}", prompt_sp(20)),
        );
        feed(
            &mut terminal,
            &format!("\x1b[?1h\x1b=\x1b[?2004h\x1b[?25l\r\r\x1b[A{P10K_PROMPT}\x1b[?25h"),
        );
        assert_eq!(
            rows_text(&terminal),
            ["/private/tmp/scratch", "pad ❯", "", "", ""]
        );
        assert_eq!(terminal.cursor(), (1, 6));
        assert_eq!(style_at(&terminal, 0, 0).fg, Color::Indexed(4));
        let modes = terminal.input_modes();
        assert!(modes.cursor_keys && modes.keypad && modes.bracketed_paste);
        assert!(terminal.cursor_visible());
    }

    #[test]
    fn the_p10k_transient_prompt_replaces_the_prompt_before_the_output() {
        let mut terminal = Terminal::new(5, 20);
        feed(
            &mut terminal,
            &format!("{}{PRECMD}\r{P10K_PROMPT}", prompt_sp(20)),
        );
        feed(&mut terminal, "\x1b[?1h\x1b=\x1b[?2004h");
        // Typing, with the first letter drawn again by zsh-autosuggestions.
        feed(&mut terminal, "e\x08echo hi");
        // Enter: zle leaves, the prompt collapses to one row and the command runs.
        feed(
            &mut terminal,
            concat!(
                "\x1b[?1l\x1b>\x1b[?25l\x1b[?2004l\r\r\x1b[A\x1b[0m\x1b[27m\x1b[24m\x1b[J",
                "\x1b[0m\x1b[49m\x1b[27m\x1b[24m\x1b[35m❯\x1b[0m\x1b[35m\x1b[49m\x1b[39m",
                "\x1b[27m\x1b[24m echo hi\x1b[K\x1b[?25h\r\r\n",
                "\x1b]2;echo hi\x07\x1b]1;echo\x07hi\r\n",
            ),
        );
        assert_eq!(rows_text(&terminal), ["❯ echo hi", "hi", "", "", ""]);
        assert_eq!(terminal.cursor(), (2, 0));
        let modes = terminal.input_modes();
        assert!(!modes.cursor_keys && !modes.keypad && !modes.bracketed_paste);
        assert_eq!(terminal.title(), Some("echo hi"));
    }

    #[test]
    fn the_p10k_instant_prompt_is_replaced_without_leftovers() {
        // A two-row prompt: the first row filled with spaces, the second the prompt sign.
        let row1 = format!(
            "\x1b[0m\x1b[49m\x1b[38;5;31m― ~\x1b[0m{}\x1b[0m\r\n",
            " ".repeat(16)
        );
        let row2 = "\x1b[0m\x1b[49m\x1b[38;5;76m❯\x1b[0m \x1b[0m\x1b[49m\x1b[39m";
        let mut terminal = Terminal::new(5, 20);
        // The instant prompt: room for two rows, the cursor saved at the first one, the
        // prompt drawn while the configuration loads.
        feed(
            &mut terminal,
            &format!(
                "\x1b[0m\x1b[49m\x1b[39m\x1b[27m\x1b[24m\r\x1b[K\r\n\r\n\x1b[2A\x1b7{row1}{row2}\x1b[?2004h\x1b[?25l"
            ),
        );
        assert_eq!(rows_text(&terminal), ["― ~", "❯", "", "", ""]);
        assert_eq!(terminal.cursor(), (1, 2));
        // Loaded: back to the saved cursor, clear, and the real prompt in the same place.
        feed(
            &mut terminal,
            &format!(
                "\x1b8\x1b[0m\x1b[J{PRECMD}{}\r\x1b[K\r\x1b[0m\x1b[J\x1b[0m\r\n\x1b[A{row1}{row2}\x1b[K",
                prompt_sp(20)
            ),
        );
        feed(&mut terminal, "\x1b[?1h\x1b=\x1b[6 q\x1b[?25h\x1b[?2004h");
        assert_eq!(rows_text(&terminal), ["― ~", "❯", "", "", ""]);
        assert_eq!(terminal.cursor(), (1, 2));
        assert!(terminal.cursor_visible());
        assert_eq!(terminal.history_len(), 0);
    }

    #[test]
    fn fzf_with_a_height_draws_below_the_prompt_and_leaves_it_as_it_was() {
        let mut terminal = Terminal::new(5, 20);
        feed(&mut terminal, "\n\n\n\n~ % cd ");
        // fzf asks where the cursor is, turns wrapping off and makes room by scrolling.
        feed(&mut terminal, "\x1b[6n\x1b[?7l\n\n\n\x1b[3A");
        assert_eq!(terminal.take_replies(), b"\x1b[5;8R");
        assert_eq!(terminal.cursor(), (1, 7));
        feed(
            &mut terminal,
            "\r\n> \x1b[K\r\n  src/\x1b[K\r\n  docs/ and a very long name",
        );
        assert_eq!(text(&terminal, 3), "  src/");
        // Without wrapping, the rest of the line overwrites the last column.
        assert_eq!(text(&terminal, 4), "  docs/ and a very e");
        assert_eq!(terminal.cursor(), (4, 19));
        // On exit it clears its rows, turns wrapping back on and returns to the prompt.
        feed(&mut terminal, "\x1b[3A\x1b[8G\x1b[J\x1b[?7h");
        assert_eq!(rows_text(&terminal), ["", "~ % cd", "", "", ""]);
        assert_eq!(terminal.cursor(), (1, 7));
        assert_eq!(replies("\x1b[?7l\x1b[?7h\x1b[?7$p"), "\x1b[?7;1$y");
    }

    #[test]
    fn vi_mode_changes_the_cursor_and_restores_it_on_enter() {
        let mut terminal = term("~ % ls");
        feed(&mut terminal, "\x1b[2 q");
        assert_eq!(cursor_style(&terminal), (CursorShape::Block, false));
        feed(&mut terminal, "\x1b[6 q");
        assert_eq!(cursor_style(&terminal), (CursorShape::Bar, false));
        feed(&mut terminal, "\x1b[0 q\r\n");
        assert_eq!(cursor_style(&terminal), (CursorShape::Block, true));
        assert_eq!(text(&terminal, 0), "~ % ls");
    }

    #[test]
    fn highlighting_and_suggestions_leave_no_style_behind() {
        let mut terminal = term("~ % ");
        // zsh-syntax-highlighting: a command in green, an existing path underlined.
        feed(&mut terminal, "\x1b[32mcd\x1b[39m \x1b[4m/tmp\x1b[24m");
        assert_eq!(style_at(&terminal, 0, 4).fg, Color::Indexed(2));
        assert_eq!(style_at(&terminal, 0, 7).underline, Underline::Single);
        assert_eq!(style_at(&terminal, 0, 6).underline, Underline::None);
        // zsh-autosuggestions: the rest of a past command, dimmed, and the cursor back.
        feed(&mut terminal, "\x1b[38;5;8m/foo\x1b[39m\x1b[4D");
        assert_eq!(text(&terminal, 0), "~ % cd /tmp/foo");
        assert_eq!(style_at(&terminal, 0, 11).fg, Color::Indexed(8));
        assert_eq!(terminal.cursor(), (0, 11));
        // Erasing a character removes the suggestion without leaving its color.
        feed(&mut terminal, "\x08\x1b[K");
        assert_eq!(text(&terminal, 0), "~ % cd /tm");
        assert_eq!(style_at(&terminal, 0, 11), Style::default());
        // A dimmed suggestion is erased the same way.
        feed(&mut terminal, "\x1b[2mp/foo\x1b[22m\x1b[5D\x1b[K");
        assert_eq!(text(&terminal, 0), "~ % cd /tm");
        assert_eq!(style_at(&terminal, 0, 12), Style::default());
    }
}
