//! Re-wraps the normal screen and its history to a new number of columns.
//!
//! The rows are read oldest first, the history and then the screen, and joined into
//! logical lines: a row whose last cell has [`Cell::WRAPLINE`] goes on in the next one.
//! Each line is cut again at the new width and the new rows are written to a new history
//! or kept for the new screen. Positions that must survive (the cursors, the top of a
//! scrolled view) are followed as (logical line, distance from its start), so they land
//! on the character they were on.
//!
//! A screen that was full is anchored at the bottom: it shows the last rows, so widening
//! brings history back and narrowing sends rows to it. One that was not full keeps its
//! first line at the top.

use std::collections::VecDeque;

use crate::history::History;
use crate::{Cell, Grid};

/// What [`reflow`] makes.
pub(crate) struct Reflowed {
    pub history: History,
    pub grid: Grid,
    /// Where each anchor is on the new screen as `(row, col)`.
    pub anchors: Vec<(usize, usize)>,
    /// How many rows the view is scrolled back, `0` if there was no view to keep.
    pub view_offset: usize,
}

/// A position followed through the reflow.
struct Track {
    /// The row in the old stream (the history rows, then the screen rows).
    old_row: usize,
    col: usize,
    /// Its distance from the start of the logical line being read, once reached.
    offset: Option<usize>,
    /// Its row in the new stream and its column, once the line is cut.
    placed: Option<(usize, usize)>,
}

struct Builder {
    cols: usize,
    /// The first row of the old screen: with the screen anchored at the top, lines that
    /// end before it go to the history.
    boundary: usize,
    /// The screen is anchored at the bottom: it keeps the last rows.
    bottom: bool,
    /// The rows the new screen has.
    rows: usize,
    tracks: Vec<Track>,
    next_old: usize,
    line: Vec<Cell>,
    open: bool,
    history: History,
    /// Rows written to the new history, kept or not.
    pushed: usize,
    screen: VecDeque<Vec<Cell>>,
}

impl Builder {
    fn feed_row(&mut self, row: &[Cell]) {
        let index = self.next_old;
        self.next_old += 1;
        for track in &mut self.tracks {
            if track.old_row == index {
                let within = track.col.min(row.len());
                let text = row[..within]
                    .iter()
                    .filter(|cell| cell.flags & Cell::WRAP_PAD == 0)
                    .count();
                track.offset = Some(self.line.len() + text + (track.col - within));
            }
        }
        for cell in row {
            if cell.flags & Cell::WRAP_PAD == 0 {
                let mut cell = *cell;
                cell.flags &= !Cell::WRAPLINE;
                self.line.push(cell);
            }
        }
        self.open = true;
        if !row
            .last()
            .is_some_and(|cell| cell.flags & Cell::WRAPLINE != 0)
        {
            self.finish_line(index);
        }
    }

    /// Cuts the line read so far at the new width and writes its rows.
    fn finish_line(&mut self, last_old_row: usize) {
        self.open = false;
        let needed = self
            .tracks
            .iter()
            .filter(|track| track.placed.is_none())
            .filter_map(|track| track.offset)
            .map(|offset| offset + 1)
            .max()
            .unwrap_or(0);
        while self.line.len() > needed && self.line.last() == Some(&Cell::BLANK) {
            self.line.pop();
        }
        self.line.resize(self.line.len().max(needed), Cell::BLANK);

        let to_history = !self.bottom && last_old_row < self.boundary;
        let first = self.pushed + self.screen.len();
        let line = std::mem::take(&mut self.line);
        let mut starts = vec![0];
        let mut row: Vec<Cell> = Vec::with_capacity(self.cols);
        let mut at = 0;
        while at < line.len() {
            let mut cell = line[at];
            let mut width = 1;
            let mut consumed = 1;
            if cell.flags & Cell::WIDE != 0
                && line
                    .get(at + 1)
                    .is_some_and(|next| next.flags & Cell::SPACER != 0)
            {
                if self.cols == 1 {
                    // It does not fit in a screen one column wide.
                    cell = Cell {
                        ch: ' ',
                        style: cell.style,
                        flags: 0,
                    };
                    consumed = 2;
                } else {
                    width = 2;
                    consumed = 2;
                }
            }
            if row.len() + width > self.cols {
                if row.len() < self.cols {
                    row.push(Cell {
                        ch: ' ',
                        style: 0,
                        flags: Cell::WRAPLINE | Cell::WRAP_PAD,
                    });
                } else if let Some(last) = row.last_mut() {
                    last.flags |= Cell::WRAPLINE;
                }
                self.emit(to_history, &row);
                row.clear();
                starts.push(at);
            }
            row.push(cell);
            if width == 2 {
                row.push(line[at + 1]);
            }
            at += consumed;
        }
        self.emit(to_history, &row);

        for track in &mut self.tracks {
            if let (None, Some(offset)) = (track.placed, track.offset) {
                let k = starts.partition_point(|&start| start <= offset) - 1;
                track.placed = Some((first + k, offset - starts[k]));
            }
        }
        self.line = line;
        self.line.clear();
        if self.bottom {
            self.evict();
        }
    }

    /// Sends the oldest rows to the history until the screen has no more than it can hold,
    /// never past the cursor.
    fn evict(&mut self) {
        while self.screen.len() > self.rows
            && self.tracks[0]
                .placed
                .is_none_or(|(row, _)| self.pushed < row)
        {
            if let Some(row) = self.screen.pop_front() {
                self.history.push(&row);
                self.pushed += 1;
            }
        }
    }

    fn emit(&mut self, to_history: bool, row: &[Cell]) {
        if to_history {
            self.history.push(row);
            self.pushed += 1;
        } else {
            self.screen.push_back(row.to_vec());
        }
    }
}

/// Re-wraps `history` and `grid` (the normal screen) to `cols` columns and `rows` rows.
///
/// `anchors` are `(row, col)` positions on the old screen to follow; the first is the
/// cursor, which is kept visible. A column past the last one means just after the text.
/// `view_top` is the row of the old stream (history, then screen) at the top of a
/// scrolled view. The new screen starts at the first row of the line that was at the top
/// of the old one.
pub(crate) fn reflow(
    history: &History,
    grid: &Grid,
    anchors: &[(usize, usize)],
    view_top: Option<usize>,
    rows: usize,
    cols: usize,
) -> Reflowed {
    let stored = history.len();
    let first_discarded = history.discarded();
    let last_row = (0..grid.rows())
        .rev()
        .find(|&row| grid.row(row).iter().any(|cell| *cell != Cell::BLANK))
        .into_iter()
        .chain(anchors.iter().map(|&(row, _)| row))
        .max()
        .unwrap_or(0);
    let mut tracks: Vec<Track> = anchors
        .iter()
        .map(|&(row, col)| Track {
            old_row: stored + row,
            col,
            offset: None,
            placed: None,
        })
        .collect();
    let view = view_top.map(|row| {
        tracks.push(Track {
            old_row: row,
            col: 0,
            offset: None,
            placed: None,
        });
        tracks.len() - 1
    });
    let mut new_history = History::new(history.cap(), history.limit());
    new_history.set_discarded(history.discarded());
    let mut builder = Builder {
        cols,
        boundary: stored,
        bottom: last_row + 1 == grid.rows(),
        rows,
        tracks,
        next_old: 0,
        line: Vec::new(),
        open: false,
        history: new_history,
        pushed: 0,
        screen: VecDeque::new(),
    };
    history.for_each_row(|row| builder.feed_row(row));
    for row in 0..=last_row {
        builder.feed_row(grid.row(row));
    }
    if builder.open {
        builder.finish_line(builder.next_old - 1);
    }

    let Builder {
        mut history,
        mut pushed,
        mut screen,
        tracks,
        ..
    } = builder;
    let cursor_row = tracks[0]
        .placed
        .map_or(0, |(g, _)| g.saturating_sub(pushed));
    let drop = (cursor_row + 1).saturating_sub(rows).min(screen.len());
    for row in screen.drain(..drop) {
        history.push(&row);
        pushed += 1;
    }
    let mut new_grid = Grid::new(rows, cols);
    for (index, row) in screen.iter().take(rows).enumerate() {
        new_grid.row_mut(index)[..row.len()].copy_from_slice(row);
    }
    let placed = |track: &Track| {
        let (g, col) = track.placed.unwrap_or((pushed, 0));
        (g.saturating_sub(pushed).min(rows - 1), col.min(cols - 1))
    };
    let view_offset = view.map_or(0, |index| {
        let (g, _) = tracks[index].placed.unwrap_or((pushed, 0));
        if g >= pushed {
            return 0;
        }
        // The rows a cap dropped were the oldest ones.
        let dropped = (history.discarded() - first_discarded) as usize;
        history.len() - g.saturating_sub(dropped).min(history.len())
    });
    Reflowed {
        anchors: tracks[..anchors.len()].iter().map(placed).collect(),
        history,
        grid: new_grid,
        view_offset,
    }
}

#[cfg(test)]
mod tests {
    use crate::{Cell, Terminal};
    use vte::Parser;

    fn feed(terminal: &mut Terminal, input: &str) {
        Parser::new().advance(terminal, input.as_bytes());
    }

    /// Every row, the history and then the screen, as `(text, wraps)`.
    fn rows(terminal: &mut Terminal) -> Vec<(String, bool)> {
        let kept = terminal.display_offset();
        let history = terminal.history_len();
        let mut out = Vec::new();
        let read = |terminal: &Terminal, row: usize| {
            let cols = terminal.cols();
            let text: String = (0..cols)
                .map(|col| terminal.view_cell(row, col))
                .filter(|cell| cell.flags & (Cell::SPACER | Cell::WRAP_PAD) == 0)
                .map(|cell| cell.ch)
                .collect();
            let wraps = terminal.view_cell(row, cols - 1).flags & Cell::WRAPLINE != 0;
            (text.trim_end().to_owned(), wraps)
        };
        for index in 0..history {
            terminal.scroll_to_top();
            terminal.scroll_down(index);
            out.push(read(terminal, 0));
        }
        terminal.scroll_to_bottom();
        for row in 0..terminal.rows() {
            out.push(read(terminal, row));
        }
        terminal.scroll_up(kept);
        out
    }

    /// The text with the wrapped rows joined: it does not depend on the width.
    fn lines(terminal: &mut Terminal) -> Vec<String> {
        let mut lines = vec![String::new()];
        for (text, wraps) in rows(terminal) {
            lines.last_mut().unwrap().push_str(&text);
            if !wraps {
                lines.push(String::new());
            }
        }
        while lines.last().is_some_and(|line| line.is_empty()) {
            lines.pop();
        }
        lines
    }

    fn filled(rows_: usize, cols: usize, input: &str) -> Terminal {
        let mut terminal = Terminal::new(rows_, cols);
        feed(&mut terminal, input);
        terminal
    }

    fn long_text() -> String {
        let a = "a".repeat(100);
        let b: String = ('A'..='Z').cycle().take(37).collect();
        format!("{a}\r\nshort\r\n{b}\r\n\r\nend")
    }

    #[test]
    fn a_long_line_wraps_and_joins_with_the_width() {
        let mut terminal = filled(5, 80, &"x".repeat(100));
        let all = rows(&mut terminal);
        assert_eq!(all[0], ("x".repeat(80), true));
        assert_eq!(all[1], ("x".repeat(20), false));

        terminal.resize(5, 40);
        let all = rows(&mut terminal);
        assert_eq!(all[0], ("x".repeat(40), true));
        assert_eq!(all[1], ("x".repeat(40), true));
        assert_eq!(all[2], ("x".repeat(20), false));

        terminal.resize(5, 120);
        let all = rows(&mut terminal);
        assert_eq!(all[0], ("x".repeat(100), false));
        assert_eq!(all[1].0, "");
    }

    #[test]
    fn line_breaks_are_not_joined() {
        let mut terminal = filled(10, 20, "one\r\ntwo\r\nthree");
        terminal.resize(10, 100);
        assert_eq!(lines(&mut terminal), ["one", "two", "three"]);
        terminal.resize(10, 2);
        assert_eq!(lines(&mut terminal), ["one", "two", "three"]);
    }

    #[test]
    fn going_to_another_width_and_back_gives_the_same_rows() {
        for middle in [33, 7, 120, 1] {
            let mut terminal = filled(6, 80, &long_text());
            let before = rows(&mut terminal);
            terminal.resize(6, middle);
            assert_eq!(
                lines(&mut terminal),
                lines(&mut filled(6, 80, &long_text())),
                "width {middle}"
            );
            terminal.resize(6, 80);
            assert_eq!(
                lines(&mut terminal),
                lines(&mut filled(6, 80, &long_text()))
            );
            assert_eq!(rows(&mut terminal), before, "back from {middle}");
        }
    }

    #[test]
    fn the_history_is_wrapped_too() {
        let mut terminal = filled(3, 20, "");
        for n in 0..30 {
            feed(&mut terminal, &format!("line {n} {}\r\n", "-".repeat(25)));
        }
        let before = lines(&mut terminal);
        assert!(terminal.history_len() > 20);
        terminal.resize(3, 10);
        assert_eq!(lines(&mut terminal), before);
        terminal.resize(3, 200);
        assert_eq!(lines(&mut terminal), before);
    }

    #[test]
    fn styles_and_marks_survive_and_trailing_blanks_do_not() {
        let mut terminal = filled(4, 10, "\x1b[31mred\x1b[0m   \x1b[1\"qkeep\x1b[0\"q");
        let style = terminal.grid().cell(0, 0).style;
        assert_ne!(style, 0);
        terminal.resize(4, 5);
        assert_eq!(terminal.grid().cell(0, 0).style, style);
        assert_eq!(terminal.grid().row_text(0), "red");
        assert_eq!(
            terminal.grid().cell(1, 3).flags & Cell::PROTECTED,
            Cell::PROTECTED
        );
        terminal.resize(4, 30);
        assert_eq!(terminal.grid().row_text(0), "red   keep");
        assert_eq!(terminal.grid().cell(0, 0).flags & Cell::WRAPLINE, 0);
    }

    #[test]
    fn the_cursor_follows_its_character() {
        let mut terminal = filled(5, 10, "0123456789abc\x1b[1;4H");
        assert_eq!(terminal.cursor(), (0, 3));
        terminal.resize(5, 4);
        assert_eq!(terminal.cursor(), (0, 3));
        terminal.resize(5, 5);
        feed(&mut terminal, "X");
        assert_eq!(lines(&mut terminal)[0], "012X456789abc");
    }

    #[test]
    fn a_cursor_after_the_text_keeps_its_distance() {
        let mut terminal = filled(5, 20, "$ ");
        assert_eq!(terminal.cursor(), (0, 2));
        terminal.resize(5, 40);
        assert_eq!(terminal.cursor(), (0, 2));
        terminal.resize(5, 2);
        // The blank that is the cursor's slot opens a row of its own.
        assert_eq!(terminal.cursor(), (1, 0));
        feed(&mut terminal, "ls");
        terminal.resize(5, 20);
        assert_eq!(lines(&mut terminal), ["$ ls"]);
    }

    #[test]
    fn a_deferred_wrap_ends_right_after_the_last_character() {
        let mut terminal = filled(3, 4, "abcd");
        terminal.resize(3, 6);
        assert_eq!(terminal.cursor(), (0, 4));
        feed(&mut terminal, "e");
        assert_eq!(terminal.grid().row_text(0), "abcde");
    }

    #[test]
    fn the_saved_cursor_follows_its_character() {
        let mut terminal = filled(12, 10, "0123456789\x1b[1;7H\x1b7\x1b[5;1H");
        terminal.resize(12, 4);
        feed(&mut terminal, "\x1b8Z");
        assert_eq!(lines(&mut terminal)[0], "012345Z789");
    }

    #[test]
    fn the_alternate_screen_is_not_wrapped_but_the_normal_one_is() {
        let mut terminal = filled(4, 10, &"n".repeat(15));
        feed(&mut terminal, "\x1b[?1049h\x1b[1;1Hvvvvvvvvvv");
        terminal.resize(4, 5);
        assert_eq!(terminal.grid().row_text(0), "vvvvv");
        assert_eq!(terminal.grid().row_text(1), "");
        feed(&mut terminal, "\x1b[?1049l");
        assert_eq!(lines(&mut terminal), ["n".repeat(15)]);
        assert_eq!(terminal.grid().row_text(0), "nnnnn");
        assert_eq!(terminal.grid().row_text(2), "nnnnn");
    }

    #[test]
    fn wide_characters_are_never_split() {
        let text = "日本語の文字😀テストabc日本";
        for width in 1..=20 {
            let mut terminal = filled(30, 20, text);
            let before = lines(&mut terminal);
            terminal.resize(30, width);
            let after = rows(&mut terminal);
            for (index, _) in after.iter().enumerate() {
                for col in 0..width {
                    let cell = terminal_cell(&mut terminal, index, col);
                    let next =
                        (col + 1 < width).then(|| terminal_cell(&mut terminal, index, col + 1));
                    if cell.flags & Cell::WIDE != 0 {
                        assert!(
                            next.is_some_and(|next| next.flags & Cell::SPACER != 0),
                            "width {width}, row {index}"
                        );
                    }
                    if cell.flags & Cell::SPACER != 0 {
                        assert!(col > 0, "width {width}, row {index}");
                    }
                }
            }
            if width >= 2 {
                assert_eq!(lines(&mut terminal), before, "width {width}");
                terminal.resize(30, 20);
                assert_eq!(lines(&mut terminal), before, "back from {width}");
            }
        }
    }

    /// The cell `col` of the `index`th row of `rows`.
    fn terminal_cell(terminal: &mut Terminal, index: usize, col: usize) -> Cell {
        let history = terminal.history_len();
        if index < history {
            terminal.scroll_to_top();
            terminal.scroll_down(index);
            let cell = terminal.view_cell(0, col);
            terminal.scroll_to_bottom();
            cell
        } else {
            terminal.grid().cell(index - history, col)
        }
    }

    #[test]
    fn a_line_that_crosses_from_the_history_to_the_screen_is_joined() {
        let mut terminal = filled(3, 10, &format!("{}\r\nb\r\nc", "x".repeat(25)));
        // Rows: xxxxxxxxxx / xxxxxxxxxx / xxxxx, b, c: two of them in the history.
        assert_eq!(terminal.history_len(), 2);
        terminal.resize(3, 40);
        assert_eq!(
            lines(&mut terminal),
            ["x".repeat(25), "b".into(), "c".into()]
        );
        assert_eq!(terminal.grid().row_text(0), "x".repeat(25));
    }

    #[test]
    fn the_caps_hold_with_the_new_rows() {
        let mut terminal = filled(3, 20, "");
        terminal.set_scrollback_lines(30);
        for n in 0..60 {
            feed(&mut terminal, &format!("{n:02} {}\r\n", "-".repeat(30)));
        }
        terminal.resize(3, 5);
        assert!(terminal.history_len() <= 30);
        assert!(terminal.display_offset() <= terminal.history_len());
        terminal.set_scrollback_limit(2000);
        terminal.resize(3, 4);
        assert!(terminal.history_bytes() <= 2000);
    }

    #[test]
    fn a_scrolled_view_keeps_its_first_line() {
        let mut terminal = filled(3, 20, "");
        for n in 0..40 {
            feed(&mut terminal, &format!("{n:02} {}\r\n", "-".repeat(30)));
        }
        terminal.scroll_up(20);
        let top = terminal.view_cell(0, 0).ch;
        let top_text: String = (0..3).map(|col| terminal.view_cell(0, col).ch).collect();
        terminal.resize(3, 12);
        assert!(terminal.display_offset() > 0);
        let now: String = (0..3).map(|col| terminal.view_cell(0, col).ch).collect();
        assert_eq!(terminal.view_cell(0, 0).ch, top);
        assert_eq!(now.chars().next(), top_text.chars().next());
        terminal.scroll_to_bottom();
        terminal.resize(3, 30);
        assert_eq!(terminal.display_offset(), 0);
    }

    #[test]
    fn changing_only_the_rows_does_not_wrap() {
        let mut terminal = filled(4, 10, &"y".repeat(15));
        terminal.resize(8, 10);
        let before = terminal.history_len();
        terminal.resize(2, 10);
        assert!(terminal.history_len() >= before);
        assert_eq!(lines(&mut terminal), ["y".repeat(15)]);
    }

    #[test]
    fn a_full_screen_stays_anchored_at_the_bottom_and_widening_brings_history_back() {
        let mut terminal = filled(4, 10, "");
        for n in 0..12 {
            feed(&mut terminal, &format!("{n:02} {}\r\n", "z".repeat(15)));
        }
        feed(&mut terminal, "prompt");
        assert_eq!(terminal.cursor().0, 3);
        for width in [4, 7, 30, 80] {
            terminal.resize(4, width);
            assert_eq!(terminal.cursor().0, 3, "width {width}");
            assert!(terminal.grid().row_text(3).len() <= width);
        }
        // 12 lines and the prompt: the screen shows the last four rows.
        assert_eq!(terminal.history_len(), 9);
        assert_eq!(terminal.grid().row_text(0), "09 zzzzzzzzzzzzzzz");
        assert_eq!(terminal.grid().row_text(3), "prompt");
    }

    #[test]
    fn growing_the_height_brings_history_back_and_keeps_the_cursor_at_the_bottom() {
        let mut terminal = filled(4, 10, "");
        for n in 0..20 {
            feed(&mut terminal, &format!("line {n}\r\n"));
        }
        feed(&mut terminal, "$ ");
        let before = rows(&mut terminal);
        terminal.resize(2, 10);
        assert_eq!(terminal.cursor(), (1, 2));
        terminal.resize(9, 10);
        assert_eq!(terminal.cursor(), (8, 2));
        assert_eq!(terminal.grid().row_text(7), "line 19");
        assert_eq!(terminal.grid().row_text(0), "line 12");
        terminal.resize(4, 10);
        assert_eq!(rows(&mut terminal), before);
    }

    #[test]
    fn a_pending_wrap_survives_a_change_of_height_only() {
        let mut terminal = filled(3, 4, "x\r\ny\r\nabcd");
        terminal.resize(5, 4);
        feed(&mut terminal, "e");
        assert_eq!(lines(&mut terminal), ["x", "y", "abcde"]);
    }

    #[test]
    fn a_screen_that_was_not_full_keeps_its_first_line_on_top() {
        let mut terminal = filled(10, 10, "old\r\nold\r\n\x1b[2J\x1b[H$ ");
        terminal.resize(10, 40);
        assert_eq!(terminal.cursor(), (0, 2));
        terminal.resize(10, 3);
        assert_eq!(terminal.grid().row_text(0), "$");
    }

    #[test]
    fn a_blank_screen_and_an_empty_history_reflow() {
        let mut terminal = Terminal::new(3, 10);
        terminal.resize(3, 4);
        assert_eq!(terminal.cursor(), (0, 0));
        assert_eq!(terminal.history_len(), 0);
        terminal.resize(5, 40);
        assert_eq!(terminal.cursor(), (0, 0));
    }
}

#[cfg(test)]
mod timing {
    use crate::Terminal;
    use vte::Parser;

    /// Not an assertion in the debug build, where everything is slow: run with
    /// `cargo test --release -p bamboo-term reflow_of_a_full_history -- --nocapture`.
    #[test]
    fn reflow_of_a_full_history_stays_under_budget() {
        let mut terminal = Terminal::new(40, 200);
        let mut state = 0x9e37_79b9_7f4a_7c15u64;
        let mut input = String::new();
        for _ in 0..10_040 {
            for _ in 0..200 {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                input.push(if state.is_multiple_of(7) {
                    ' '
                } else {
                    (b'a' + (state % 26) as u8) as char
                });
            }
            input.push_str("\r\n");
        }
        Parser::new().advance(&mut terminal, input.as_bytes());
        assert_eq!(terminal.history_len(), 10_000);
        for width in [120, 200, 77, 200] {
            let started = std::time::Instant::now();
            terminal.resize(40, width);
            let elapsed = started.elapsed();
            eprintln!("reflow to {width}: {elapsed:?}");
            if !cfg!(debug_assertions) {
                assert!(elapsed.as_millis() < 30, "took {elapsed:?}");
            }
        }
    }
}
