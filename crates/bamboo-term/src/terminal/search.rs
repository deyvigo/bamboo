//! Finding text in the history and the screen (H11.1).
//!
//! The text is read by *logical lines*: the rows a line of text took, joined while a row
//! ends with [`Cell::WRAPLINE`]. A match lies inside one logical line, so it may cross the
//! rows that the width split, never a real line break. The right half of a wide
//! character and the pad a wide character left at the end of a row are not text, and
//! neither are the blanks at the end of a line.
//!
//! Only the current match is kept, by absolute line, and the number of matches. Going to
//! the previous or the next one reads outwards from the current one; counting reads the
//! history once, a block at a time and outside the cache of the view
//! ([`BlockReader`]), so the memory a search takes does not depend on what it finds.

use super::Terminal;
use super::selection::{Point, Selection};
use crate::Cell;
use crate::history::BlockReader;
use crate::terminal::SelectionKind;

/// What is looked for: its characters, folded to lowercase when the case does not count.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Pattern {
    chars: Vec<char>,
    /// The text has an uppercase letter: the case counts ("smart case").
    exact: bool,
}

impl Pattern {
    fn new(query: &str) -> Option<Self> {
        let exact = query.chars().any(char::is_uppercase);
        let chars: Vec<char> = query.chars().map(|ch| fold(ch, exact)).collect();
        (!chars.is_empty()).then_some(Self { chars, exact })
    }
}

fn fold(ch: char, exact: bool) -> char {
    if exact {
        ch
    } else {
        ch.to_lowercase().next().unwrap_or(ch)
    }
}

/// A match: where its first character starts and where its last one starts, by absolute
/// line and column. The last character may be wide and take the next column too.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Match {
    start: Point,
    last: Point,
}

/// The search of a terminal: what is looked for, the current match and the count.
#[derive(Clone, Debug)]
pub(super) struct Search {
    pattern: Pattern,
    current: Option<Match>,
    /// The position of the current match from the oldest, from 1 (0 without one), and the
    /// number of matches, as they were when last counted.
    count: (usize, usize),
}

/// The text of a logical line: each character with the cell it starts at.
#[derive(Debug, Default)]
pub(super) struct LineText {
    pub(super) chars: Vec<(char, Point)>,
    /// The absolute line of its first and last row.
    pub(super) first: u64,
    pub(super) last: u64,
}

/// Reads the rows of a terminal for a search, a block of the history at a time.
pub(super) struct Reader<'a> {
    terminal: &'a Terminal,
    /// `None` reads through the cache of the view, which holds what the view shows.
    blocks: Option<BlockReader>,
    row: Vec<Cell>,
}

impl<'a> Reader<'a> {
    pub(super) fn new(terminal: &'a Terminal, outside_cache: bool) -> Self {
        Self {
            terminal,
            blocks: outside_cache.then(BlockReader::default),
            row: Vec::new(),
        }
    }

    /// Loads the cells of the absolute line `line` into `self.row`, `cols` of them.
    fn load(&mut self, line: u64) {
        let terminal = self.terminal;
        let cols = terminal.cols();
        self.row.clear();
        let stored = line
            .checked_sub(terminal.history.discarded())
            .filter(|index| *index < terminal.history.len() as u64 && terminal.inactive.is_none());
        match (stored, self.blocks.as_mut()) {
            (Some(index), Some(blocks)) => {
                let cells = terminal.history.row_with(index as usize, blocks);
                self.row.extend(cells.iter().take(cols));
                self.row.resize(cols, Cell::BLANK);
            }
            _ => self
                .row
                .extend((0..cols).map(|col| terminal.line_cell(line, col))),
        }
    }

    /// Whether the line goes on in the next row.
    fn wraps(&mut self, line: u64) -> bool {
        self.load(line);
        self.row
            .last()
            .is_some_and(|cell| cell.flags & Cell::WRAPLINE != 0)
    }

    /// The text of the logical line that has the absolute line `line`, folded as
    /// `pattern` wants.
    pub(super) fn line_text(&mut self, line: u64, exact: bool, text: &mut LineText) {
        let (first, _) = self.terminal.search_lines();
        let mut start = line;
        while start > first && self.wraps(start - 1) {
            start -= 1;
        }
        self.text_from(start, exact, text);
    }

    /// [`Reader::line_text`] for a line known to start a logical line: the one after
    /// the end of another, read in order without looking back.
    fn text_from(&mut self, start: u64, exact: bool, text: &mut LineText) {
        let (_, last) = self.terminal.search_lines();
        text.chars.clear();
        text.first = start;
        let mut at = start;
        loop {
            self.load(at);
            for (col, cell) in self.row.iter().enumerate() {
                if cell.flags & (Cell::SPACER | Cell::WRAP_PAD) != 0 {
                    continue;
                }
                text.chars
                    .push((fold(cell.ch, exact), Point { line: at, col }));
            }
            let wraps = self
                .row
                .last()
                .is_some_and(|cell| cell.flags & Cell::WRAPLINE != 0);
            if !wraps || at >= last {
                break;
            }
            at += 1;
        }
        text.last = at;
        // The blanks at the end of the line are not text.
        while text.chars.last().is_some_and(|(ch, _)| *ch == ' ') {
            text.chars.pop();
        }
    }
}

/// The matches of `pattern` in `text`, first to last, without overlapping.
fn matches_in(pattern: &Pattern, text: &LineText) -> Vec<Match> {
    let n = pattern.chars.len();
    let mut found = Vec::new();
    let mut at = 0;
    while at + n <= text.chars.len() {
        if text.chars[at..at + n]
            .iter()
            .zip(&pattern.chars)
            .all(|((ch, _), wanted)| ch == wanted)
        {
            found.push(Match {
                start: text.chars[at].1,
                last: text.chars[at + n - 1].1,
            });
            at += n;
        } else {
            at += 1;
        }
    }
    found
}

/// Where the next match is looked for from: before a point (older) or after it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Way {
    Older,
    Newer,
}

impl Terminal {
    /// The first and last absolute line a search reads: the history and the screen, or
    /// only the screen while the alternate one is active.
    fn search_lines(&self) -> (u64, u64) {
        let last = self.screen_line() + self.rows() as u64 - 1;
        let first = if self.inactive.is_some() {
            self.screen_line()
        } else {
            self.history.discarded()
        };
        (first, last)
    }

    /// Looks for `query` and makes the current match the first one from the bottom of
    /// the view upwards, then down from the bottom of the screen; the view moves to show
    /// it. An empty text ends the highlights but keeps the search open. Says whether the
    /// view moved.
    pub fn search(&mut self, query: &str) -> bool {
        let Some(pattern) = Pattern::new(query) else {
            self.search = None;
            return false;
        };
        let from = Point {
            line: self.view_line(self.rows() - 1) + 1,
            col: 0,
        };
        let current = self.find_match(&pattern, from, Way::Older);
        self.search = Some(Search {
            pattern,
            current,
            count: (0, 0),
        });
        self.recount();
        self.reveal_current()
    }

    /// Goes to the previous match (`older`, upwards) or the next one, going round at the
    /// ends. Without a current match it starts from the bottom of the view. Says whether
    /// the view moved.
    pub fn search_step(&mut self, older: bool) -> bool {
        let Some(search) = &self.search else {
            return false;
        };
        let pattern = search.pattern.clone();
        let current = search.current.filter(|current| self.match_exists(*current));
        let way = if older { Way::Older } else { Way::Newer };
        let from = current.map_or(
            Point {
                line: self.view_line(self.rows() - 1) + 1,
                col: 0,
            },
            |current| current.start,
        );
        let found = self.find_match(&pattern, from, way);
        if let Some(search) = &mut self.search {
            search.current = found;
        }
        self.recount();
        self.reveal_current()
    }

    /// Ends the search. With `select`, the current match becomes the selection.
    pub fn search_end(&mut self, select: bool) {
        let current = self
            .search
            .as_ref()
            .and_then(|search| search.current)
            .filter(|current| select && self.match_exists(*current));
        self.search = None;
        if let Some(current) = current {
            self.selection = Some(Selection {
                kind: SelectionKind::Simple,
                anchor: current.start,
                extent: current.last,
            });
        }
    }

    /// The rows moved under the current match (a resize, a cleared history, the other
    /// screen): it is forgotten, and the next step looks from the bottom of the view.
    pub(super) fn forget_search_match(&mut self) {
        if let Some(search) = &mut self.search {
            search.current = None;
            search.count.0 = 0;
        }
    }

    /// Whether a search is going on.
    pub fn searching(&self) -> bool {
        self.search.is_some()
    }

    /// The position of the current match from the oldest, from 1 (0 without one), and
    /// the number of matches, as last counted. `None` without a search.
    pub fn search_count(&self) -> Option<(usize, usize)> {
        self.search.as_ref().map(|search| search.count)
    }

    /// The highlighted cells of each row of the view: the columns of each match there,
    /// both included, and whether it is the current one. Empty without a search.
    pub fn fill_search_rows(&self, rows: &mut Vec<Vec<(usize, usize, bool)>>) {
        rows.clear();
        let Some(search) = &self.search else {
            return;
        };
        rows.resize(self.rows(), Vec::new());
        let top = self.view_line(0);
        let bottom = self.view_line(self.rows() - 1);
        let current = search.current;
        let mut reader = Reader::new(self, false);
        let mut text = LineText::default();
        let mut line = top;
        while line <= bottom {
            reader.line_text(line, search.pattern.exact, &mut text);
            for found in matches_in(&search.pattern, &text) {
                let is_current = current == Some(found);
                let cells = text
                    .chars
                    .iter()
                    .map(|(_, point)| *point)
                    .filter(|point| *point >= found.start && *point <= found.last);
                for point in cells {
                    if point.line < top || point.line > bottom {
                        continue;
                    }
                    let row = &mut rows[(point.line - top) as usize];
                    let end = self.char_end(point.line, point.col);
                    match row.last_mut() {
                        Some((_, last, current))
                            if *last + 1 == point.col && *current == is_current =>
                        {
                            *last = end;
                        }
                        _ => row.push((point.col, end, is_current)),
                    }
                }
            }
            line = text.last + 1;
        }
    }

    /// Whether `found` is still a match of the search, where it was.
    fn match_exists(&self, found: Match) -> bool {
        let Some(search) = &self.search else {
            return false;
        };
        let (first, last) = self.search_lines();
        if found.start.line < first || found.last.line > last {
            return false;
        }
        let mut reader = Reader::new(self, false);
        let mut text = LineText::default();
        reader.line_text(found.start.line, search.pattern.exact, &mut text);
        matches_in(&search.pattern, &text).contains(&found)
    }

    /// The match nearest to `from` the `way` given, going round at the ends: the last one
    /// that starts before it, or the first one that starts after it.
    fn find_match(&self, pattern: &Pattern, from: Point, way: Way) -> Option<Match> {
        let (first, last) = self.search_lines();
        if first > last {
            return None;
        }
        let mut reader = Reader::new(self, true);
        let mut text = LineText::default();
        let pick = |found: Vec<Match>, bound: Option<Point>| -> Option<Match> {
            match way {
                Way::Older => found
                    .into_iter()
                    .rev()
                    .find(|m| bound.is_none_or(|bound| m.start < bound)),
                Way::Newer => found
                    .into_iter()
                    .find(|m| bound.is_none_or(|bound| m.start > bound)),
            }
        };
        let start_line = from.line.clamp(first, last);
        // The logical line of `from`, then outwards to the end, then round from the
        // other end back to it.
        let mut line = start_line;
        reader.line_text(line, pattern.exact, &mut text);
        let home = (text.first, text.last);
        if let Some(found) = pick(matches_in(pattern, &text), Some(from)) {
            return Some(found);
        }
        loop {
            line = match way {
                Way::Older if text.first > first => text.first - 1,
                Way::Newer if text.last < last => text.last + 1,
                _ => break,
            };
            reader.line_text(line, pattern.exact, &mut text);
            if let Some(found) = pick(matches_in(pattern, &text), None) {
                return Some(found);
            }
        }
        // Round from the other end.
        line = match way {
            Way::Older => last,
            Way::Newer => first,
        };
        loop {
            reader.line_text(line, pattern.exact, &mut text);
            let at_home = (text.first, text.last) == home;
            let found = matches_in(pattern, &text);
            if at_home {
                // Back where it started: anything in it, on the other side of `from`,
                // or `from` itself when it is the only one.
                return match way {
                    Way::Older => found.into_iter().next_back(),
                    Way::Newer => found.into_iter().next(),
                };
            }
            if let Some(found) = pick(found, None) {
                return Some(found);
            }
            line = match way {
                Way::Older if text.first > first => text.first - 1,
                Way::Newer if text.last < last => text.last + 1,
                _ => return None,
            };
        }
    }

    /// Counts the matches and where the current one is among them, reading the history
    /// once, a block at a time.
    fn recount(&mut self) {
        let Some(search) = &self.search else {
            return;
        };
        let (first, last) = self.search_lines();
        let mut reader = Reader::new(self, true);
        let mut text = LineText::default();
        let (mut total, mut position) = (0, 0);
        let mut line = first;
        while line <= last && first <= last {
            if line == first {
                reader.line_text(line, search.pattern.exact, &mut text);
            } else {
                reader.text_from(line, search.pattern.exact, &mut text);
            }
            for found in matches_in(&search.pattern, &text) {
                total += 1;
                if search.current == Some(found) {
                    position = total;
                }
            }
            line = text.last + 1;
        }
        if let Some(search) = &mut self.search {
            search.count = (position, total);
        }
    }

    /// Scrolls the view so the current match shows, a third of the height from the top,
    /// unless it already shows. Says whether the view moved.
    fn reveal_current(&mut self) -> bool {
        let Some(current) = self.search.as_ref().and_then(|search| search.current) else {
            return false;
        };
        if self.inactive.is_some() {
            return false;
        }
        let top = self.view_line(0);
        let bottom = self.view_line(self.rows() - 1);
        if current.start.line >= top && current.last.line <= bottom {
            return false;
        }
        let wanted_top = current.start.line.saturating_sub(self.rows() as u64 / 3);
        let offset = self.screen_line().saturating_sub(wanted_top);
        self.set_display_offset(offset as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Processor;

    fn terminal(rows: usize, cols: usize, text: &str) -> Terminal {
        let mut terminal = Terminal::new(rows, cols);
        Processor::new().advance(&mut terminal, text.as_bytes());
        terminal
    }

    /// The highlighted columns of each row of the view, as `row:first-last` with `*` on
    /// the current one.
    fn highlights(terminal: &Terminal) -> Vec<String> {
        let mut rows = Vec::new();
        terminal.fill_search_rows(&mut rows);
        rows.iter()
            .enumerate()
            .flat_map(|(row, ranges)| {
                ranges.iter().map(move |(a, b, current)| {
                    format!("{row}:{a}-{b}{}", if *current { "*" } else { "" })
                })
            })
            .collect()
    }

    #[test]
    fn the_case_counts_only_when_the_text_has_an_uppercase_letter() {
        let mut t = terminal(3, 20, "Foo foo FOO");
        t.search("foo");
        assert_eq!(t.search_count(), Some((3, 3)));
        t.search("Foo");
        assert_eq!(t.search_count(), Some((1, 1)));
        assert_eq!(highlights(&t), ["0:0-2*"]);
        t.search("bar");
        assert_eq!(t.search_count(), Some((0, 0)));
        assert!(highlights(&t).is_empty());
    }

    #[test]
    fn the_first_match_is_the_last_one_in_the_view_and_steps_go_round() {
        let mut t = terminal(4, 10, "ab\r\nx ab\r\nab\r\nz");
        t.search("ab");
        assert_eq!(t.search_count(), Some((3, 3)));
        assert_eq!(highlights(&t), ["0:0-1", "1:2-3", "2:0-1*"]);
        t.search_step(true);
        assert_eq!(t.search_count(), Some((2, 3)));
        t.search_step(true);
        t.search_step(true);
        assert_eq!(
            t.search_count(),
            Some((3, 3)),
            "older than the oldest is the newest"
        );
        t.search_step(false);
        assert_eq!(
            t.search_count(),
            Some((1, 3)),
            "newer than the newest is the oldest"
        );
    }

    #[test]
    fn a_wide_character_counts_once_and_its_half_is_not_text() {
        let mut t = terminal(2, 10, "a界b");
        t.search("界b");
        assert_eq!(highlights(&t), ["0:1-3*"]);
        t.search("a b");
        assert_eq!(t.search_count(), Some((0, 0)));
    }

    #[test]
    fn a_match_crosses_rows_the_width_split_and_not_line_breaks() {
        // "hello world" in 6 columns wraps after "hello ".
        let mut t = terminal(3, 6, "hello world\r\nwor\r\nld");
        t.search("o wor");
        assert_eq!(t.search_count(), Some((1, 1)));
        assert_eq!(highlights(&t), ["0:4-5*", "1:0-2*"]);
        t.search("world");
        assert_eq!(t.search_count(), Some((1, 1)), "wor and ld are two lines");
    }

    #[test]
    fn the_pad_of_a_wide_character_that_did_not_fit_is_not_text() {
        // 5 columns: "abcd" and the wide one goes to the next row, leaving a pad.
        let mut t = terminal(3, 5, "abcd界");
        t.search("d界");
        assert_eq!(t.search_count(), Some((1, 1)));
        assert_eq!(highlights(&t), ["0:3-3*", "1:0-1*"]);
    }

    #[test]
    fn trailing_blanks_are_not_text() {
        let mut t = terminal(3, 10, "ab\r\ncd");
        t.search("b ");
        assert_eq!(t.search_count(), Some((0, 0)));
    }

    #[test]
    fn the_history_is_searched_and_the_view_goes_to_the_match() {
        let lines: String = (0..200).map(|n| format!("line {n}\r\n")).collect();
        let mut t = terminal(10, 20, &lines);
        assert!(t.search("line 42"));
        assert_eq!(t.search_count(), Some((1, 1)));
        // A third of 10 rows from the top: row 3.
        assert_eq!(highlights(&t), ["3:0-6*"]);
        // Already showing: the view does not move.
        assert!(!t.search_step(true));
        // A new text looks from the bottom of the view: up from line 42 here.
        t.search("line 19");
        assert_eq!(t.search_count(), Some((1, 11)));
        t.scroll_to_bottom();
        t.search("line 19");
        // 19, 190..=199; the last one is in the view.
        assert_eq!(t.search_count(), Some((11, 11)));
        assert_eq!(t.display_offset(), 0);
        t.search_step(false);
        assert_eq!(t.search_count(), Some((1, 11)), "round to the oldest");
        assert!(t.display_offset() > 0);
    }

    #[test]
    fn the_alternate_screen_is_searched_without_the_history() {
        let lines: String = (0..50).map(|n| format!("x{n}\r\n")).collect();
        let mut t = terminal(5, 10, &lines);
        Processor::new().advance(&mut t, b"\x1b[?1049h\x1b[Hx1 here");
        t.search("x1");
        assert_eq!(t.search_count(), Some((1, 1)));
    }

    #[test]
    fn new_output_keeps_the_highlights_true_and_a_gone_match_is_not_current() {
        let mut t = terminal(4, 10, "ab");
        t.search("ab");
        assert_eq!(highlights(&t), ["0:0-1*"]);
        Processor::new().advance(&mut t, b"\r\nab");
        assert_eq!(highlights(&t), ["0:0-1*", "1:0-1"]);
        // The current one is overwritten: it no longer shows as current.
        Processor::new().advance(&mut t, b"\x1b[1;1Hzz");
        assert_eq!(highlights(&t), ["1:0-1"]);
        t.search_step(true);
        assert_eq!(highlights(&t), ["1:0-1*"]);
    }

    #[test]
    fn ending_the_search_selects_the_current_match() {
        let mut t = terminal(3, 20, "find me here");
        t.search("me h");
        t.search_end(true);
        assert!(!t.searching());
        assert_eq!(t.selection_text().as_deref(), Some("me h"));
        let mut t = terminal(3, 20, "find me here");
        t.search("me");
        t.search_end(false);
        assert_eq!(t.selection_text(), None);
    }

    #[test]
    fn counting_reads_the_history_a_block_at_a_time_outside_the_cache() {
        use crate::history::{BLOCK_ROWS, READER_UNPACKS};
        let lines: String = (0..(5 * BLOCK_ROWS))
            .map(|n| format!("row {n}\r\n"))
            .collect();
        let mut t = terminal(10, 20, &lines);
        // The view reads a block through the cache, as the renderer does.
        t.scroll_up(2 * BLOCK_ROWS);
        let mut rows = Vec::new();
        t.fill_search_rows(&mut rows);
        let _ = t.view_cell(0, 0);
        let cached = t.history.cached_blocks();
        let before = READER_UNPACKS.with(std::cell::Cell::get);
        t.search("row 7");
        let unpacked = READER_UNPACKS.with(std::cell::Cell::get) - before;
        // Finding the first one and counting read every block a few times at most, one
        // at a time in the reader, and leave the blocks of the view in the cache.
        assert!(unpacked <= 3 * 5, "{unpacked}");
        assert_eq!(t.history.cached_blocks(), cached);
        assert!(t.search_count().unwrap().1 > 1);
    }

    #[test]
    #[ignore = "timing: run with --release --ignored"]
    fn counting_ten_thousand_rows_of_two_hundred_columns_is_quick() {
        let row: String = "word ".repeat(40);
        let lines: String = (0..10_000).map(|_| format!("{row}\r\n")).collect();
        let mut t = terminal(50, 200, &lines);
        let start = std::time::Instant::now();
        t.search("zzz");
        let took = start.elapsed();
        eprintln!("searching 10 000 × 200 took {took:?}");
        assert!(took < std::time::Duration::from_millis(30), "{took:?}");
    }

    #[test]
    fn a_resize_forgets_the_current_match_and_keeps_the_text() {
        let mut t = terminal(4, 10, "ab ab");
        t.search("ab");
        assert_eq!(t.search_count(), Some((2, 2)));
        t.resize(4, 12);
        assert_eq!(t.search_count(), Some((0, 2)));
        assert_eq!(highlights(&t), ["0:0-1", "0:3-4"]);
        t.search_step(true);
        assert_eq!(t.search_count(), Some((2, 2)));
    }
}
