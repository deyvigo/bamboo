//! A session: one shell, its PTY, its terminal and the thread that reads it. Each tab is
//! one; the window draws the one of the active tab.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use utrr_pty::{Pty, Size, SpawnOptions};
use utrr_term::{Processor, Terminal};
use winit::event_loop::EventLoopProxy;

use crate::app::UserEvent;
use crate::settings::Settings;
use crate::shared::{self, Shared};

/// Tells the events of one session from those of another.
pub type SessionId = u64;

pub type SharedTerminal = Arc<Shared>;

pub struct Session {
    pub id: SessionId,
    /// What its tab shows: the name of the shell.
    pub label: String,
    pub terminal: SharedTerminal,
    pub pty: Pty,
    /// Set while an `Output` event of this session is queued, so output bursts wake the
    /// loop once.
    pub output_pending: Arc<AtomicBool>,
    /// The `(rows, cols)` its terminal and its PTY were last given. A tab in the
    /// background keeps them until it is shown again.
    pub grid: (usize, usize),
}

impl Session {
    /// Starts the user's shell in a terminal of `grid` cells set up from `settings`, each
    /// cell being `cell` pixels. Its output and its end are sent to the event loop with
    /// `id`.
    pub fn spawn(
        id: SessionId,
        settings: &Settings,
        cell: (u32, u32),
        grid: (usize, usize),
        proxy: EventLoopProxy<UserEvent>,
    ) -> anyhow::Result<Self> {
        let mut terminal = Terminal::new(grid.0, grid.1);
        configure(&mut terminal, settings);
        terminal.set_cell_pixels(cell.0, cell.1);
        let terminal: SharedTerminal = Arc::new(Shared::new(terminal));
        let output_pending = Arc::new(AtomicBool::new(false));

        let mut options = SpawnOptions::default_shell();
        options.size = pty_size(grid.0, grid.1);
        let label = shell_label(&options.program);

        let reader_terminal = Arc::clone(&terminal);
        let pending = Arc::clone(&output_pending);
        let data_proxy = proxy.clone();
        let mut processor = Processor::new();
        let pty = Pty::spawn(
            &options,
            move |bytes| {
                shared::parse(&reader_terminal, &mut processor, bytes);
                if !pending.swap(true, Ordering::AcqRel) {
                    // The event loop may already be gone when the window was closed first.
                    let _ = data_proxy.send_event(UserEvent::Output(id));
                }
            },
            move |status| {
                let _ = proxy.send_event(UserEvent::ShellExited(id, status));
            },
        )?;
        tracing::info!(shell = ?options.program, pid = pty.pid(), id, "shell started");
        Ok(Self {
            id,
            label,
            terminal,
            pty,
            output_pending,
            grid,
        })
    }

    /// Gives the terminal and the shell `grid` cells, if they do not have them yet. The
    /// terminal goes first, so output still written for the old size is read with the new.
    pub fn resize(&mut self, grid: (usize, usize)) {
        if grid == self.grid {
            return;
        }
        self.terminal.lock().resize(grid.0, grid.1);
        if let Err(error) = self.pty.resize(pty_size(grid.0, grid.1)) {
            tracing::warn!(%error, "failed to resize the shell's terminal");
        }
        self.grid = grid;
    }

    pub fn write_all(&self, bytes: &[u8]) {
        if let Err(error) = self.pty.write_all(bytes) {
            tracing::warn!(%error, "failed to write to the shell");
        }
    }

    /// Writes to the shell the replies to the queries its program made (device
    /// attributes, cursor position, colors). It happens on the interface thread and not
    /// on the one that reads the shell, which must never wait on a program that does not
    /// read.
    pub fn flush_replies(&self) {
        let replies = self.terminal.lock().take_replies();
        if !replies.is_empty() {
            self.write_all(&replies);
        }
    }
}

/// Gives a terminal what the configuration says about it: history, cursor and the
/// colors it answers the queries of the programs with.
pub fn configure(terminal: &mut Terminal, settings: &Settings) {
    terminal.set_scrollback_lines(settings.scrollback_lines);
    terminal.set_scrollback_limit(settings.scrollback_limit);
    terminal.set_default_cursor_style(settings.cursor_style);
    terminal.set_default_colors(
        color_bytes(settings.foreground),
        color_bytes(settings.background),
    );
}

/// The name of a tab until titles come (H8.4): the file name of the shell.
pub fn shell_label(program: &Path) -> String {
    program
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "shell".to_string())
}

pub fn pty_size(rows: usize, cols: usize) -> Size {
    let clamp = |value: usize| u16::try_from(value).unwrap_or(u16::MAX);
    Size {
        rows: clamp(rows),
        cols: clamp(cols),
    }
}

pub fn color_bytes(color: utrr_render::Rgb) -> [u8; 3] {
    [color.r, color.g, color.b]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tab_is_named_after_its_shell() {
        assert_eq!(shell_label(Path::new("/bin/zsh")), "zsh");
        assert_eq!(shell_label(Path::new("/opt/homebrew/bin/fish")), "fish");
        assert_eq!(shell_label(Path::new("bash")), "bash");
        assert_eq!(shell_label(Path::new("/")), "shell");
    }

    #[test]
    fn the_size_of_the_shell_is_clamped_to_what_the_pty_holds() {
        let size = pty_size(24, 100_000);
        assert_eq!((size.rows, size.cols), (24, u16::MAX));
    }
}
