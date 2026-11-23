use vte::{Params, Perform};

use crate::{Attrs, Cell, Color, CursorStyle, Grid, Style, StyleTable, Underline};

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
    cursor_style: CursorStyle,
    damaged: Vec<bool>,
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
            saved_cursor: Cursor::default(),
            pending_wrap: false,
            cursor_visible: true,
            cursor_style: CursorStyle::DEFAULT,
            damaged: vec![true; rows],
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

    /// The shape and blinking the program asked for with DECSCUSR.
    pub fn cursor_style(&self) -> CursorStyle {
        self.cursor_style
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

    fn line_feed(&mut self) {
        if self.cursor.row + 1 == self.rows() {
            let blank = self.blank();
            self.grid.scroll_up(0, self.rows(), 1, blank);
            self.damage_all();
            self.pending_wrap = false;
        } else {
            self.move_cursor(self.cursor.row + 1, self.cursor.col);
        }
    }

    fn reverse_index(&mut self) {
        if self.cursor.row == 0 {
            let blank = self.blank();
            self.grid.scroll_down(0, self.rows(), 1, blank);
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
        self.grid.clear(Cell::BLANK);
        self.pen = Style::default();
        self.pen_index = Some(0);
        self.cursor = Cursor::default();
        self.saved_cursor = Cursor::default();
        self.pending_wrap = false;
        self.cursor_visible = true;
        self.cursor_style = CursorStyle::DEFAULT;
        self.damage_all();
    }

    fn erase_in_display(&mut self, mode: usize) {
        let (row, col) = self.cursor();
        let blank = self.blank();
        match mode {
            0 => {
                self.grid.row_mut(row)[col..].fill(blank);
                for below in row + 1..self.rows() {
                    self.grid.row_mut(below).fill(blank);
                }
                self.damage_from(row);
            }
            1 => {
                for above in 0..row {
                    self.grid.row_mut(above).fill(blank);
                }
                self.grid.row_mut(row)[..=col].fill(blank);
                self.damaged[..=row].fill(true);
            }
            2 => {
                self.grid.clear(blank);
                self.damage_all();
            }
            // Mode 3 clears the scrollback, which does not exist yet.
            _ => {}
        }
    }

    fn erase_in_line(&mut self, mode: usize) {
        let (row, col) = self.cursor();
        let blank = self.blank();
        match mode {
            0 => self.grid.row_mut(row)[col..].fill(blank),
            1 => self.grid.row_mut(row)[..=col].fill(blank),
            2 => self.grid.row_mut(row).fill(blank),
            _ => return,
        }
        self.damage_row(row);
    }

    fn insert_blanks(&mut self, count: usize) {
        let (row, col) = self.cursor();
        let blank = self.blank();
        let cells = &mut self.grid.row_mut(row)[col..];
        let count = count.min(cells.len());
        cells.copy_within(..cells.len() - count, count);
        cells[..count].fill(blank);
        self.damage_row(row);
    }

    fn delete_chars(&mut self, count: usize) {
        let (row, col) = self.cursor();
        let blank = self.blank();
        let cells = &mut self.grid.row_mut(row)[col..];
        let count = count.min(cells.len());
        cells.copy_within(count.., 0);
        let len = cells.len();
        cells[len - count..].fill(blank);
        self.damage_row(row);
    }

    fn erase_chars(&mut self, count: usize) {
        let (row, col) = self.cursor();
        let blank = self.blank();
        let cells = &mut self.grid.row_mut(row)[col..];
        let count = count.min(cells.len());
        cells[..count].fill(blank);
        self.damage_row(row);
    }

    fn insert_lines(&mut self, count: usize) {
        let row = self.cursor.row;
        let blank = self.blank();
        self.grid.scroll_down(row, self.rows(), count, blank);
        self.damage_from(row);
        self.pending_wrap = false;
    }

    fn delete_lines(&mut self, count: usize) {
        let row = self.cursor.row;
        let blank = self.blank();
        self.grid.scroll_up(row, self.rows(), count, blank);
        self.damage_from(row);
        self.pending_wrap = false;
    }

    /// Applies an SGR sequence (`CSI … m`) to the pen.
    ///
    /// Extended colors accept both the semicolon form (`38;2;r;g;b`, `38;5;n`) and the
    /// colon form (`38:2::r:g:b`, `38:2:r:g:b`, `38:5:n`). Unknown codes are ignored.
    fn select_graphic_rendition(&mut self, params: &Params) {
        let before = self.pen;
        let mut iter = params.iter();
        if params.is_empty() {
            self.pen = Style::default();
        }
        while let Some(values) = iter.next() {
            let code = values.first().copied().unwrap_or(0);
            let pen = &mut self.pen;
            match code {
                0 => *pen = Style::default(),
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
        let style = self.pen_style();
        let Cursor { row, col } = self.cursor;
        self.grid.set(
            row,
            col,
            Cell {
                ch: c,
                style,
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
        if intermediates == b" " {
            // DECSCUSR: a missing parameter means 0, and an unknown value is ignored.
            if action == 'q'
                && let Some(style) = CursorStyle::from_decscusr(mode(params) as u16)
                && style != self.cursor_style
            {
                self.cursor_style = style;
                self.damage_row(self.cursor.row);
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
            'm' => self.select_graphic_rendition(params),
            // Scrolling regions, modes and reports are not supported yet.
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
}
