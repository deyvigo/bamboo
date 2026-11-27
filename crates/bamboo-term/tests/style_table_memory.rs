//! The style table must not grow with the amount of text, only with the number of
//! distinct styles. Lives in its own test binary because `dhat` installs a global
//! allocator and allows one profiler at a time.

use bamboo_term::{Processor, Terminal};

#[global_allocator]
static ALLOCATOR: dhat::Alloc = dhat::Alloc;

/// A burst that uses three styles over and over, with line feeds so it scrolls.
fn burst(lines: usize) -> Vec<u8> {
    let mut text = String::new();
    for _ in 0..lines {
        text.push_str("\x1b[1;31mred\x1b[0m plain \x1b[38;2;1;2;3mrgb\x1b[48;5;17m x\x1b[0m\r\n");
    }
    text.into_bytes()
}

#[test]
fn repeating_styles_does_not_grow_the_heap() {
    let _profiler = dhat::Profiler::builder().testing().build();
    let mut terminal = Terminal::new(24, 80);
    // This test is about the style table; the history grows with the lines on purpose
    // and has its own test (`history_memory.rs`).
    terminal.set_scrollback_lines(0);
    let mut processor = Processor::new();
    let warm_up = burst(1_000);
    let long = burst(100_000);
    // The inputs above are the test's own memory, not the terminal's.
    let base = dhat::HeapStats::get();

    // The first burst creates every style and sizes every buffer.
    processor.advance(&mut terminal, &warm_up);
    let styles = terminal.styles().len();
    let before = dhat::HeapStats::get();

    processor.advance(&mut terminal, &long);
    let after = dhat::HeapStats::get();

    assert_eq!(terminal.styles().len(), styles, "no new styles");
    assert_eq!(
        styles, 4,
        "default, red bold, truecolor, background-only erase"
    );
    assert_eq!(
        after.curr_bytes, before.curr_bytes,
        "100 000 more lines left the live heap unchanged"
    );
    // The terminal with its table is small: the grid plus a handful of styles.
    let own = before.curr_bytes - base.curr_bytes;
    assert!(own < 64 * 1024, "{own} bytes");
}
