//! The text selected with the mouse.
//!
//! A selection is two points and a kind. The points are *absolute lines*: the number of
//! rows the history has dropped plus the index in the history followed by the screen, so
//! a row keeps its number while it scrolls and the selection follows the text. Expanding
//! to a word or a row, and reading the text, happen when asked, not when the mouse moves.

use super::Terminal;
use crate::Cell;

/// Characters besides letters and digits that belong to a word, so a path, a flag or a
/// short URL is one word.
const WORD_CHARS: &str = "_-.~/:@%+#";

/// How a selection grows while the mouse is dragged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionKind {
    /// Cell by cell, in reading order.
    Simple,
    /// By whole words.
    Word,
    /// By whole rows.
    Line,
}

/// A cell of the history followed by the screen: the absolute line and the column.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Point {
    pub(super) line: u64,
    pub(super) col: usize,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Selection {
    pub(super) kind: SelectionKind,
    pub(super) anchor: Point,
    pub(super) extent: Point,
}

/// What a character is for the purpose of finding a word.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Class {
    Word,
    Space,
    Other,
}

fn class(ch: char) -> Class {
    if ch.is_alphanumeric() || WORD_CHARS.contains(ch) {
        Class::Word
    } else if ch.is_whitespace() {
        Class::Space
    } else {
        Class::Other
    }
}

/// How the keyboard moves the free end of the selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SelectionMove {
    Left,
    Right,
    Up,
    Down,
}

impl Terminal {
    /// The absolute line of the first row of the live screen.
    pub(super) fn screen_line(&self) -> u64 {
        self.history.discarded() + self.history.len() as u64
    }

    /// The absolute line of the row `row` of the view.
    pub(super) fn view_line(&self, row: usize) -> u64 {
        self.screen_line() - self.display_offset as u64 + row as u64
    }

    /// The cell of the absolute line `line`, blank when it is gone or out of the screen.
    pub(super) fn line_cell(&self, line: u64, col: usize) -> Cell {
        let Some(index) = line.checked_sub(self.history.discarded()) else {
            return Cell::BLANK;
        };
        let stored = self.history.len() as u64;
        if index < stored {
            return self.history.cell(index as usize, col);
        }
        let row = (index - stored) as usize;
        if row < self.rows() && col < self.cols() {
            self.grid.cell(row, col)
        } else {
            Cell::BLANK
        }
    }

    /// The column of the first half of the character at `col`.
    pub(super) fn char_start(&self, line: u64, col: usize) -> usize {
        if col > 0 && self.line_cell(line, col).flags & Cell::SPACER != 0 {
            col - 1
        } else {
            col
        }
    }

    fn class_at(&self, line: u64, col: usize) -> Class {
        class(self.line_cell(line, self.char_start(line, col)).ch)
    }

    /// The first and last column of the word (or run of spaces, or run of other
    /// characters) around `col`.
    fn word_bounds(&self, line: u64, col: usize) -> (usize, usize) {
        let kind = self.class_at(line, col);
        let mut start = self.char_start(line, col);
        while start > 0 && self.class_at(line, start - 1) == kind {
            start = self.char_start(line, start - 1);
        }
        let mut end = col;
        while end + 1 < self.cols() && self.class_at(line, end + 1) == kind {
            end += 1;
        }
        (start, self.char_end(line, end))
    }

    /// The column of the last half of the character at `col`.
    pub(super) fn char_end(&self, line: u64, col: usize) -> usize {
        if col + 1 < self.cols() && self.line_cell(line, col).flags & Cell::WIDE != 0 {
            col + 1
        } else {
            col
        }
    }

    /// The view point under the cell `(row, col)`, kept inside the screen.
    fn view_point(&self, row: usize, col: usize) -> Point {
        Point {
            line: self.view_line(row.min(self.rows() - 1)),
            col: self.char_start(
                self.view_line(row.min(self.rows() - 1)),
                col.min(self.cols() - 1),
            ),
        }
    }

    /// Starts a selection at the cell `(row, col)` of the view, dropping the previous
    /// one. Says whether anything changed.
    pub fn select_start(&mut self, kind: SelectionKind, row: usize, col: usize) -> bool {
        let point = self.view_point(row, col);
        self.selection = Some(Selection {
            kind,
            anchor: point,
            extent: point,
        });
        true
    }

    /// Moves the free end of the selection to the cell `(row, col)` of the view. Says
    /// whether the selection changed.
    pub fn select_update(&mut self, row: usize, col: usize) -> bool {
        let point = self.view_point(row, col);
        let before = self.selection_range();
        match &mut self.selection {
            Some(selection) if selection.extent != point => selection.extent = point,
            _ => return false,
        }
        before != self.selection_range()
    }

    /// Selects the whole rows from the absolute line `first` to `last`, dropping the
    /// previous selection.
    pub(super) fn select_lines(&mut self, first: u64, last: u64) {
        self.selection = Some(Selection {
            kind: SelectionKind::Line,
            anchor: Point {
                line: first,
                col: 0,
            },
            extent: Point { line: last, col: 0 },
        });
    }

    /// Drops the selection. Says whether there was one to drop.
    pub fn select_clear(&mut self) -> bool {
        self.selection.take().is_some()
    }

    /// Moves the free end of the selection one cell or one row, as the keyboard does. A
    /// word or line selection becomes a simple one with the limits it had. At the edge of
    /// a row it goes on to the next or the previous one, and it stays inside the rows that
    /// exist. The view scrolls just enough to show the end. Says whether the selection or
    /// the view changed; `false` and nothing done when there is no selection.
    pub fn select_extend(&mut self, step: SelectionMove) -> bool {
        let Some((start, end)) = self.selection_range() else {
            return false;
        };
        let Some(selection) = self.selection else {
            return false;
        };
        let (anchor, mut extent) = if selection.anchor <= selection.extent {
            (start, end)
        } else {
            (end, start)
        };
        let mut moved = self.step_from(extent, step);
        if moved == anchor {
            // The end never lands on the anchor, which would leave nothing selected:
            // it goes over it, turning the selection around.
            moved = self.step_from(moved, step);
        }
        if moved != anchor {
            extent = moved;
        }
        self.selection = Some(Selection {
            kind: SelectionKind::Simple,
            anchor,
            extent,
        });
        let top = self.view_line(0);
        let bottom = self.view_line(self.rows() - 1);
        let scrolled = if extent.line < top {
            self.scroll_up((top - extent.line) as usize)
        } else if extent.line > bottom {
            self.scroll_down((extent.line - bottom) as usize)
        } else {
            false
        };
        scrolled || self.selection_range() != Some((start, end))
    }

    /// The point one cell or one row from `point` in the direction of `step`, or `point`
    /// itself at the limit of the rows that exist.
    fn step_from(&self, mut point: Point, step: SelectionMove) -> Point {
        let first = self.history.discarded();
        let last_line = self.screen_line() + self.rows() as u64 - 1;
        let cols = self.cols();
        match step {
            SelectionMove::Left => {
                if point.col > 0 {
                    point.col = self.char_start(point.line, point.col - 1);
                } else if point.line > first {
                    point.line -= 1;
                    point.col = self.char_start(point.line, cols - 1);
                }
            }
            SelectionMove::Right => {
                let next = self.char_end(point.line, point.col) + 1;
                if next < cols {
                    point.col = next;
                } else if point.line < last_line {
                    point.line += 1;
                    point.col = 0;
                }
            }
            SelectionMove::Up if point.line > first => {
                point.line -= 1;
                point.col = self.char_start(point.line, point.col);
            }
            SelectionMove::Down if point.line < last_line => {
                point.line += 1;
                point.col = self.char_start(point.line, point.col);
            }
            SelectionMove::Up | SelectionMove::Down => {}
        }
        point
    }

    /// Whether any text is selected.
    pub fn has_selection(&self) -> bool {
        self.selection_range().is_some()
    }

    /// The selected cells, first to last, expanded to the kind of the selection and
    /// cut to the rows that still exist. `None` when nothing is selected: no selection,
    /// a simple one that has not left its cell, or one whose rows are all gone.
    fn selection_range(&self) -> Option<(Point, Point)> {
        let selection = self.selection?;
        let (a, b) = if selection.anchor <= selection.extent {
            (selection.anchor, selection.extent)
        } else {
            (selection.extent, selection.anchor)
        };
        let last = self.cols() - 1;
        let (mut start, mut end) = match selection.kind {
            SelectionKind::Simple => {
                if a == b {
                    return None;
                }
                (
                    a,
                    Point {
                        col: self.char_end(b.line, b.col),
                        ..b
                    },
                )
            }
            SelectionKind::Word => (
                Point {
                    col: self.word_bounds(a.line, a.col).0,
                    ..a
                },
                Point {
                    col: self.word_bounds(b.line, b.col).1,
                    ..b
                },
            ),
            SelectionKind::Line => (Point { col: 0, ..a }, Point { col: last, ..b }),
        };
        let first = self.history.discarded();
        if end.line < first {
            return None;
        }
        if start.line < first {
            start = Point {
                line: first,
                col: 0,
            };
        }
        start.col = start.col.min(last);
        end.col = end.col.min(last);
        Some((start, end))
    }

    /// The selected columns of the absolute line `line`, both included.
    fn selected_columns(&self, range: (Point, Point), line: u64) -> Option<(usize, usize)> {
        let (start, end) = range;
        if line < start.line || line > end.line {
            return None;
        }
        let from = if line == start.line { start.col } else { 0 };
        let to = if line == end.line {
            end.col
        } else {
            self.cols() - 1
        };
        Some((from, to))
    }

    /// The selected columns of each row of the view, both included, `None` for a row
    /// with nothing selected. Empty when there is no selection.
    pub fn selection_rows(&self) -> Vec<Option<(usize, usize)>> {
        let mut rows = Vec::new();
        self.fill_selection_rows(&mut rows);
        rows
    }

    /// Like [`Self::selection_rows`], into `rows`, which is reused from frame to frame.
    pub fn fill_selection_rows(&self, rows: &mut Vec<Option<(usize, usize)>>) {
        rows.clear();
        if let Some(range) = self.selection_range() {
            rows.extend(
                (0..self.rows()).map(|row| self.selected_columns(range, self.view_line(row))),
            );
        }
    }

    /// Whether the text of `line` goes on in the next row: it wrapped at the end.
    fn wraps_on(&self, line: u64) -> bool {
        self.line_cell(line, self.cols() - 1).flags & Cell::WRAPLINE != 0
    }

    /// The selected text: each row without its trailing blanks, joined by `\n`, whether or
    /// not the view shows them. A row that the text wrapped from into the next one is
    /// joined to it as it is, with no `\n` and no blanks cut, so a long line comes out as
    /// it was written. `None` when nothing is selected.
    pub fn selection_text(&self) -> Option<String> {
        let range = self.selection_range()?;
        let mut text = String::new();
        let mut joined = false;
        for line in range.0.line..=range.1.line {
            let (from, to) = self.selected_columns(range, line)?;
            if line > range.0.line && !joined {
                text.push('\n');
            }
            let row_start = text.len();
            for col in from..=to {
                let cell = self.line_cell(line, col);
                if cell.flags & (Cell::SPACER | Cell::WRAP_PAD) == 0 {
                    text.push(cell.ch);
                }
            }
            joined = line < range.1.line && to + 1 == self.cols() && self.wraps_on(line);
            if !joined {
                let trimmed = text[row_start..].trim_end_matches(' ').len();
                text.truncate(row_start + trimmed);
            }
        }
        Some(text)
    }
}

#[cfg(test)]
mod tests {
    use vte::Parser;

    use super::*;

    fn term(rows: usize, cols: usize, input: &str) -> Terminal {
        let mut terminal = Terminal::new(rows, cols);
        feed(&mut terminal, input);
        terminal
    }

    fn feed(terminal: &mut Terminal, input: &str) {
        Parser::new().advance(terminal, input.as_bytes());
    }

    fn select(
        terminal: &mut Terminal,
        kind: SelectionKind,
        from: (usize, usize),
        to: (usize, usize),
    ) {
        terminal.select_start(kind, from.0, from.1);
        terminal.select_update(to.0, to.1);
    }

    fn selected(terminal: &Terminal) -> Option<String> {
        terminal.selection_text()
    }

    #[test]
    fn a_simple_selection_in_one_row() {
        let mut t = term(4, 20, "hello world");
        select(&mut t, SelectionKind::Simple, (0, 2), (0, 7));
        assert_eq!(selected(&t).as_deref(), Some("llo wo"));
    }

    #[test]
    fn a_simple_selection_dragged_backwards_is_the_same() {
        let mut t = term(4, 20, "hello world");
        select(&mut t, SelectionKind::Simple, (0, 7), (0, 2));
        assert_eq!(selected(&t).as_deref(), Some("llo wo"));
    }

    #[test]
    fn a_simple_selection_in_several_rows_takes_the_middle_ones_whole() {
        let mut t = term(4, 20, "one\r\ntwo\r\nthree");
        select(&mut t, SelectionKind::Simple, (0, 1), (2, 2));
        assert_eq!(selected(&t).as_deref(), Some("ne\ntwo\nthr"));
        let rows = t.selection_rows();
        assert_eq!(rows, vec![Some((1, 19)), Some((0, 19)), Some((0, 2)), None]);
    }

    #[test]
    fn a_click_without_moving_selects_nothing() {
        let mut t = term(4, 20, "hello");
        t.select_start(SelectionKind::Simple, 0, 2);
        assert!(!t.has_selection());
        assert_eq!(selected(&t), None);
        assert!(t.selection_rows().is_empty());
    }

    #[test]
    fn trailing_blanks_are_trimmed_and_inner_ones_stay() {
        let mut t = term(4, 20, "a  b   \r\ncd");
        select(&mut t, SelectionKind::Simple, (0, 0), (1, 5));
        assert_eq!(selected(&t).as_deref(), Some("a  b\ncd"));
    }

    #[test]
    fn a_word_is_letters_digits_and_the_path_characters() {
        let mut t = term(4, 30, "cd ~/dev/Bamboo-1.0 && ls");
        select(&mut t, SelectionKind::Word, (0, 6), (0, 6));
        assert_eq!(selected(&t).as_deref(), Some("~/dev/Bamboo-1.0"));
        select(&mut t, SelectionKind::Word, (0, 0), (0, 0));
        assert_eq!(selected(&t).as_deref(), Some("cd"));
    }

    #[test]
    fn spaces_and_punctuation_are_runs_of_their_own() {
        let mut t = term(4, 30, "a   (b)");
        select(&mut t, SelectionKind::Word, (0, 2), (0, 2));
        assert_eq!(selected(&t).as_deref(), Some(""), "the spaces, trimmed");
        assert_eq!(t.selection_rows()[0], Some((1, 3)));
        select(&mut t, SelectionKind::Word, (0, 4), (0, 4));
        assert_eq!(selected(&t).as_deref(), Some("("));
    }

    #[test]
    fn dragging_a_word_selection_grows_by_words_in_both_directions() {
        let mut t = term(4, 30, "one two three four");
        select(&mut t, SelectionKind::Word, (0, 5), (0, 9));
        assert_eq!(selected(&t).as_deref(), Some("two three"));
        select(&mut t, SelectionKind::Word, (0, 9), (0, 5));
        assert_eq!(selected(&t).as_deref(), Some("two three"));
    }

    #[test]
    fn a_line_selection_takes_whole_rows() {
        let mut t = term(4, 20, "one\r\ntwo\r\nthree");
        select(&mut t, SelectionKind::Line, (1, 1), (1, 1));
        assert_eq!(selected(&t).as_deref(), Some("two"));
        select(&mut t, SelectionKind::Line, (0, 5), (2, 0));
        assert_eq!(selected(&t).as_deref(), Some("one\ntwo\nthree"));
        assert_eq!(t.selection_rows()[1], Some((0, 19)));
    }

    #[test]
    fn a_wide_character_is_one_unit() {
        let mut t = term(4, 20, "a\u{4e2d}b");
        // The spacer is column 2: starting there starts on the character.
        select(&mut t, SelectionKind::Simple, (0, 2), (0, 3));
        assert_eq!(selected(&t).as_deref(), Some("\u{4e2d}b"));
        assert_eq!(t.selection_rows()[0], Some((1, 3)));
        // Ending on its first half takes the second too.
        select(&mut t, SelectionKind::Simple, (0, 0), (0, 1));
        assert_eq!(selected(&t).as_deref(), Some("a\u{4e2d}"));
        assert_eq!(t.selection_rows()[0], Some((0, 2)));
        select(&mut t, SelectionKind::Word, (0, 2), (0, 2));
        assert_eq!(selected(&t).as_deref(), Some("a\u{4e2d}b"));
    }

    #[test]
    fn points_outside_the_screen_are_kept_inside() {
        let mut t = term(4, 20, "hello");
        select(&mut t, SelectionKind::Simple, (0, 0), (99, 99));
        assert_eq!(t.selection_rows().len(), 4);
        assert_eq!(t.selection_rows()[3], Some((0, 19)));
    }

    /// 8 rows pushed to the history of a 4-row screen: rows `l0` to `l7`, with `l8` to
    /// `l11` on the screen.
    fn with_history() -> Terminal {
        let mut t = Terminal::new(4, 20);
        for n in 0..12 {
            feed(&mut t, &format!("l{n}\r\n"));
        }
        t
    }

    #[test]
    fn the_selection_reads_the_history_and_the_screen_wherever_the_view_is() {
        let mut t = with_history();
        assert_eq!(t.history_len(), 9);
        t.scroll_up(4);
        // The view shows l5..l8; select from l6 to l8.
        select(&mut t, SelectionKind::Line, (1, 0), (3, 0));
        t.scroll_to_bottom();
        assert_eq!(selected(&t).as_deref(), Some("l6\nl7\nl8"));
        // Nothing of it is on the live screen's first row, l9.. is below.
        assert!(t.selection_rows().iter().all(Option::is_none));
    }

    #[test]
    fn the_selection_follows_its_text_when_output_scrolls_it() {
        let mut t = term(4, 20, "alpha\r\nbeta\r\ngamma");
        select(&mut t, SelectionKind::Line, (1, 0), (1, 0));
        feed(&mut t, "\r\none\r\ntwo");
        assert_eq!(selected(&t).as_deref(), Some("beta"));
        assert_eq!(t.selection_rows().iter().position(Option::is_some), Some(0));
        feed(&mut t, "\r\nthree");
        assert_eq!(selected(&t).as_deref(), Some("beta"), "now in the history");
        assert!(t.selection_rows().iter().all(Option::is_none));
        t.scroll_up(1);
        assert!(t.selection_rows().iter().any(Option::is_some));
    }

    #[test]
    fn the_selection_follows_its_text_with_no_history_at_all() {
        let mut t = term(4, 20, "");
        t.set_scrollback_lines(0);
        feed(&mut t, "alpha\r\nbeta\r\ngamma");
        select(&mut t, SelectionKind::Line, (1, 0), (1, 0));
        feed(&mut t, "\r\none\r\ntwo");
        assert_eq!(selected(&t).as_deref(), Some("beta"));
        feed(&mut t, "\r\nthree");
        assert_eq!(selected(&t), None, "its row is gone");
    }

    #[test]
    fn a_selection_cut_by_the_cap_shrinks_and_then_goes() {
        let mut t = Terminal::new(2, 20);
        t.set_scrollback_lines(3);
        for n in 0..4 {
            feed(&mut t, &format!("l{n}\r\n"));
        }
        t.scroll_to_top();
        select(&mut t, SelectionKind::Line, (0, 0), (1, 0));
        let before = selected(&t).unwrap();
        assert_eq!(before.lines().count(), 2);
        feed(&mut t, "x\r\ny\r\n");
        assert_eq!(selected(&t), None, "both rows were dropped");

        let mut t = Terminal::new(2, 20);
        t.set_scrollback_lines(3);
        for n in 0..4 {
            feed(&mut t, &format!("l{n}\r\n"));
        }
        t.scroll_to_top();
        select(&mut t, SelectionKind::Line, (0, 0), (1, 0));
        assert_eq!(selected(&t).as_deref(), Some("l0\nl1"));
        feed(&mut t, "x\r\n");
        assert_eq!(selected(&t).as_deref(), Some("l1"), "the oldest row went");
    }

    #[test]
    fn lowering_the_cap_drops_the_selected_rows_that_go() {
        let mut t = with_history();
        t.scroll_to_top();
        select(&mut t, SelectionKind::Line, (0, 0), (3, 0));
        assert_eq!(selected(&t).as_deref(), Some("l0\nl1\nl2\nl3"));
        t.set_scrollback_lines(7);
        assert_eq!(selected(&t).as_deref(), Some("l2\nl3"));
    }

    #[test]
    fn the_selection_goes_with_a_clear_a_reset_a_resize_and_the_alternate_screen() {
        let cases: [(&str, Option<(usize, usize)>); 5] = [
            ("\x1b[3J", None),
            ("\x1bc", None),
            ("\x1b[?1049h", None),
            ("\x1b[?1049h\x1b[?1049l", None),
            ("\x1b[2J", None),
        ];
        for (input, resize) in cases {
            let mut t = term(4, 20, "hello");
            select(&mut t, SelectionKind::Simple, (0, 0), (0, 3));
            assert!(t.has_selection());
            feed(&mut t, input);
            if input == "\x1b[2J" {
                // Erasing the text does not drop the selection: it copies what is there.
                assert!(t.has_selection(), "{input:?}");
            } else {
                assert!(!t.has_selection(), "{input:?}");
            }
            let _ = resize;
        }
        let mut t = term(4, 20, "hello");
        select(&mut t, SelectionKind::Simple, (0, 0), (0, 3));
        t.resize(5, 20);
        assert!(!t.has_selection());
        t.select_start(SelectionKind::Simple, 0, 0);
        t.resize(5, 20);
        assert!(t.select_clear());
        assert!(!t.select_clear());
    }

    #[test]
    fn new_output_does_not_clear_the_selection_and_copies_what_is_there_now() {
        let mut t = term(4, 20, "hello");
        select(&mut t, SelectionKind::Simple, (0, 0), (0, 4));
        feed(&mut t, "\r\x1b[Kworld");
        assert_eq!(selected(&t).as_deref(), Some("world"));
    }

    #[test]
    fn the_selection_in_the_alternate_screen_reads_its_rows() {
        let mut t = term(4, 20, "main");
        feed(&mut t, "\x1b[?1049h\x1b[2;1Hvim");
        select(&mut t, SelectionKind::Line, (1, 0), (1, 0));
        assert_eq!(selected(&t).as_deref(), Some("vim"));
    }

    #[test]
    fn selecting_does_not_damage_the_screen() {
        let mut t = term(4, 20, "hello");
        t.clear_damage();
        select(&mut t, SelectionKind::Simple, (0, 0), (0, 3));
        assert_eq!(t.damaged_rows().count(), 0);
    }

    #[test]
    fn updating_says_whether_the_selection_changed() {
        let mut t = term(4, 20, "hello world");
        t.select_start(SelectionKind::Simple, 0, 0);
        assert!(t.select_update(0, 3));
        assert!(!t.select_update(0, 3), "same cell");
        assert!(t.select_update(0, 4));
        t.select_clear();
        assert!(!t.select_update(0, 5), "nothing to update");
        // A word selection that stays inside its word does not change.
        t.select_start(SelectionKind::Word, 0, 0);
        assert!(!t.select_update(0, 2));
        assert!(t.select_update(0, 8));
    }

    // --- growing it with the keyboard (H6.2 R21) ---

    use SelectionMove::{Down, Left, Right, Up};

    #[test]
    fn right_and_left_move_the_free_end_one_cell() {
        let mut t = term(4, 20, "helloworld");
        select(&mut t, SelectionKind::Simple, (0, 2), (0, 4));
        assert!(t.select_extend(Right));
        assert_eq!(selected(&t).as_deref(), Some("llow"));
        assert!(t.select_extend(Left));
        assert!(t.select_extend(Left));
        assert_eq!(selected(&t).as_deref(), Some("ll"));
    }

    #[test]
    fn crossing_the_anchor_turns_the_selection_around_and_never_leaves_it_empty() {
        let mut t = term(4, 20, "hello world");
        select(&mut t, SelectionKind::Simple, (0, 2), (0, 4));
        t.select_extend(Left);
        assert_eq!(selected(&t).as_deref(), Some("ll"));
        t.select_extend(Left);
        assert_eq!(
            selected(&t).as_deref(),
            Some("el"),
            "over the anchor, not on it"
        );
        t.select_extend(Left);
        assert_eq!(selected(&t).as_deref(), Some("hel"));
        // Dragged backwards it grows to the left.
        let mut t = term(4, 20, "hello world");
        select(&mut t, SelectionKind::Simple, (0, 4), (0, 2));
        t.select_extend(Left);
        assert_eq!(selected(&t).as_deref(), Some("ello"));
        // At the limit it stays as it is.
        let mut t = term(4, 20, "hello");
        select(&mut t, SelectionKind::Simple, (0, 1), (0, 0));
        assert!(!t.select_extend(Left));
        assert_eq!(selected(&t).as_deref(), Some("he"));
    }

    #[test]
    fn a_word_or_line_selection_becomes_simple_and_grows_from_its_limits() {
        let mut t = term(4, 30, "one two,three");
        select(&mut t, SelectionKind::Word, (0, 5), (0, 5));
        assert_eq!(selected(&t).as_deref(), Some("two"));
        t.select_extend(Right);
        assert_eq!(selected(&t).as_deref(), Some("two,"));
        t.select_extend(Left);
        t.select_extend(Left);
        assert_eq!(selected(&t).as_deref(), Some("tw"));
        let mut t = term(4, 30, "one\r\ntwo");
        select(&mut t, SelectionKind::Line, (0, 1), (0, 1));
        t.select_extend(Down);
        assert_eq!(selected(&t).as_deref(), Some("one\ntwo"));
    }

    #[test]
    fn at_the_edge_of_a_row_it_goes_on_to_the_next_or_the_previous_one() {
        let mut t = term(4, 5, "abcdefghij");
        select(&mut t, SelectionKind::Simple, (0, 3), (0, 4));
        t.select_extend(Right);
        assert_eq!(selected(&t).as_deref(), Some("def"), "one line, wrapped");
        t.select_extend(Left);
        t.select_extend(Left);
        assert_eq!(selected(&t).as_deref(), Some("cd"), "over the anchor");
    }

    #[test]
    fn up_and_down_move_a_row_and_stop_at_the_rows_that_exist() {
        let mut t = term(3, 10, "one\r\ntwo\r\nthree");
        select(&mut t, SelectionKind::Simple, (1, 0), (1, 2));
        t.select_extend(Down);
        assert_eq!(selected(&t).as_deref(), Some("two\nthr"));
        assert!(!t.select_extend(Down), "already on the last row");
        t.select_extend(Up);
        t.select_extend(Up);
        t.select_extend(Up);
        assert_eq!(
            selected(&t).as_deref(),
            Some(
                "e
t"
            ),
            "turned around on the first row"
        );
        assert!(!t.select_extend(Up));
    }

    #[test]
    fn nothing_happens_without_a_selection_and_a_click_is_not_one() {
        let mut t = term(4, 20, "hello");
        assert!(!t.select_extend(Right));
        t.select_start(SelectionKind::Simple, 0, 1);
        assert!(!t.select_extend(Right));
        assert!(!t.has_selection());
    }

    #[test]
    fn a_wide_character_is_one_step() {
        let mut t = term(4, 20, "a\u{4e2d}b");
        select(&mut t, SelectionKind::Simple, (0, 0), (0, 0));
        t.select_start(SelectionKind::Simple, 0, 0);
        t.select_update(0, 1);
        assert_eq!(selected(&t).as_deref(), Some("a\u{4e2d}"));
        t.select_extend(Right);
        assert_eq!(selected(&t).as_deref(), Some("a\u{4e2d}b"));
        t.select_extend(Left);
        assert_eq!(selected(&t).as_deref(), Some("a\u{4e2d}"));
        t.select_extend(Left);
        assert_eq!(
            selected(&t).as_deref(),
            Some("a\u{4e2d}"),
            "the anchor is the first cell"
        );
    }

    #[test]
    fn the_view_follows_the_free_end_into_the_history_and_back() {
        let mut t = with_history();
        assert_eq!(t.display_offset(), 0);
        select(&mut t, SelectionKind::Simple, (1, 0), (1, 1));
        for _ in 0..4 {
            t.select_extend(Up);
        }
        assert_eq!(t.display_offset(), 3, "scrolled to show the end");
        let text = selected(&t).unwrap();
        assert!(text.starts_with('6') || text.starts_with("l7"), "{text:?}");
        for _ in 0..4 {
            t.select_extend(Down);
        }
        assert!(t.display_offset() <= 3);
        assert!(t.selection_rows().iter().any(Option::is_some));
    }

    #[test]
    fn the_free_end_stops_at_the_oldest_row_that_is_left() {
        let mut t = Terminal::new(2, 20);
        t.set_scrollback_lines(2);
        for n in 0..6 {
            feed(&mut t, &format!("l{n}\r\n"));
        }
        t.scroll_to_top();
        select(&mut t, SelectionKind::Simple, (1, 0), (1, 1));
        for _ in 0..10 {
            t.select_extend(Up);
        }
        let text = selected(&t).unwrap();
        assert_eq!(text.lines().count(), 2, "{text:?}");
    }

    // --- rows the text wrapped over (H6.2) ---

    #[test]
    fn a_row_the_text_wrapped_over_is_joined_to_the_next_one() {
        let mut t = term(4, 10, "abcdefghijklmnopqrstuvwxy");
        select(&mut t, SelectionKind::Line, (0, 0), (2, 0));
        assert_eq!(selected(&t).as_deref(), Some("abcdefghijklmnopqrstuvwxy"));
    }

    #[test]
    fn a_line_break_is_still_a_new_line_even_after_a_full_row() {
        let mut t = term(4, 10, "abcdefghij\r\nklm\r\nnop");
        select(&mut t, SelectionKind::Line, (0, 0), (2, 0));
        assert_eq!(selected(&t).as_deref(), Some("abcdefghij\nklm\nnop"));
    }

    #[test]
    fn the_blanks_at_the_end_of_a_wrapped_row_are_text() {
        let mut t = term(4, 10, "a         b\r\nnext");
        select(&mut t, SelectionKind::Line, (0, 0), (2, 0));
        assert_eq!(selected(&t).as_deref(), Some("a         b\nnext"));
    }

    #[test]
    fn wrapped_and_broken_lines_mix() {
        let mut t = term(5, 6, "one two three four\r\nfive");
        select(&mut t, SelectionKind::Line, (0, 0), (3, 0));
        assert_eq!(selected(&t).as_deref(), Some("one two three four\nfive"));
    }

    #[test]
    fn a_selection_that_starts_or_ends_inside_wrapped_rows_joins_them_too() {
        let mut t = term(4, 10, "abcdefghijklmnopqrstuvwxy");
        select(&mut t, SelectionKind::Simple, (0, 7), (1, 2));
        assert_eq!(selected(&t).as_deref(), Some("hijklm"));
    }

    #[test]
    fn a_wide_character_that_did_not_fit_leaves_no_blank_in_the_copy() {
        let mut t = term(4, 5, "abcd\u{4e2d}e");
        select(&mut t, SelectionKind::Line, (0, 0), (1, 0));
        assert_eq!(selected(&t).as_deref(), Some("abcd\u{4e2d}e"));
    }

    #[test]
    fn wrapped_rows_keep_being_joined_in_the_history() {
        let mut t = Terminal::new(5, 10);
        feed(&mut t, "xxxxxxxxxxabcdefghijklmnopqrstuvwxyz\r\nend\r\n");
        for n in 0..6 {
            feed(&mut t, &format!("l{n}\r\n"));
        }
        t.scroll_to_top();
        select(&mut t, SelectionKind::Line, (0, 0), (4, 0));
        assert_eq!(
            selected(&t).as_deref(),
            Some("xxxxxxxxxxabcdefghijklmnopqrstuvwxyz\nend")
        );
    }

    #[test]
    fn overwriting_the_last_cell_of_a_row_takes_its_wrap_away() {
        let mut t = term(4, 10, "abcdefghijk");
        // The `j` at the end of row 0 was wrapped from; rewrite it.
        feed(&mut t, "\x1b[1;10HZ");
        select(&mut t, SelectionKind::Line, (0, 0), (1, 0));
        assert_eq!(selected(&t).as_deref(), Some("abcdefghiZ\nk"));
    }
}
