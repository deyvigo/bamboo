//! The terminal shared between the interface and the thread that reads the PTY.
//!
//! `std`'s `Mutex` is not fair: a reader that takes it again right after releasing it
//! can keep the interface out for as long as a dump lasts. The interface announces
//! itself before asking, and the reader yields between slices while someone is waiting.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use bamboo_term::{Processor, Terminal};

/// The most bytes parsed under one hold of the terminal.
pub const PARSE_SLICE: usize = 8 * 1024;

pub struct Shared<T = Terminal> {
    inner: Mutex<T>,
    /// Threads of the interface that asked for the lock and do not have it yet.
    ui_waiting: AtomicU32,
}

impl<T> Shared<T> {
    pub fn new(value: T) -> Self {
        Self {
            inner: Mutex::new(value),
            ui_waiting: AtomicU32::new(0),
        }
    }

    /// Locks for the interface. Waits at most for the slice being parsed.
    pub fn lock(&self) -> MutexGuard<'_, T> {
        self.ui_waiting.fetch_add(1, Ordering::AcqRel);
        let guard = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
        self.ui_waiting.fetch_sub(1, Ordering::AcqRel);
        guard
    }

    /// Locks for the reader thread, after giving way to the interface.
    pub fn lock_for_parser(&self) -> MutexGuard<'_, T> {
        while self.ui_waiting.load(Ordering::Acquire) > 0 {
            std::thread::yield_now();
        }
        // A poisoned lock only means another thread panicked; the grid is still usable.
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Parses `bytes` in slices of at most [`PARSE_SLICE`], releasing the terminal between
/// them. The parser keeps its state, so a sequence split between slices is the same.
pub fn parse(shared: &Shared, processor: &mut Processor, bytes: &[u8]) {
    for slice in bytes.chunks(PARSE_SLICE) {
        processor.advance(&mut shared.lock_for_parser(), slice);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;
    use std::time::{Duration, Instant};

    use super::*;

    fn text(lines: usize) -> Vec<u8> {
        let mut data = Vec::new();
        for i in 0..lines {
            data.extend_from_slice(
                format!(
                    "\x1b[3{}mline {i} héllo wörld 日本語 lorem ipsum dolor sit amet\x1b[0m\r\n",
                    i % 8
                )
                .as_bytes(),
            );
        }
        data
    }

    fn screen(terminal: &Terminal) -> Vec<char> {
        let mut out = Vec::new();
        for row in 0..terminal.rows() {
            for col in 0..terminal.cols() {
                out.push(terminal.view_cell(row, col).ch);
            }
        }
        out
    }

    #[test]
    fn slicing_does_not_change_the_result() {
        let data = text(5_000);
        let mut whole = Terminal::new(24, 80);
        Processor::new().advance(&mut whole, &data);

        let shared = Shared::new(Terminal::new(24, 80));
        let mut processor = Processor::new();
        // Reads of odd sizes split sequences and UTF-8 at every kind of position.
        for chunk in data.chunks(10_007) {
            parse(&shared, &mut processor, chunk);
        }
        assert_eq!(screen(&shared.lock()), screen(&whole));
        assert_eq!(shared.lock().history_len(), whole.history_len());
    }

    /// The property is "the reader does not take the lock again while the interface
    /// waits", not a duration: a time bound depends on how loaded the machine is.
    #[test]
    fn the_interface_waits_only_for_a_slice() {
        const SAMPLES: usize = 50;
        let shared = Arc::new(Shared::new(0u64));
        let done = Arc::new(AtomicBool::new(false));
        let reader = {
            let (shared, done) = (Arc::clone(&shared), Arc::clone(&done));
            std::thread::spawn(move || {
                // Holds taken back to back while the interface was already waiting.
                let (mut streak, mut worst) = (0u32, 0u32);
                while !done.load(Ordering::Acquire) {
                    let mut guard = shared.lock_for_parser();
                    if shared.ui_waiting.load(Ordering::Acquire) > 0 {
                        streak += 1;
                        worst = worst.max(streak);
                    } else {
                        streak = 0;
                    }
                    *guard += 1;
                    let start = Instant::now();
                    while start.elapsed() < Duration::from_micros(200) {
                        std::hint::spin_loop();
                    }
                }
                worst
            })
        };
        for _ in 0..SAMPLES {
            std::thread::sleep(Duration::from_millis(1));
            drop(shared.lock());
        }
        done.store(true, Ordering::Release);
        let worst = reader.join().unwrap();
        // One hold may slip in between the reader's check and the interface announcing
        // itself; a second one in a row would mean the reader is not giving way.
        assert!(
            worst <= 1,
            "the reader took the lock {worst} times while waited on"
        );
        assert!(*shared.lock() > 0, "the reader never ran");
    }
}
