//! PTY, shell spawning and resizing (TIOCSWINSZ).

mod options;
mod pty;

pub use options::{Size, SpawnOptions};
pub use pty::{ForegroundProcess, ProcessInfo, Pty, hostname};
