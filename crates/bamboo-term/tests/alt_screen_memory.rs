//! The alternate screen is allocated on entering and freed on leaving, and going in and
//! out over and over does not grow the heap. Lives in its own test binary because `dhat`
//! installs a global allocator and allows one profiler at a time.

use bamboo_term::{Processor, Terminal};

#[global_allocator]
static ALLOCATOR: dhat::Alloc = dhat::Alloc;

const ROWS: usize = 60;
const COLS: usize = 200;
/// The bytes of one grid: a cell is 8 bytes.
const GRID_BYTES: usize = ROWS * COLS * 8;

#[test]
fn the_alternate_screen_costs_memory_only_while_it_is_in_use() {
    let _profiler = dhat::Profiler::builder().testing().build();
    let mut terminal = Terminal::new(ROWS, COLS);
    let mut processor = Processor::new();
    // One full cycle first, so the parser and the buffers have their final size.
    processor.advance(&mut terminal, b"\x1b[?1049h\x1b[?1049l");
    let outside = dhat::HeapStats::get().curr_bytes;

    // Entering allocates one grid.
    processor.advance(&mut terminal, b"\x1b[?1049h");
    let inside = dhat::HeapStats::get().curr_bytes;
    assert!(terminal.alternate_screen());
    let extra = inside - outside;
    assert!(
        (GRID_BYTES..GRID_BYTES + 1024).contains(&extra),
        "entering added {extra} bytes, one grid is {GRID_BYTES}"
    );

    // Leaving gives it back.
    processor.advance(&mut terminal, b"\x1b[?1049l");
    assert_eq!(
        dhat::HeapStats::get().curr_bytes,
        outside,
        "leaving gave the memory back"
    );

    // And going in and out over and over does not grow the heap.
    let cycle = b"\x1b[?1049h\x1b[1;1Hvim\x1b[2J\x1b[?1049l\x1b[?1047h\x1b[?1047l";
    for _ in 0..1_000 {
        processor.advance(&mut terminal, cycle);
    }
    assert_eq!(dhat::HeapStats::get().curr_bytes, outside);
    assert!(!terminal.alternate_screen());
}
