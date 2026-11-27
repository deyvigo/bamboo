//! Parsing a huge dump in slices allocates nothing that stays: with the history at its
//! cap, the heap does not grow. Lives in its own test binary because `dhat` installs a
//! global allocator and allows one profiler at a time.

use bamboo_term::{Processor, Terminal};

#[global_allocator]
static ALLOCATOR: dhat::Alloc = dhat::Alloc;

fn dump(lines: usize) -> Vec<u8> {
    let mut data = Vec::new();
    for i in 0..lines {
        data.extend_from_slice(
            format!(
                "\x1b[3{}mline {i} lorem ipsum dolor sit amet consectetur\x1b[0m\r\n",
                i % 8
            )
            .as_bytes(),
        );
    }
    data
}

fn feed(processor: &mut Processor, terminal: &mut Terminal, data: &[u8]) {
    for slice in data.chunks(8 * 1024) {
        processor.advance(terminal, slice);
    }
}

#[test]
fn a_huge_dump_does_not_grow_the_heap_once_the_history_is_full() {
    let _profiler = dhat::Profiler::builder().testing().build();
    let mut terminal = Terminal::new(50, 200);
    terminal.set_scrollback_lines(1_000);
    let mut processor = Processor::new();
    let warm_up = dump(20_000);
    feed(&mut processor, &mut terminal, &warm_up);
    let before = dhat::HeapStats::get().curr_bytes;

    // About 13 MB: many history blocks, short enough for a debug build.
    let big = dump(200_000);
    let during = dhat::HeapStats::get().curr_bytes - before;
    feed(&mut processor, &mut terminal, &big);
    let after = dhat::HeapStats::get().curr_bytes;
    drop(big);

    let growth = after as i64 - (before + during) as i64;
    assert!(
        growth.abs() < 256 * 1024,
        "the heap changed by {growth} bytes"
    );
    assert_eq!(terminal.history_len(), 1_000);
}
