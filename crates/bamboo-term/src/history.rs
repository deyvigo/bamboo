//! The rows that scrolled off the top of the normal screen.
//!
//! Rows are kept in blocks of [`BLOCK_ROWS`]. The recent ones, fewer than a block, sit in
//! the open block as they are. When it fills up it is closed: its cells are written by
//! byte planes and compressed with LZ4, and it is decompressed only to read it. A cell is
//! 8 bytes with most of them zero, so the planes become long runs and 10 000 rows of 200
//! columns take a few megabytes instead of 16.

use std::cell::RefCell;
use std::collections::VecDeque;

use crate::Cell;

/// Rows in a closed block.
pub(crate) const BLOCK_ROWS: usize = 128;

/// Bytes of one cell, as the planes see it: the character, the style and the flags.
const CELL_BYTES: usize = 8;

/// Decompressed blocks kept: a view that crosses the limit of two blocks reads both.
const CACHE_SLOTS: usize = 2;

/// Rows of cells, one after the other, with where each one ends.
#[derive(Clone, Debug, Default)]
struct Rows {
    cells: Vec<Cell>,
    ends: Vec<u32>,
}

impl Rows {
    fn len(&self) -> usize {
        self.ends.len()
    }

    fn push(&mut self, row: &[Cell]) {
        self.cells.extend_from_slice(row);
        self.ends.push(self.cells.len() as u32);
    }

    fn row(&self, index: usize) -> &[Cell] {
        let start = if index == 0 {
            0
        } else {
            self.ends[index - 1] as usize
        };
        &self.cells[start..self.ends[index] as usize]
    }

    /// What the rows take: the cells and where each row ends.
    fn bytes(&self) -> usize {
        self.cells.len() * CELL_BYTES + self.ends.len() * size_of::<u32>()
    }
}

/// A closed block: its cells by planes and compressed, and where each row ends.
#[derive(Debug)]
struct Packed {
    data: Box<[u8]>,
    ends: Box<[u32]>,
}

impl Packed {
    fn bytes(&self) -> usize {
        self.data.len() + self.ends.len() * size_of::<u32>()
    }
}

/// Compresses `rows`: the cell bytes are written by planes (the first byte of every cell,
/// then the second, and so on), which turns the zeros of a cell into long runs.
fn pack(rows: &Rows) -> Packed {
    let n = rows.cells.len();
    let mut planes = vec![0u8; n * CELL_BYTES];
    for (i, cell) in rows.cells.iter().enumerate() {
        let mut bytes = [0u8; CELL_BYTES];
        bytes[0..4].copy_from_slice(&(cell.ch as u32).to_le_bytes());
        bytes[4..6].copy_from_slice(&cell.style.to_le_bytes());
        bytes[6..8].copy_from_slice(&cell.flags.to_le_bytes());
        for (plane, byte) in bytes.into_iter().enumerate() {
            planes[plane * n + i] = byte;
        }
    }
    Packed {
        data: lz4_flex::block::compress(&planes).into_boxed_slice(),
        ends: rows.ends.clone().into_boxed_slice(),
    }
}

/// The inverse of [`pack`]. The data was made by `pack` in this process, so a failure is
/// a bug; it is logged and the block reads as blank rather than taking the terminal down.
fn unpack(packed: &Packed) -> Rows {
    let n = packed.ends.last().map_or(0, |end| *end as usize);
    let planes = match lz4_flex::block::decompress(&packed.data, n * CELL_BYTES) {
        Ok(planes) if planes.len() == n * CELL_BYTES => planes,
        _ => {
            tracing::error!("a block of the history could not be decompressed");
            vec![0; n * CELL_BYTES]
        }
    };
    let cells = (0..n)
        .map(|i| {
            let byte = |plane: usize| planes[plane * n + i];
            let ch = u32::from_le_bytes([byte(0), byte(1), byte(2), byte(3)]);
            Cell {
                ch: char::from_u32(ch).unwrap_or(' '),
                style: u16::from_le_bytes([byte(4), byte(5)]),
                flags: u16::from_le_bytes([byte(6), byte(7)]),
            }
        })
        .collect();
    Rows {
        cells,
        ends: packed.ends.to_vec(),
    }
}

/// One decompressed block held outside the cache, by a pass over the whole history (a
/// search) that reads the blocks one after the other: the next one replaces it, so such a
/// pass never holds more than one, and the blocks a view relies on stay in the cache.
#[derive(Debug, Default)]
pub(crate) struct BlockReader {
    block: Option<(u64, Rows)>,
}

#[cfg(test)]
thread_local! {
    /// How many blocks [`BlockReader`]s decompressed on this thread, for the tests.
    pub(crate) static READER_UNPACKS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The decompressed blocks read last, by the number of the block.
#[derive(Debug, Default)]
struct Cache {
    slots: [Option<(u64, Rows)>; CACHE_SLOTS],
    /// The slot the next block goes to.
    next: usize,
}

/// The rows that scrolled off the top of the normal screen, oldest first.
///
/// It grows only with what is pushed: nothing is reserved for the caps. Two caps limit
/// it, the rows (`scrollback-lines`, exact) and the bytes (`scrollback-limit`, which
/// frees whole blocks); the oldest rows go first.
#[derive(Debug)]
pub(crate) struct History {
    /// The closed blocks, oldest first. They all have [`BLOCK_ROWS`] rows, so a row's
    /// block is its position divided by that.
    sealed: VecDeque<Packed>,
    /// The rows of the block being filled.
    open: Rows,
    /// How many rows at the start of the first block are dropped. The data stays until
    /// the whole block is dropped, which costs nothing per row.
    skip: usize,
    /// The number of the first closed block, so the cache can tell blocks apart.
    base: u64,
    cache: RefCell<Cache>,
    /// The most rows kept. `0` keeps none.
    cap: usize,
    /// The most bytes kept: what the closed blocks and the open one take. `0` keeps none.
    limit: usize,
    /// What the closed blocks and the open one take now.
    bytes: usize,
    /// How many rows left the top of the screen and are no longer here: dropped by a cap,
    /// by a clear, or never kept because a cap is `0`. With the rows kept, it gives each
    /// row a number (its absolute line) that does not change while the row exists.
    discarded: u64,
}

impl History {
    pub(crate) fn new(cap: usize, limit: usize) -> Self {
        Self {
            sealed: VecDeque::new(),
            open: Rows::default(),
            skip: 0,
            base: 0,
            cache: RefCell::new(Cache::default()),
            cap,
            limit,
            bytes: 0,
            discarded: 0,
        }
    }

    /// The absolute line of the oldest row kept, which is the screen's first row when
    /// nothing is kept.
    pub(crate) fn discarded(&self) -> u64 {
        self.discarded
    }

    /// How many rows are kept.
    pub(crate) fn len(&self) -> usize {
        self.sealed.len() * BLOCK_ROWS + self.open.len() - self.skip
    }

    pub(crate) fn cap(&self) -> usize {
        self.cap
    }

    pub(crate) fn limit(&self) -> usize {
        self.limit
    }

    /// What the history takes, as the limit counts it.
    pub(crate) fn bytes(&self) -> usize {
        self.bytes
    }

    /// Keeps a copy of `row` without its trailing blanks, dropping the oldest rows if a
    /// cap is reached. Says whether the row was kept.
    pub(crate) fn push(&mut self, row: &[Cell]) -> bool {
        if self.cap == 0 || self.limit == 0 {
            self.discarded += 1;
            return false;
        }
        let used = row
            .iter()
            .rposition(|cell| *cell != Cell::BLANK)
            .map_or(0, |last| last + 1);
        self.open.push(&row[..used]);
        self.bytes += used * CELL_BYTES + size_of::<u32>();
        if self.open.len() == BLOCK_ROWS {
            self.seal();
        }
        self.enforce();
        true
    }

    /// Closes the open block: compresses it and starts another.
    fn seal(&mut self) {
        let packed = pack(&self.open);
        self.bytes = self.bytes - self.open.bytes() + packed.bytes();
        self.sealed.push_back(packed);
        self.open = Rows::default();
    }

    /// Drops the oldest rows until both caps hold.
    fn enforce(&mut self) {
        while self.len() > self.cap {
            self.drop_front();
        }
        while self.bytes > self.limit && self.len() > 0 {
            self.drop_front();
        }
    }

    /// Drops the oldest row. Its data goes when the whole block does.
    fn drop_front(&mut self) {
        self.skip += 1;
        self.discarded += 1;
        if let Some(first) = self.sealed.front() {
            if self.skip == BLOCK_ROWS {
                self.bytes -= first.bytes();
                self.sealed.pop_front();
                self.skip = 0;
                self.base += 1;
                self.drop_stale_cache();
            }
        } else if self.skip == self.open.len() {
            self.bytes -= self.open.bytes();
            self.open = Rows::default();
            self.skip = 0;
        }
    }

    /// Lets go of the cached blocks that no longer exist.
    fn drop_stale_cache(&mut self) {
        for slot in &mut self.cache.get_mut().slots {
            if slot.as_ref().is_some_and(|(id, _)| *id < self.base) {
                *slot = None;
            }
        }
    }

    /// Changes the row cap and drops the oldest rows that no longer fit.
    pub(crate) fn set_cap(&mut self, cap: usize) {
        self.cap = cap;
        self.enforce();
    }

    /// Changes the byte limit and drops the oldest rows that no longer fit.
    pub(crate) fn set_limit(&mut self, limit: usize) {
        self.limit = limit;
        self.enforce();
    }

    /// Drops every row and gives back all the memory, the cache included.
    pub(crate) fn clear(&mut self) {
        self.discarded += self.len() as u64;
        self.base += self.sealed.len() as u64;
        self.sealed = VecDeque::new();
        self.open = Rows::default();
        self.skip = 0;
        self.bytes = 0;
        self.release_cache();
    }

    /// Gives back the memory of the decompressed blocks.
    pub(crate) fn release_cache(&self) {
        *self.cache.borrow_mut() = Cache::default();
    }

    /// The cell at `col` of the stored row `index`; blank past its last cell.
    pub(crate) fn cell(&self, index: usize, col: usize) -> Cell {
        debug_assert!(index < self.len(), "row {index} of {}", self.len());
        let at = index + self.skip;
        let (block, row) = (at / BLOCK_ROWS, at % BLOCK_ROWS);
        if block >= self.sealed.len() {
            let row = self.open.row(row);
            return row.get(col).copied().unwrap_or(Cell::BLANK);
        }
        let id = self.base + block as u64;
        let mut cache = self.cache.borrow_mut();
        let cache = &mut *cache;
        let slot = match cache
            .slots
            .iter()
            .position(|slot| slot.as_ref().is_some_and(|(cached, _)| *cached == id))
        {
            Some(slot) => slot,
            None => {
                let slot = cache.next;
                cache.next = (slot + 1) % CACHE_SLOTS;
                cache.slots[slot] = Some((id, unpack(&self.sealed[block])));
                slot
            }
        };
        cache.slots[slot]
            .as_ref()
            .and_then(|(_, rows)| rows.row(row).get(col).copied())
            .unwrap_or(Cell::BLANK)
    }

    /// The stored row `index`, read through `reader` rather than the cache: a closed block
    /// is decompressed into the reader, replacing the one it held. The row may be shorter
    /// than the screen: it is blank past its last cell.
    pub(crate) fn row_with<'a>(&'a self, index: usize, reader: &'a mut BlockReader) -> &'a [Cell] {
        debug_assert!(index < self.len(), "row {index} of {}", self.len());
        let at = index + self.skip;
        let (block, row) = (at / BLOCK_ROWS, at % BLOCK_ROWS);
        if block >= self.sealed.len() {
            return self.open.row(row);
        }
        let id = self.base + block as u64;
        if reader.block.as_ref().is_none_or(|(held, _)| *held != id) {
            reader.block = Some((id, unpack(&self.sealed[block])));
            #[cfg(test)]
            READER_UNPACKS.with(|count| count.set(count.get() + 1));
        }
        reader.block.as_ref().map_or(&[], |(_, rows)| rows.row(row))
    }

    /// Calls `f` with every kept row, oldest first. Each block is decompressed once and
    /// not cached, so the cache a view relies on is left alone.
    pub(crate) fn for_each_row(&self, mut f: impl FnMut(&[Cell])) {
        let mut skip = self.skip;
        for packed in &self.sealed {
            let rows = unpack(packed);
            for index in skip..rows.len() {
                f(rows.row(index));
            }
            skip = 0;
        }
        for index in skip..self.open.len() {
            f(self.open.row(index));
        }
    }

    /// Sets how many rows left the top of the screen before the ones kept, for a history
    /// rebuilt from this one.
    pub(crate) fn set_discarded(&mut self, discarded: u64) {
        self.discarded = discarded;
    }

    /// How many blocks are decompressed in the cache, for the tests.
    #[cfg(test)]
    pub(crate) fn cached_blocks(&self) -> usize {
        self.cache
            .borrow()
            .slots
            .iter()
            .filter(|slot| slot.is_some())
            .count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plenty for the tests that do not look at the limit.
    const BIG: usize = usize::MAX;

    fn letter(ch: char) -> Cell {
        Cell { ch, ..Cell::BLANK }
    }

    fn row(text: &str, cols: usize) -> Vec<Cell> {
        let mut cells: Vec<Cell> = text.chars().map(letter).collect();
        cells.resize(cols, Cell::BLANK);
        cells
    }

    /// A row that says which one it is: its number in the characters and in the style.
    fn numbered(n: usize) -> Vec<Cell> {
        let mut cells = row(&format!("row {n}"), 12);
        cells[0].style = (n % 60_000) as u16;
        cells
    }

    fn text_of(history: &History, index: usize) -> String {
        (0..16)
            .map(|col| history.cell(index, col).ch)
            .collect::<String>()
            .trim_end()
            .to_string()
    }

    #[test]
    fn a_row_is_stored_without_its_trailing_blanks() {
        let mut history = History::new(10, BIG);
        assert!(history.push(&row("ab", 80)));
        assert_eq!(history.open.row(0).len(), 2);
        assert_eq!(history.cell(0, 0).ch, 'a');
        assert_eq!(history.cell(0, 1).ch, 'b');
        assert_eq!(history.cell(0, 2), Cell::BLANK, "blank past the end");
        assert_eq!(history.cell(0, 79), Cell::BLANK);
    }

    #[test]
    fn a_blank_row_stores_nothing_and_inner_blanks_stay() {
        let mut history = History::new(10, BIG);
        history.push(&row("", 80));
        history.push(&row("a  b", 80));
        assert_eq!(history.open.row(0).len(), 0);
        assert_eq!(history.open.row(1).len(), 4);
        assert_eq!(history.cell(1, 1), Cell::BLANK);
    }

    #[test]
    fn a_blank_with_a_style_or_flags_is_kept() {
        let mut history = History::new(10, BIG);
        let colored = Cell {
            style: 3,
            ..Cell::BLANK
        };
        let mut cells = row("a", 10);
        cells[4] = colored;
        history.push(&cells);
        assert_eq!(history.open.row(0).len(), 5);
        assert_eq!(history.cell(0, 4), colored);
    }

    #[test]
    fn the_oldest_rows_go_when_the_cap_is_reached() {
        let mut history = History::new(3, BIG);
        for ch in "abcde".chars() {
            history.push(&row(&ch.to_string(), 4));
        }
        assert_eq!(history.len(), 3);
        let first: Vec<char> = (0..3).map(|i| history.cell(i, 0).ch).collect();
        assert_eq!(first, ['c', 'd', 'e']);
        assert_eq!(history.discarded(), 2);
    }

    #[test]
    fn a_cap_of_zero_keeps_nothing() {
        let mut history = History::new(0, BIG);
        assert!(!history.push(&row("a", 4)));
        assert_eq!(history.len(), 0);
        assert_eq!(history.discarded(), 1);
    }

    #[test]
    fn lowering_the_cap_drops_the_oldest_and_raising_it_does_nothing() {
        let mut history = History::new(5, BIG);
        for ch in "abcde".chars() {
            history.push(&row(&ch.to_string(), 4));
        }
        history.set_cap(2);
        assert_eq!((history.len(), history.cell(0, 0).ch), (2, 'd'));
        history.set_cap(10);
        assert_eq!(history.len(), 2);
        assert_eq!(history.cap(), 10);
    }

    // --- the codec (H6.3 R2) ---

    fn rows_of(cells: &[Vec<Cell>]) -> Rows {
        let mut rows = Rows::default();
        for cells in cells {
            rows.push(cells);
        }
        rows
    }

    fn round_trip(rows: &Rows) -> Rows {
        unpack(&pack(rows))
    }

    #[test]
    fn packing_gives_back_the_same_cells_and_rows() {
        let rows = rows_of(&[
            row("hello world", 11),
            vec![],
            row("tab\tand ünïcode 中文 😀", 20),
            vec![Cell::BLANK; 5],
            row("x", 1),
        ]);
        let back = round_trip(&rows);
        assert_eq!(back.cells, rows.cells);
        assert_eq!(back.ends, rows.ends);
    }

    #[test]
    fn packing_keeps_every_kind_of_character_style_and_flag() {
        let chars = [
            '\0',
            ' ',
            'a',
            '\u{7f}',
            '\u{80}',
            'é',
            '\u{7ff}',
            '\u{800}',
            '中',
            '\u{ffff}',
            '\u{10000}',
            '😀',
            '\u{10ffff}',
        ];
        let mut cells = Vec::new();
        for (i, ch) in chars.into_iter().enumerate() {
            for (style, flags) in [(0, 0), (1, 2), (u16::MAX, u16::MAX), (40_000, 21)] {
                cells.push(Cell {
                    ch,
                    style,
                    flags: u16::wrapping_add(flags, i as u16 % 3),
                });
            }
        }
        let rows = rows_of(&[cells]);
        assert_eq!(round_trip(&rows).cells, rows.cells);
    }

    #[test]
    fn packing_works_for_empty_blocks_and_rows_of_any_width() {
        assert!(round_trip(&Rows::default()).cells.is_empty());
        assert_eq!(round_trip(&rows_of(&[vec![], vec![]])).ends, [0, 0]);
        for cols in [1, 80, 200, 1000] {
            let rows = rows_of(
                &(0..BLOCK_ROWS)
                    .map(|n| row(&"y".repeat(cols), cols + n % 2))
                    .collect::<Vec<_>>(),
            );
            let back = round_trip(&rows);
            assert_eq!(back.cells, rows.cells, "{cols} columns");
            assert_eq!(back.ends, rows.ends);
        }
    }

    #[test]
    fn packing_squeezes_text() {
        let rows = rows_of(
            &(0..BLOCK_ROWS)
                .map(|n| row(&format!("line {n} of some text"), 200))
                .collect::<Vec<_>>(),
        );
        let packed = pack(&rows);
        assert!(
            packed.bytes() * 4 < rows.bytes(),
            "{} bytes from {}",
            packed.bytes(),
            rows.bytes()
        );
    }

    // --- blocks (H6.3 R1, R3, R4) ---

    #[test]
    fn rows_read_the_same_in_the_open_block_and_in_closed_ones() {
        let mut history = History::new(BIG, BIG);
        let total = BLOCK_ROWS * 3 + 17;
        for n in 0..total {
            history.push(&numbered(n));
        }
        assert_eq!(history.len(), total);
        assert_eq!(history.sealed.len(), 3);
        assert_eq!(history.open.len(), 17);
        for n in [0, 1, 127, 128, 129, 255, 256, 383, 384, 385, total - 1] {
            assert_eq!(text_of(&history, n), format!("row {n}"), "row {n}");
            assert_eq!(history.cell(n, 0).style, (n % 60_000) as u16);
            assert_eq!(history.cell(n, 15), Cell::BLANK, "blank past the end");
        }
        // Every row, every cell, against what was pushed.
        for n in 0..total {
            let expected = numbered(n);
            for (col, cell) in expected.iter().enumerate() {
                assert_eq!(history.cell(n, col), *cell, "row {n} col {col}");
            }
        }
    }

    #[test]
    fn the_cache_holds_two_blocks_and_gives_them_back() {
        let mut history = History::new(BIG, BIG);
        for n in 0..BLOCK_ROWS * 4 {
            history.push(&numbered(n));
        }
        assert_eq!(history.sealed.len(), 4);
        assert_eq!(history.cached_blocks(), 0, "nothing was read yet");
        history.cell(0, 0);
        assert_eq!(history.cached_blocks(), 1);
        history.cell(BLOCK_ROWS, 0);
        assert_eq!(history.cached_blocks(), 2);
        history.cell(2 * BLOCK_ROWS, 0);
        assert_eq!(history.cached_blocks(), 2, "the oldest slot is reused");
        // Reading a cached block again does not decompress anything.
        let cached = history.cache.borrow().slots.clone();
        history.cell(2 * BLOCK_ROWS + 5, 3);
        history.cell(BLOCK_ROWS + 5, 3);
        let after = history.cache.borrow().slots.clone();
        for (a, b) in cached.iter().zip(&after) {
            assert_eq!(a.as_ref().map(|(id, _)| *id), b.as_ref().map(|(id, _)| *id));
        }
        history.release_cache();
        assert_eq!(history.cached_blocks(), 0);
        assert_eq!(text_of(&history, 3), "row 3", "it reads again");
    }

    #[test]
    fn a_view_across_two_blocks_decompresses_each_once() {
        let mut history = History::new(BIG, BIG);
        for n in 0..BLOCK_ROWS * 3 {
            history.push(&numbered(n));
        }
        history.release_cache();
        for n in BLOCK_ROWS - 12..BLOCK_ROWS + 12 {
            for col in 0..12 {
                history.cell(n, col);
            }
        }
        let ids: Vec<u64> = history
            .cache
            .borrow()
            .slots
            .iter()
            .flatten()
            .map(|(id, _)| *id)
            .collect();
        assert_eq!(ids, [0, 1]);
    }

    #[test]
    fn the_row_cap_is_exact_with_closed_blocks() {
        for cap in [1, 127, 128, 129, 300, 1000] {
            let mut history = History::new(cap, BIG);
            let total = BLOCK_ROWS * 9 + 31;
            for n in 0..total {
                history.push(&numbered(n));
            }
            assert_eq!(history.len(), cap, "cap {cap}");
            assert_eq!(history.discarded(), (total - cap) as u64);
            assert_eq!(text_of(&history, 0), format!("row {}", total - cap));
            assert_eq!(text_of(&history, cap - 1), format!("row {}", total - 1));
        }
    }

    #[test]
    fn lowering_the_cap_in_the_middle_of_a_closed_block_keeps_the_last_rows() {
        let mut history = History::new(BIG, BIG);
        for n in 0..BLOCK_ROWS * 4 {
            history.push(&numbered(n));
        }
        history.set_cap(BLOCK_ROWS * 2 + 50);
        assert_eq!(history.len(), BLOCK_ROWS * 2 + 50);
        let first = BLOCK_ROWS * 2 - 50;
        for n in [0, 49, 50, 177, 305] {
            assert_eq!(text_of(&history, n), format!("row {}", first + n), "{n}");
        }
        // A block is freed when all its rows are dropped.
        assert_eq!(history.sealed.len(), 3);
        history.set_cap(10);
        assert_eq!(
            history.sealed.len(),
            1,
            "the last rows are in the last block"
        );
        assert_eq!(text_of(&history, 0), format!("row {}", BLOCK_ROWS * 4 - 10));
    }

    #[test]
    fn the_absolute_line_of_a_row_does_not_change_while_it_exists() {
        let mut history = History::new(300, BIG);
        for n in 0..1000 {
            history.push(&numbered(n));
            // The row `n` is at `n - discarded` as long as it is here.
            let discarded = history.discarded() as usize;
            if n >= discarded {
                assert_eq!(text_of(&history, n - discarded), format!("row {n}"));
            }
        }
        assert_eq!(history.discarded(), 700);
    }

    #[test]
    fn a_cap_of_one_row_works_even_with_a_closed_block_behind() {
        let mut history = History::new(1, BIG);
        for n in 0..BLOCK_ROWS * 2 + 5 {
            history.push(&numbered(n));
        }
        assert_eq!(history.len(), 1);
        assert_eq!(text_of(&history, 0), format!("row {}", BLOCK_ROWS * 2 + 4));
    }

    // --- the limit in bytes (H6.3 R5) ---

    #[test]
    fn the_bytes_are_what_the_blocks_take() {
        let mut history = History::new(BIG, BIG);
        assert_eq!(history.bytes(), 0);
        history.push(&row("abcd", 80));
        assert_eq!(history.bytes(), 4 * CELL_BYTES + 4);
        for n in 0..BLOCK_ROWS * 2 {
            history.push(&numbered(n));
        }
        let closed: usize = history.sealed.iter().map(Packed::bytes).sum();
        assert_eq!(history.bytes(), closed + history.open.bytes());
        history.clear();
        assert_eq!(history.bytes(), 0);
    }

    #[test]
    fn the_limit_holds_and_the_history_is_at_most_a_block_below_it() {
        let limit = 40_000;
        let mut history = History::new(BIG, limit);
        let mut seen = Vec::new();
        for n in 0..20_000 {
            history.push(&row(&format!("a line of text, number {n}"), 120));
            assert!(history.bytes() <= limit, "{} bytes", history.bytes());
            seen.push(history.len());
        }
        // The rows kept are the last ones.
        let kept = history.len();
        assert!(kept > 0);
        assert_eq!(
            (0..16)
                .map(|c| history.cell(kept - 1, c).ch)
                .collect::<String>()
                .trim_end(),
            "a line of text,"
        );
        // Once full, the history is never more than a raw block below the limit: only
        // whole blocks are freed.
        let raw_block = BLOCK_ROWS * (120 * CELL_BYTES + size_of::<u32>());
        assert!(
            history.bytes() + raw_block > limit,
            "{} bytes",
            history.bytes()
        );
        assert!(seen.iter().max().unwrap() > &BLOCK_ROWS);
    }

    #[test]
    fn a_limit_of_zero_keeps_nothing_and_a_tiny_one_keeps_what_fits() {
        let mut history = History::new(BIG, 0);
        assert!(!history.push(&row("a", 4)));
        assert_eq!((history.len(), history.bytes()), (0, 0));

        let mut history = History::new(BIG, 100);
        for n in 0..1000 {
            history.push(&numbered(n));
            assert!(history.bytes() <= 100);
        }
        assert!(history.len() <= BLOCK_ROWS);
    }

    #[test]
    fn lowering_the_limit_drops_at_once_and_raising_it_does_nothing() {
        let mut history = History::new(BIG, BIG);
        for n in 0..BLOCK_ROWS * 6 {
            history.push(&row(&format!("a line of text, number {n}"), 100));
        }
        let before = history.len();
        history.set_limit(history.bytes() / 2);
        assert!(history.len() < before);
        assert!(history.bytes() <= history.limit());
        let after = history.len();
        history.set_limit(BIG);
        assert_eq!(history.len(), after);
        history.set_limit(0);
        assert_eq!((history.len(), history.bytes()), (0, 0));
    }

    #[test]
    fn both_caps_hold_and_the_one_reached_first_wins() {
        let mut by_rows = History::new(100, BIG);
        let mut by_bytes = History::new(BIG, 100_000);
        let mut both = History::new(100, 100_000);
        for n in 0..5000 {
            let row = row(&format!("a line of text, number {n}"), 100);
            by_rows.push(&row);
            by_bytes.push(&row);
            both.push(&row);
        }
        assert_eq!(by_rows.len(), 100);
        assert!(
            by_bytes.len() > 100,
            "the bytes allow more than a hundred rows"
        );
        assert!(both.len() <= 100 && both.bytes() <= 100_000);
    }

    // --- clearing (H6.3 R6) ---

    #[test]
    fn clearing_gives_everything_back_and_counts_the_rows() {
        let mut history = History::new(BIG, BIG);
        for n in 0..BLOCK_ROWS * 3 + 9 {
            history.push(&numbered(n));
        }
        history.cell(0, 0);
        history.cell(BLOCK_ROWS, 0);
        let total = history.len() as u64;
        history.clear();
        assert_eq!(
            (history.len(), history.bytes(), history.cached_blocks()),
            (0, 0, 0)
        );
        assert_eq!(history.discarded(), total);
        assert_eq!(history.open.cells.capacity(), 0);
        history.push(&numbered(7));
        assert_eq!(text_of(&history, 0), "row 7");
    }

    #[test]
    fn a_block_that_goes_leaves_the_cache() {
        let mut history = History::new(BLOCK_ROWS * 2, BIG);
        for n in 0..BLOCK_ROWS * 2 {
            history.push(&numbered(n));
        }
        history.cell(0, 0);
        assert_eq!(history.cached_blocks(), 1);
        for n in 0..BLOCK_ROWS * 2 {
            history.push(&numbered(n));
        }
        assert_eq!(history.cached_blocks(), 0, "the block it held is gone");
        assert_eq!(text_of(&history, 0), "row 0");
    }

    #[test]
    fn a_reader_holds_one_block_and_leaves_the_cache_alone() {
        let mut history = History::new(10_000, usize::MAX);
        for index in 0..(3 * BLOCK_ROWS + 5) {
            let ch = char::from_u32('a' as u32 + (index % 26) as u32).unwrap();
            history.push(&[Cell { ch, ..Cell::BLANK }]);
        }
        let _ = history.cell(0, 0);
        let cached = history.cached_blocks();
        let before = READER_UNPACKS.with(std::cell::Cell::get);
        let mut reader = BlockReader::default();
        for index in 0..history.len() {
            let expected = char::from_u32('a' as u32 + (index % 26) as u32).unwrap();
            assert_eq!(
                history.row_with(index, &mut reader)[0].ch,
                expected,
                "{index}"
            );
        }
        // Each closed block once; the open one is read as it is.
        assert_eq!(READER_UNPACKS.with(std::cell::Cell::get) - before, 3);
        assert_eq!(history.cached_blocks(), cached, "the cache is not touched");
    }
}
