use vte::{Params, Perform};

use crate::{Cell, Grid};

/// Columns between tab stops.
const TAB_WIDTH: usize = 8;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Cursor {
    row: usize,
    col: usize,
}

/// The state of a terminal screen, driven by the bytes a program writes.
///
/// Feed it with a [`Processor`].
#[derive(Debug)]
pub struct Terminal {
    grid: Grid,
    cursor: Cursor,
    saved_cursor: Cursor,
    /// The last column was written; the next printable character wraps first.
    pending_wrap: bool,
    cursor_visible: bool,
    damaged: Vec<bool>,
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
            saved_cursor: Cursor::default(),
            pending_wrap: false,
            cursor_visible: true,
            damaged: vec![true; rows],
        }
    }

    pub fn grid(&self) -> &Grid {
        &self.grid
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

    pub fn cursor_visible(&self) -> bool {
        self.cursor_visible
    }

    /// The rows that changed since the last call to [`Self::clear_damage`].
    pub fn damaged_rows(&self) -> impl Iterator<Item = usize> + '_ {
        self.damaged
            .iter()
            .enumerate()
            .filter_map(|(row, &damaged)| damaged.then_some(row))
    }

    pub fn clear_damage(&mut self) {
        self.damaged.fill(false);
    }

    pub fn damage_all(&mut self) {
        self.damaged.fill(true);
    }

    /// Resizes the screen without reflowing the text.
    ///
    /// When there are fewer rows, the top rows are discarded only as far as needed to
    /// keep the cursor visible, since there is no scrollback to move them to. Columns
    /// are truncated or padded. The cursors are clamped, a deferred wrap is resolved
    /// when the width changes, and everything is damaged.
    ///
    /// # Panics
    /// If `rows` or `cols` is zero.
    pub fn resize(&mut self, rows: usize, cols: usize) {
        assert!(rows > 0 && cols > 0, "terminal size must be non-zero");
        if (rows, cols) == (self.rows(), self.cols()) {
            return;
        }
        let drop_top = (self.cursor.row + 1).saturating_sub(rows);
        let old_cols = self.cols();
        self.grid.resize(rows, cols, drop_top);
        self.cursor.row -= drop_top;
        if self.pending_wrap && cols != old_cols {
            // The cursor was logically past the last column: keep it right after the
            // last written character instead of on top of it.
            self.cursor.col = old_cols;
            self.pending_wrap = false;
        }
        self.saved_cursor.row = self.saved_cursor.row.saturating_sub(drop_top);
        for cursor in [&mut self.cursor, &mut self.saved_cursor] {
            cursor.row = cursor.row.min(rows - 1);
            cursor.col = cursor.col.min(cols - 1);
        }
        self.damaged = vec![true; rows];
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

    fn line_feed(&mut self) {
        if self.cursor.row + 1 == self.rows() {
            self.grid.scroll_up(0, self.rows(), 1);
            self.damage_all();
            self.pending_wrap = false;
        } else {
            self.move_cursor(self.cursor.row + 1, self.cursor.col);
        }
    }

    fn reverse_index(&mut self) {
        if self.cursor.row == 0 {
            self.grid.scroll_down(0, self.rows(), 1);
            self.damage_all();
            self.pending_wrap = false;
        } else {
            self.move_cursor(self.cursor.row - 1, self.cursor.col);
        }
    }

    fn tab(&mut self) {
        let next = (self.cursor.col / TAB_WIDTH + 1) * TAB_WIDTH;
        self.move_cursor(self.cursor.row, next);
    }

    fn reset(&mut self) {
        self.grid.clear();
        self.cursor = Cursor::default();
        self.saved_cursor = Cursor::default();
        self.pending_wrap = false;
        self.cursor_visible = true;
        self.damage_all();
    }

    fn erase_in_display(&mut self, mode: usize) {
        let (row, col) = self.cursor();
        match mode {
            0 => {
                self.grid.row_mut(row)[col..].fill(Cell::BLANK);
                for below in row + 1..self.rows() {
                    self.grid.row_mut(below).fill(Cell::BLANK);
                }
                self.damage_from(row);
            }
            1 => {
                for above in 0..row {
                    self.grid.row_mut(above).fill(Cell::BLANK);
                }
                self.grid.row_mut(row)[..=col].fill(Cell::BLANK);
                self.damaged[..=row].fill(true);
            }
            2 => {
                self.grid.clear();
                self.damage_all();
            }
            // Mode 3 clears the scrollback, which does not exist yet.
            _ => {}
        }
    }

    fn erase_in_line(&mut self, mode: usize) {
        let (row, col) = self.cursor();
        match mode {
            0 => self.grid.row_mut(row)[col..].fill(Cell::BLANK),
            1 => self.grid.row_mut(row)[..=col].fill(Cell::BLANK),
            2 => self.grid.row_mut(row).fill(Cell::BLANK),
            _ => return,
        }
        self.damage_row(row);
    }

    fn insert_blanks(&mut self, count: usize) {
        let (row, col) = self.cursor();
        let cells = &mut self.grid.row_mut(row)[col..];
        let count = count.min(cells.len());
        cells.copy_within(..cells.len() - count, count);
        cells[..count].fill(Cell::BLANK);
        self.damage_row(row);
    }

    fn delete_chars(&mut self, count: usize) {
        let (row, col) = self.cursor();
        let cells = &mut self.grid.row_mut(row)[col..];
        let count = count.min(cells.len());
        cells.copy_within(count.., 0);
        let len = cells.len();
        cells[len - count..].fill(Cell::BLANK);
        self.damage_row(row);
    }

    fn erase_chars(&mut self, count: usize) {
        let (row, col) = self.cursor();
        let cells = &mut self.grid.row_mut(row)[col..];
        let count = count.min(cells.len());
        cells[..count].fill(Cell::BLANK);
        self.damage_row(row);
    }

    fn insert_lines(&mut self, count: usize) {
        let row = self.cursor.row;
        self.grid.scroll_down(row, self.rows(), count);
        self.damage_from(row);
        self.pending_wrap = false;
    }

    fn delete_lines(&mut self, count: usize) {
        let row = self.cursor.row;
        self.grid.scroll_up(row, self.rows(), count);
        self.damage_from(row);
        self.pending_wrap = false;
    }

    fn set_private_mode(&mut self, params: &Params, enable: bool) {
        for mode in params.iter().filter_map(|param| param.first()) {
            // Only cursor visibility is supported; other modes arrive in later increments.
            if *mode == 25 {
                self.cursor_visible = enable;
                self.damage_row(self.cursor.row);
            }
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

/// The first value of the `index`-th parameter, or `default` when it is missing or zero.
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
            self.move_cursor(self.cursor.row, 0);
            self.line_feed();
        }
        let Cursor { row, col } = self.cursor;
        self.grid.set(
            row,
            col,
            Cell {
                ch: c,
                ..Cell::BLANK
            },
        );
        self.damage_row(row);
        if col + 1 == self.cols() {
            self.pending_wrap = true;
        } else {
            self.cursor.col += 1;
        }
    }

    fn execute(&mut self, byte: u8) {
        match byte {
            0x08 => self.move_cursor(self.cursor.row, self.cursor.col.saturating_sub(1)),
            0x09 => self.tab(),
            0x0a..=0x0c => self.line_feed(),
            0x0d => self.move_cursor(self.cursor.row, 0),
            _ => {}
        }
    }

    fn csi_dispatch(&mut self, params: &Params, intermediates: &[u8], ignore: bool, action: char) {
        if ignore {
            return;
        }
        if intermediates == b"?" {
            match action {
                'h' => self.set_private_mode(params, true),
                'l' => self.set_private_mode(params, false),
                _ => {}
            }
            return;
        }
        if !intermediates.is_empty() {
            return;
        }

        let (row, col) = self.cursor();
        let n = param(params, 0, 1);
        match action {
            'A' => self.move_cursor(row.saturating_sub(n), col),
            'B' => self.move_cursor(row + n, col),
            'C' => self.move_cursor(row, col + n),
            'D' => self.move_cursor(row, col.saturating_sub(n)),
            'E' => self.move_cursor(row + n, 0),
            'F' => self.move_cursor(row.saturating_sub(n), 0),
            'G' => self.move_cursor(row, n - 1),
            'H' | 'f' => self.move_cursor(n - 1, param(params, 1, 1) - 1),
            'd' => self.move_cursor(n - 1, col),
            'J' => self.erase_in_display(mode(params)),
            'K' => self.erase_in_line(mode(params)),
            '@' => self.insert_blanks(n),
            'P' => self.delete_chars(n),
            'X' => self.erase_chars(n),
            'L' => self.insert_lines(n),
            'M' => self.delete_lines(n),
            's' => self.saved_cursor = self.cursor,
            'u' => self.move_cursor(self.saved_cursor.row, self.saved_cursor.col),
            // SGR, scrolling regions, modes and reports are not supported yet.
            _ => {}
        }
    }

    fn esc_dispatch(&mut self, intermediates: &[u8], ignore: bool, byte: u8) {
        if ignore || !intermediates.is_empty() {
            return;
        }
        match byte {
            b'7' => self.saved_cursor = self.cursor,
            b'8' => self.move_cursor(self.saved_cursor.row, self.saved_cursor.col),
            b'D' => self.line_feed(),
            b'E' => {
                self.move_cursor(self.cursor.row, 0);
                self.line_feed();
            }
            b'M' => self.reverse_index(),
            b'c' => self.reset(),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use vte::Parser;

    use super::*;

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
    fn unicode_characters_take_one_cell_each() {
        let terminal = term("áé€日");
        assert_eq!(text(&terminal, 0), "áé€日");
        assert_eq!(terminal.cursor(), (0, 4));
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
    fn clearing_the_scrollback_does_nothing_yet() {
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
            "f\x1b[?1049h",              // alternate screen
            "g\x1b[6n",                  // device status report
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
    fn shrinking_columns_truncates_and_clamps_the_cursor() {
        let mut terminal = term("abcdefgh");
        terminal.resize(24, 4);
        assert_eq!(terminal.grid().row_text(0), "abcd");
        assert_eq!(terminal.cursor(), (0, 3));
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
    fn resizing_clamps_the_saved_cursor() {
        let mut terminal = Terminal::new(10, 10);
        feed(&mut terminal, "\x1b[9;9H\x1b7");
        terminal.resize(4, 4);
        feed(&mut terminal, "\x1b8");
        assert_eq!(terminal.cursor(), (3, 3));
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
}
