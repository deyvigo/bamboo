//! The history costs what its text costs: nothing when it is empty, the cells of a row
//! without its trailing blanks, and no more than its cap however much is written. Lives in
//! its own test binary because `dhat` installs a global allocator and allows one profiler
//! at a time.

use utrr_term::{Processor, Terminal};

#[global_allocator]
static ALLOCATOR: dhat::Alloc = dhat::Alloc;

const COLS: usize = 200;
/// The bytes of one cell.
const CELL: usize = 8;
/// What the queue of rows may take besides the cells: one 16-byte slot per row, with the
/// room a growing queue leaves free (up to twice the rows).
const SLOTS: usize = 2 * 16 * 10_000;

/// `lines` rows of `width` characters.
fn text(lines: usize, width: usize) -> Vec<u8> {
    let line = format!("{}\r\n", "x".repeat(width));
    line.repeat(lines).into_bytes()
}

#[test]
fn the_history_costs_what_its_text_costs_and_never_more_than_its_cap() {
    let _profiler = dhat::Profiler::builder().testing().build();
    let mut terminal = Terminal::new(24, COLS);
    let mut processor = Processor::new();
    let rows = text(10_000, 40);
    let warm_up = text(3_000, 40);
    let long = text(100_000, 40);
    let blank_rows = text(10_000, 0);
    // The inputs are the test's own memory, not the terminal's.
    processor.advance(&mut terminal, b"warm up\r\n");
    let empty = dhat::HeapStats::get().curr_bytes;
    assert_eq!(terminal.history_len(), 0);

    // 10 000 rows of 40 characters, on a screen of 200 columns: 40 cells each, not 200.
    processor.advance(&mut terminal, &rows);
    let kept = terminal.history_len();
    assert!(kept >= 9_900, "{kept} rows kept");
    let extra = dhat::HeapStats::get().curr_bytes - empty;
    let text_bytes = kept * 40 * CELL;
    assert!(
        (text_bytes..text_bytes + SLOTS).contains(&extra),
        "{kept} rows of 40 characters took {extra} bytes, their text is {text_bytes}"
    );
    assert!(
        extra < kept * COLS * CELL / 3,
        "far from a row per screen width"
    );

    // Blank rows cost their slot in the queue and nothing else.
    let mut blanks = Terminal::new(24, COLS);
    processor.advance(&mut blanks, b"warm up\r\n");
    let before = dhat::HeapStats::get().curr_bytes;
    processor.advance(&mut blanks, &blank_rows);
    let blank = dhat::HeapStats::get().curr_bytes - before;
    assert!(blank < SLOTS, "10 000 blank rows took {blank} bytes");

    // However much is written, the history stays inside its cap. The profiler runs one
    // test at a time, so this goes on in the same one.
    drop((terminal, blanks));
    let mut terminal = Terminal::new(24, COLS);
    terminal.set_scrollback_lines(1_000);
    processor.advance(&mut terminal, &warm_up);
    assert_eq!(terminal.history_len(), 1_000);
    let before = dhat::HeapStats::get().curr_bytes;

    processor.advance(&mut terminal, &long);
    assert_eq!(terminal.history_len(), 1_000);
    assert_eq!(
        dhat::HeapStats::get().curr_bytes,
        before,
        "100 000 more lines left the live heap unchanged"
    );
}
