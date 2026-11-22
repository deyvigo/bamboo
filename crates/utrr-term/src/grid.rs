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

    /// The text of one row with trailing blanks removed.
    pub fn row_text(&self, row: usize) -> String {
        let text: String = self.row(row).iter().map(|cell| cell.ch).collect();
        text.trim_end().to_owned()
    }

    /// Moves rows `from..to` up by `count`, blanking the rows freed at the bottom.
    pub(crate) fn scroll_up(&mut self, from: usize, to: usize, count: usize) {
        let count = count.min(to - from);
        let cols = self.cols;
        self.cells
            .copy_within((from + count) * cols..to * cols, from * cols);
        self.cells[(to - count) * cols..to * cols].fill(Cell::BLANK);
    }

    /// Moves rows `from..to` down by `count`, blanking the rows freed at the top.
    pub(crate) fn scroll_down(&mut self, from: usize, to: usize, count: usize) {
        let count = count.min(to - from);
        let cols = self.cols;
        self.cells
            .copy_within(from * cols..(to - count) * cols, (from + count) * cols);
        self.cells[from * cols..(from + count) * cols].fill(Cell::BLANK);
    }

    pub(crate) fn clear(&mut self) {
        self.cells.fill(Cell::BLANK);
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
    fn scroll_up_drops_the_top_row() {
        let mut grid = filled();
        grid.scroll_up(0, 3, 1);
        assert_eq!(grid.row_text(0), "bb");
        assert_eq!(grid.row_text(1), "cc");
        assert_eq!(grid.row_text(2), "");
    }

    #[test]
    fn scroll_down_drops_the_bottom_row() {
        let mut grid = filled();
        grid.scroll_down(0, 3, 1);
        assert_eq!(grid.row_text(0), "");
        assert_eq!(grid.row_text(1), "aa");
        assert_eq!(grid.row_text(2), "bb");
    }

    #[test]
    fn scrolling_more_than_the_height_blanks_everything() {
        let mut grid = filled();
        grid.scroll_up(0, 3, 10);
        assert!((0..3).all(|row| grid.row_text(row).is_empty()));
    }
}
