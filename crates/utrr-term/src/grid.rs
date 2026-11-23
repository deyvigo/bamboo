use crate::Cell;

/// A fixed-size rectangle of cells stored row after row.
#[derive(Clone, Debug)]
pub struct Grid {
    cells: Vec<Cell>,
    rows: usize,
    cols: usize,
}

impl Grid {
    /// Creates a blank grid.
    ///
    /// # Panics
    /// If `rows` or `cols` is zero.
    pub fn new(rows: usize, cols: usize) -> Self {
        assert!(rows > 0 && cols > 0, "grid size must be non-zero");
        Self {
            cells: vec![Cell::BLANK; rows * cols],
            rows,
            cols,
        }
    }

    pub fn rows(&self) -> usize {
        self.rows
    }

    pub fn cols(&self) -> usize {
        self.cols
    }

    pub fn cell(&self, row: usize, col: usize) -> Cell {
        self.cells[row * self.cols + col]
    }

    pub fn set(&mut self, row: usize, col: usize, cell: Cell) {
        self.cells[row * self.cols + col] = cell;
    }

    pub fn row(&self, row: usize) -> &[Cell] {
        &self.cells[row * self.cols..(row + 1) * self.cols]
    }

    pub(crate) fn row_mut(&mut self, row: usize) -> &mut [Cell] {
        &mut self.cells[row * self.cols..(row + 1) * self.cols]
    }

    /// The text of one row with trailing blanks removed. The right half of a wide
    /// character has no text of its own.
    pub fn row_text(&self, row: usize) -> String {
        let text: String = self
            .row(row)
            .iter()
            .filter(|cell| cell.flags & Cell::SPACER == 0)
            .map(|cell| cell.ch)
            .collect();
        text.trim_end().to_owned()
    }

    /// Blanks, with `blank`, the halves of wide characters that an edit left alone in `row`:
    /// a left half with no right half after it, or a right half with no left half before it.
    pub(crate) fn fix_wide(&mut self, row: usize, blank: Cell) {
        let cells = self.row_mut(row);
        for col in 0..cells.len() {
            let flags = cells[col].flags;
            let orphan = if flags & Cell::WIDE != 0 {
                cells
                    .get(col + 1)
                    .is_none_or(|next| next.flags & Cell::SPACER == 0)
            } else if flags & Cell::SPACER != 0 {
                col == 0 || cells[col - 1].flags & Cell::WIDE == 0
            } else {
                false
            };
            if orphan {
                cells[col] = blank;
            }
        }
    }

    /// Moves rows `from..to` up by `count`, filling the rows freed at the bottom with `blank`.
    pub(crate) fn scroll_up(&mut self, from: usize, to: usize, count: usize, blank: Cell) {
        let count = count.min(to - from);
        let cols = self.cols;
        self.cells
            .copy_within((from + count) * cols..to * cols, from * cols);
        self.cells[(to - count) * cols..to * cols].fill(blank);
    }

    /// Moves rows `from..to` down by `count`, filling the rows freed at the top with `blank`.
    pub(crate) fn scroll_down(&mut self, from: usize, to: usize, count: usize, blank: Cell) {
        let count = count.min(to - from);
        let cols = self.cols;
        self.cells
            .copy_within(from * cols..(to - count) * cols, (from + count) * cols);
        self.cells[from * cols..(from + count) * cols].fill(blank);
    }

    /// Resizes the grid without reflowing: the first `drop_top` rows are discarded,
    /// then rows and columns are cut or padded with blanks at the bottom and right.
    pub(crate) fn resize(&mut self, rows: usize, cols: usize, drop_top: usize) {
        assert!(rows > 0 && cols > 0, "grid size must be non-zero");
        let mut cells = vec![Cell::BLANK; rows * cols];
        let kept_cols = self.cols.min(cols);
        for row in 0..rows.min(self.rows.saturating_sub(drop_top)) {
            let source = self.row(row + drop_top);
            cells[row * cols..row * cols + kept_cols].copy_from_slice(&source[..kept_cols]);
        }
        self.cells = cells;
        self.rows = rows;
        let cut = cols < self.cols;
        self.cols = cols;
        if cut {
            // The new edge can cut a wide character in two.
            for row in 0..rows {
                self.fix_wide(row, Cell::BLANK);
            }
        }
    }

    pub(crate) fn clear(&mut self, blank: Cell) {
        self.cells.fill(blank);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn letter(ch: char) -> Cell {
        Cell { ch, ..Cell::BLANK }
    }

    fn filled() -> Grid {
        let mut grid = Grid::new(3, 2);
        for (row, ch) in "abc".chars().enumerate() {
            for col in 0..2 {
                grid.set(row, col, letter(ch));
            }
        }
        grid
    }

    #[test]
    fn new_grid_is_blank() {
        let grid = Grid::new(2, 3);
        assert_eq!((grid.rows(), grid.cols()), (2, 3));
        assert!(grid.row(1).iter().all(|cell| *cell == Cell::BLANK));
    }

    #[test]
    #[should_panic(expected = "non-zero")]
    fn zero_size_is_rejected() {
        let _ = Grid::new(0, 5);
    }

    #[test]
    fn resize_pads_with_blanks_and_keeps_the_content() {
        let mut grid = filled();
        grid.resize(4, 3, 0);
        assert_eq!((grid.rows(), grid.cols()), (4, 3));
        assert_eq!(grid.row_text(0), "aa");
        assert_eq!(grid.row_text(2), "cc");
        assert_eq!(grid.row_text(3), "");
    }

    #[test]
    fn resize_truncates_columns_and_rows() {
        let mut grid = filled();
        grid.resize(2, 1, 0);
        assert_eq!(grid.row_text(0), "a");
        assert_eq!(grid.row_text(1), "b");
    }

    #[test]
    fn resize_can_drop_rows_from_the_top() {
        let mut grid = filled();
        grid.resize(2, 2, 1);
        assert_eq!(grid.row_text(0), "bb");
        assert_eq!(grid.row_text(1), "cc");
    }

    #[test]
    fn scroll_up_drops_the_top_row() {
        let mut grid = filled();
        grid.scroll_up(0, 3, 1, Cell::BLANK);
        assert_eq!(grid.row_text(0), "bb");
        assert_eq!(grid.row_text(1), "cc");
        assert_eq!(grid.row_text(2), "");
    }

    #[test]
    fn scroll_down_drops_the_bottom_row() {
        let mut grid = filled();
        grid.scroll_down(0, 3, 1, Cell::BLANK);
        assert_eq!(grid.row_text(0), "");
        assert_eq!(grid.row_text(1), "aa");
        assert_eq!(grid.row_text(2), "bb");
    }

    #[test]
    fn scrolling_more_than_the_height_blanks_everything() {
        let mut grid = filled();
        grid.scroll_up(0, 3, 10, Cell::BLANK);
        assert!((0..3).all(|row| grid.row_text(row).is_empty()));
    }
}
