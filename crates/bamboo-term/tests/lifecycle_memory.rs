//! A terminal used with everything that allocates (a compressed history, the alternate
//! screen, links, styles, a search) and then dropped gives back all its memory: after a
//! first round that fills what lives for the whole process, more rounds leave the heap
//! exactly where it was (H12.2). Lives in its own test binary because `dhat` installs a
//! global allocator and allows one profiler at a time.

use bamboo_term::{Processor, Terminal};

#[global_allocator]
static ALLOCATOR: dhat::Alloc = dhat::Alloc;

fn output() -> Vec<u8> {
    let mut data = Vec::new();
    for i in 0..3_000 {
        data.extend_from_slice(
            format!(
                "\x1b[3{}mline {i} \x1b]8;;https://example.com/{i}\x07link\x1b]8;;\x07 \
                 lorem ipsum dolor sit amet 漢字 https://plain.example/{i}\x1b[0m\r\n",
                i % 8
            )
            .as_bytes(),
        );
    }
    // The alternate screen, written to and left.
    data.extend_from_slice(b"\x1b[?1049h\x1b[2J\x1b[1;1Hfull screen program\x1b[?1049l");
    data
}

fn round(data: &[u8]) {
    let mut terminal = Terminal::new(50, 200);
    terminal.set_scrollback_lines(2_000);
    let mut processor = Processor::new();
    for slice in data.chunks(8 * 1024) {
        processor.advance(&mut terminal, slice);
    }
    terminal.search("lorem");
    terminal.search_step(true);
    assert!(terminal.search_count().is_some_and(|(_, total)| total > 0));
    terminal.search_end(true);
    let _ = terminal.link_at(0, 10);
    drop(processor);
    drop(terminal);
}

#[test]
fn a_terminal_dropped_gives_back_all_its_memory() {
    let data = output();
    let _profiler = dhat::Profiler::builder().testing().build();
    round(&data);
    let before = dhat::HeapStats::get().curr_bytes;
    for _ in 0..3 {
        round(&data);
    }
    let after = dhat::HeapStats::get().curr_bytes;
    dhat::assert_eq!(after, before);
}
