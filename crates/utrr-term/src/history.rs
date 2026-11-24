use std::collections::VecDeque;

use crate::Cell;

/// The rows that scrolled off the top of the normal screen, oldest first.
///
/// A row is stored without the blank cells at its end, so a row of text costs what the
/// text does, not what the width of the screen does. It grows only with what is pushed:
/// nothing is reserved for the cap.
#[derive(Debug)]
pub(crate) struct History {
    rows: VecDeque<Box<[Cell]>>,
    /// The most rows kept; the oldest go first. `0` keeps none.
    cap: usize,
    /// How many rows left the top of the screen and are no longer here: dropped by the
    /// cap, by a clear, or never kept because the cap is `0`. With the rows kept, it gives
    /// each row a number (its absolute line) that does not change while the row exists.
    discarded: u64,
}

impl History {
    pub(crate) fn new(cap: usize) -> Self {
        Self {
            rows: VecDeque::new(),
            cap,
            discarded: 0,
        }
    }

    /// The absolute line of the oldest row kept, which is the screen's first row when
    /// nothing is kept.
    pub(crate) fn discarded(&self) -> u64 {
        self.discarded
    }

    pub(crate) fn len(&self) -> usize {
        self.rows.len()
    }

    pub(crate) fn cap(&self) -> usize {
        self.cap
    }

    /// Keeps a copy of `row`, dropping the oldest row if the cap is reached. Says whether
    /// the row was kept.
    pub(crate) fn push(&mut self, row: &[Cell]) -> bool {
        if self.cap == 0 {
            self.discarded += 1;
            return false;
        }
        let used = row
            .iter()
            .rposition(|cell| *cell != Cell::BLANK)
            .map_or(0, |last| last + 1);
        if self.rows.len() == self.cap {
            self.rows.pop_front();
            self.discarded += 1;
        }
        self.rows.push_back(row[..used].into());
        true
    }

    /// Changes the cap and drops the oldest rows that no longer fit.
    pub(crate) fn set_cap(&mut self, cap: usize) {
        self.cap = cap;
        let extra = self.rows.len().saturating_sub(cap);
        self.rows.drain(..extra);
        self.discarded += extra as u64;
    }

    pub(crate) fn clear(&mut self) {
        self.discarded += self.rows.len() as u64;
        self.rows = VecDeque::new();
    }

    /// The cell at `col` of the stored row `index`; blank past its last cell.
    pub(crate) fn cell(&self, index: usize, col: usize) -> Cell {
        self.rows[index].get(col).copied().unwrap_or(Cell::BLANK)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn letter(ch: char) -> Cell {
        Cell { ch, ..Cell::BLANK }
    }

    fn row(text: &str, cols: usize) -> Vec<Cell> {
        let mut cells: Vec<Cell> = text.chars().map(letter).collect();
        cells.resize(cols, Cell::BLANK);
        cells
    }

    #[test]
    fn a_row_is_stored_without_its_trailing_blanks() {
        let mut history = History::new(10);
        assert!(history.push(&row("ab", 80)));
        assert_eq!(history.rows[0].len(), 2);
        assert_eq!(history.cell(0, 0).ch, 'a');
        assert_eq!(history.cell(0, 1).ch, 'b');
        assert_eq!(history.cell(0, 2), Cell::BLANK, "blank past the end");
        assert_eq!(history.cell(0, 79), Cell::BLANK);
    }

    #[test]
    fn a_blank_row_stores_nothing_and_inner_blanks_stay() {
        let mut history = History::new(10);
        history.push(&row("", 80));
        history.push(&row("a  b", 80));
        assert_eq!(history.rows[0].len(), 0);
        assert_eq!(history.rows[1].len(), 4);
        assert_eq!(history.cell(1, 1), Cell::BLANK);
    }

    #[test]
    fn a_blank_with_a_style_or_flags_is_kept() {
        let mut history = History::new(10);
        let colored = Cell {
            style: 3,
            ..Cell::BLANK
        };
        let mut cells = row("a", 10);
        cells[4] = colored;
        history.push(&cells);
        assert_eq!(history.rows[0].len(), 5);
        assert_eq!(history.cell(0, 4), colored);
    }

    #[test]
    fn the_oldest_rows_go_when_the_cap_is_reached() {
        let mut history = History::new(3);
        for ch in "abcde".chars() {
            history.push(&row(&ch.to_string(), 4));
        }
        assert_eq!(history.len(), 3);
        let first: Vec<char> = (0..3).map(|i| history.cell(i, 0).ch).collect();
        assert_eq!(first, ['c', 'd', 'e']);
    }

    #[test]
    fn a_cap_of_zero_keeps_nothing() {
        let mut history = History::new(0);
        assert!(!history.push(&row("a", 4)));
        assert_eq!(history.len(), 0);
    }

    #[test]
    fn lowering_the_cap_drops_the_oldest_and_raising_it_does_nothing() {
        let mut history = History::new(5);
        for ch in "abcde".chars() {
            history.push(&row(&ch.to_string(), 4));
        }
        history.set_cap(2);
        assert_eq!((history.len(), history.cell(0, 0).ch), (2, 'd'));
        history.set_cap(10);
        assert_eq!(history.len(), 2);
        assert_eq!(history.cap(), 10);
    }
}
