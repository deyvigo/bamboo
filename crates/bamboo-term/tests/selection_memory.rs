//! Selecting costs nothing: the selection is two points and a kind, so starting, dragging
//! and clearing one allocates nothing. Only reading the text allocates, and it gives the
//! memory back. Lives in its own test binary because `dhat` installs a global allocator
//! and allows one profiler at a time.

use bamboo_term::{Processor, SelectionKind, Terminal};

#[global_allocator]
static ALLOCATOR: dhat::Alloc = dhat::Alloc;

#[test]
fn selecting_does_not_allocate_and_copying_gives_the_memory_back() {
    let _profiler = dhat::Profiler::builder().testing().build();
    let mut terminal = Terminal::new(24, 200);
    let mut processor = Processor::new();
    let text = format!("{}\r\n", "x".repeat(150)).repeat(200);
    processor.advance(&mut terminal, text.as_bytes());

    let before = dhat::HeapStats::get();
    terminal.select_start(SelectionKind::Line, 0, 0);
    for row in 0..24 {
        terminal.select_update(row, 199);
    }
    terminal.scroll_up(10);
    terminal.select_update(3, 50);
    terminal.select_clear();
    terminal.select_start(SelectionKind::Word, 5, 5);
    let after = dhat::HeapStats::get();
    assert_eq!(after.total_blocks, before.total_blocks, "no allocation");

    // A whole screen of selection, copied: the text is the only memory it takes.
    terminal.scroll_to_bottom();
    terminal.select_start(SelectionKind::Line, 0, 0);
    terminal.select_update(23, 0);
    let held = dhat::HeapStats::get().curr_bytes;
    let copied = terminal.selection_text().expect("a selection");
    assert!(copied.len() > 3_000);
    drop(copied);
    assert_eq!(
        dhat::HeapStats::get().curr_bytes,
        held,
        "copying keeps nothing"
    );
}
