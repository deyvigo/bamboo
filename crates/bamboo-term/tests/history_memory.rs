//! The history is compressed (H6.3): 10 000 rows of 200 columns take at most 8 MB, even
//! with the text that compresses worst; it costs nothing when empty, and it never takes
//! more than its caps however much is written. Lives in its own test binary because
//! `dhat` installs a global allocator and allows one profiler at a time.

use bamboo_term::{Processor, Terminal};

#[global_allocator]
static ALLOCATOR: dhat::Alloc = dhat::Alloc;

const COLS: usize = 200;
const ROWS: usize = 10_000;
const BUDGET: usize = 8 * 1024 * 1024;

/// A cheap, repeatable stream of numbers.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

/// `lines` rows that fill the screen's width, from `pick`.
fn rows(lines: usize, mut pick: impl FnMut(&mut Rng) -> char) -> Vec<u8> {
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    let mut out = String::new();
    for _ in 0..lines {
        // A wide character takes two columns.
        let mut width = 0;
        while width < COLS {
            let ch = pick(&mut rng);
            width += if ch.is_ascii() { 1 } else { 2 };
            if width <= COLS {
                out.push(ch);
            }
        }
        out.push_str("\r\n");
    }
    out.into_bytes()
}

fn letter(rng: &mut Rng) -> char {
    (b'a' + (rng.next() % 26) as u8) as char
}

fn wide(rng: &mut Rng) -> char {
    char::from_u32(0x4e00 + (rng.next() % 3000) as u32).unwrap()
}

#[test]
fn the_history_is_small_empty_or_full_and_bounded_by_its_caps() {
    let _profiler = dhat::Profiler::builder().testing().build();
    let processor = &mut Processor::new();
    let letters = rows(ROWS + 100, letter);
    let wides = rows(ROWS + 100, wide);
    let long = rows(100_000, letter);

    // Empty: nothing beyond the screen.
    let mut terminal = Terminal::new(24, COLS);
    processor.advance(&mut terminal, b"warm up\r\n");
    assert_eq!(terminal.history_len(), 0);
    assert_eq!(terminal.history_bytes(), 0);

    // 10 000 rows of random letters, then of random wide characters (the text that
    // compresses worst): the heap the history holds stays inside the budget.
    for (name, input) in [("letters", &letters), ("wide characters", &wides)] {
        let mut terminal = Terminal::new(24, COLS);
        processor.advance(&mut terminal, b"warm up\r\n");
        let before = dhat::HeapStats::get().curr_bytes;
        processor.advance(&mut terminal, input);
        let kept = terminal.history_len();
        assert!(kept >= ROWS, "{kept} rows kept of {name}");
        let held = dhat::HeapStats::get().curr_bytes - before;
        assert!(held <= BUDGET, "{kept} rows of {name} hold {held} bytes");
        assert!(terminal.history_bytes() <= held);
        println!("{name}: {kept} rows, {held} bytes of heap");
    }

    // Reading the history, block after block, takes memory for two blocks and gives it
    // back on the way down; a view that stays in one place reserves nothing more.
    let mut terminal = Terminal::new(24, COLS);
    processor.advance(&mut terminal, &letters);
    let live = dhat::HeapStats::get().curr_bytes;
    terminal.scroll_to_top();
    let reading = dhat::HeapStats::get().curr_bytes;
    let mut total = 0;
    for _ in 0..50 {
        terminal.scroll_down(500);
        total += (0..COLS)
            .filter(|col| terminal.view_cell(0, *col).ch != ' ')
            .count();
    }
    assert!(total > 0);
    assert!(
        dhat::HeapStats::get().curr_bytes <= reading + 2 * 128 * COLS * 8 + 64 * 1024,
        "the cache holds two blocks"
    );
    terminal.scroll_to_bottom();
    assert!(
        dhat::HeapStats::get().curr_bytes <= live + 1024,
        "back on the live screen the decompressed blocks are gone"
    );
    drop(terminal);

    // Cleared, everything goes.
    let mut terminal = Terminal::new(24, COLS);
    processor.advance(&mut terminal, b"warm up\r\n");
    let empty = dhat::HeapStats::get().curr_bytes;
    processor.advance(&mut terminal, &letters);
    processor.advance(&mut terminal, b"\x1b[3J");
    assert_eq!(terminal.history_bytes(), 0);
    assert!(dhat::HeapStats::get().curr_bytes <= empty + 64 * 1024);
    drop(terminal);

    // However much is written, the history stays inside its caps and the heap does not
    // grow once they are reached.
    for limit in [None, Some(1024 * 1024)] {
        let mut terminal = Terminal::new(24, COLS);
        match limit {
            Some(bytes) => terminal.set_scrollback_limit(bytes),
            None => terminal.set_scrollback_lines(1_000),
        }
        processor.advance(&mut terminal, &letters);
        let before = dhat::HeapStats::get().curr_bytes;
        let before_len = terminal.history_len();
        processor.advance(&mut terminal, &long);
        if limit.is_none() {
            assert_eq!(terminal.history_len(), 1_000);
        } else {
            assert!(terminal.history_bytes() <= 1024 * 1024);
        }
        let grown = dhat::HeapStats::get().curr_bytes.saturating_sub(before);
        assert!(
            grown <= 256 * 1024,
            "100 000 more lines grew the heap by {grown} bytes ({limit:?}, was {before_len} rows)"
        );
    }
}
