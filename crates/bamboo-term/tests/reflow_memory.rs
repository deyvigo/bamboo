//! Reflow (H6.5): re-wrapping a full history keeps its peak memory is the old history
//! plus the new one (not an uncompressed copy), an empty one costs nothing, and many
//! reflows do not make the heap grow. Lives in its own test binary because `dhat`
//! installs a global allocator and allows one profiler at a time.

use bamboo_term::{Processor, Terminal};

#[global_allocator]
static ALLOCATOR: dhat::Alloc = dhat::Alloc;

const ROWS: usize = 10_000;

/// `lines` rows of 200 mixed letters and spaces, each ended by a line break.
fn text(lines: usize) -> Vec<u8> {
    let mut state = 0x9e37_79b9_7f4a_7c15u64;
    let mut out = String::new();
    for _ in 0..lines {
        for _ in 0..200 {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            out.push(if state.is_multiple_of(7) {
                ' '
            } else {
                (b'a' + (state % 26) as u8) as char
            });
        }
        out.push_str("\r\n");
    }
    out.into_bytes()
}

#[test]
fn reflowing_a_full_history_is_fast_and_bounded() {
    let _profiler = dhat::Profiler::builder().testing().build();
    let processor = &mut Processor::new();

    // An empty history costs nothing to re-wrap.
    let mut empty = Terminal::new(24, 200);
    let before = dhat::HeapStats::get();
    for width in [80, 200, 33, 200] {
        empty.resize(24, width);
    }
    let after = dhat::HeapStats::get();
    assert_eq!(empty.history_len(), 0);
    assert!(
        after.curr_bytes <= before.curr_bytes + 64 * 1024,
        "an empty history grew the heap from {} to {}",
        before.curr_bytes,
        after.curr_bytes
    );
    drop(empty);

    let mut terminal = Terminal::new(40, 200);
    processor.advance(&mut terminal, &text(ROWS + 40));
    assert_eq!(terminal.history_len(), ROWS);
    let full = dhat::HeapStats::get().curr_bytes;

    // The time is checked by `reflow_of_a_full_history_stays_under_budget`: `dhat` slows
    // every allocation, so it says nothing here.
    terminal.resize(40, 120);

    // The peak held the old history and the new one, and nothing like an uncompressed
    // copy (16 MB).
    let peak = dhat::HeapStats::get().max_bytes;
    assert!(
        peak < full + 2 * 8 * 1024 * 1024,
        "peak {peak} over the {full} of the full history"
    );

    // After many reflows the heap is what it was.
    terminal.resize(40, 200);
    let settled = dhat::HeapStats::get().curr_bytes;
    for _ in 0..50 {
        terminal.resize(40, 130);
        terminal.resize(40, 200);
    }
    let end = dhat::HeapStats::get().curr_bytes;
    assert!(
        end <= settled + settled / 10 + 256 * 1024,
        "the heap grew from {settled} to {end}"
    );
}
