//! A session: one shell, its PTY, its terminal and the thread that reads it. Each tab is
//! one; the window draws the one of the active tab.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use bamboo_pty::{Pty, Size, SpawnOptions};
use bamboo_term::{Processor, Terminal};
use bamboo_ui::{ProgramTitle, TitleFormat, TitleVars};
use winit::event_loop::EventLoopProxy;

use crate::app::UserEvent;
use crate::settings::Settings;
use crate::shared::{self, Shared};

/// Tells the events of one session from those of another.
pub type SessionId = u64;

pub type SharedTerminal = Arc<Shared>;

pub struct Session {
    pub id: SessionId,
    /// The name of the shell, the title when nothing else gives one.
    pub shell: String,
    /// The title made for its tab (`tab-title-format`, or the title its program set).
    pub title: String,
    /// The name given to its tab by hand, shown instead of the title.
    pub name: Option<String>,
    /// The last folder of its directory, for the sidebar: `~`, `dev`. Empty until the
    /// system tells it.
    pub folder: String,
    /// It wrote something while in the background: its tab has the line of activity.
    pub activity: bool,
    /// When its tab last stopped being the active one.
    pub left_at: Option<Instant>,
    /// When its title is to be made again, after it wrote output.
    pub title_due: Option<Instant>,
    /// Which title of its program the tab shows.
    pub program_title: ProgramTitle,
    /// A command was entered in it: a line typed or pasted reached its shell. Until then
    /// its first prompt shows the title of the shell.
    pub entered: Cell<bool>,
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
    /// Starts the user's shell in `cwd` (`None` is Bamboo's own directory), in a terminal
    /// of `grid` cells set up from `settings`, each cell being `cell` pixels. Its output
    /// and its end are sent to the event loop with `id`.
    pub fn spawn(
        id: SessionId,
        settings: &Settings,
        cwd: Option<PathBuf>,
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
        options.cwd = cwd;
        inject(&mut options);
        let shell = shell_label(&options.program);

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
            title: shell.clone(),
            folder: String::new(),
            name: None,
            activity: false,
            left_at: None,
            shell,
            title_due: None,
            program_title: ProgramTitle::default(),
            entered: Cell::new(false),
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

    /// What its tab shows: the name given by hand, or the title.
    pub fn label(&self) -> &str {
        self.name.as_deref().unwrap_or(&self.title)
    }

    /// The title of its tab with `format`, at position `index` from 0, or `None` while
    /// the system does not tell what runs in it (the shell is starting).
    pub fn make_title(
        &mut self,
        format: &TitleFormat,
        index: usize,
        home: Option<&Path>,
    ) -> Option<String> {
        let foreground = self.pty.foreground()?;
        if let Some(cwd) = foreground.cwd.as_deref() {
            self.folder = bamboo_ui::folder_name(cwd, home);
        }
        let at_prompt = foreground.pid == self.pty.pid();
        let osc = self.terminal.lock().tab_title().map(str::to_owned);
        let program_title =
            self.program_title
                .observe(at_prompt, self.entered.get(), osc.as_deref());
        let vars = TitleVars {
            process: foreground.name.as_deref().filter(|_| !at_prompt),
            cwd: foreground.cwd.as_deref(),
            home,
            title: osc.as_deref(),
            program_title,
            index: index + 1,
            shell: &self.shell,
        };
        Some(format.tab_title(&vars))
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

/// Makes zsh load Bamboo's integration (`docs/integracion-zsh.md`). Any other shell, or a
/// zsh whose integration cannot be put on disk, starts as it is.
fn inject(options: &mut SpawnOptions) {
    if !bamboo_shell::is_zsh(&options.program) {
        return;
    }
    let Some(resources) = bamboo_shell::resources_dir() else {
        tracing::warn!("zsh starts without Bamboo's integration: no HOME");
        return;
    };
    let dir = match bamboo_shell::install(&resources) {
        Ok(dir) => dir,
        Err(error) => {
            tracing::warn!(%error, dir = ?resources, "zsh starts without Bamboo's integration");
            return;
        }
    };
    let zdotdir = std::env::var_os("ZDOTDIR");
    if let Some(injection) = bamboo_shell::zsh_env(&options.program, zdotdir, &dir) {
        options.env.extend(injection.set);
        options.env_remove.extend(injection.remove);
    }
}

/// The name of the shell: its file name. It is the title of a tab until there is
/// another.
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

pub fn color_bytes(color: bamboo_render::Rgb) -> [u8; 3] {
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
