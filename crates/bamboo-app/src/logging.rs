//! The log of Bamboo (H12.4): what is logged comes from `BAMBOO_LOG` or, without it, from
//! `log-level` in the configuration, changed live; it goes to
//! `~/Library/Logs/Bamboo/bamboo.log`, and to stderr when that is a terminal.

use std::fs::File;
use std::io::{BufWriter, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};

use tracing_subscriber::filter::{LevelFilter, Targets};
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::prelude::*;
use tracing_subscriber::{Registry, reload};

/// The variable that says what is logged; it wins over `log-level`.
pub const VARIABLE: &str = "BAMBOO_LOG";
/// The most a log file grows in a run.
pub const CAP: u64 = 10 * 1024 * 1024;
const CAPPED: &[u8] = b"-- log capped at 10 MB, nothing more until Bamboo restarts --\n";
const FILE: &str = "bamboo.log";
const PREVIOUS: &str = "bamboo.previous.log";

/// What `text` logs, on top of `info`: a level, `target=level`, or both separated by
/// commas, as `BAMBOO_LOG` and `log-level` take it. An error says why not.
pub fn filter(text: &str) -> Result<Targets, String> {
    let base = Targets::new().with_default(LevelFilter::INFO);
    if text.trim().is_empty() {
        return Ok(base);
    }
    let extra: Targets = text
        .split(',')
        .map(str::trim)
        .collect::<Vec<_>>()
        .join(",")
        .parse()
        .map_err(|error| format!("{error}"))?;
    let base = match extra.default_level() {
        Some(level) => base.with_default(level),
        None => base,
    };
    Ok(base.with_targets(extra))
}

/// Where the log lives: `~/Library/Logs/Bamboo`, which Console.app lists.
pub fn log_dir() -> Option<PathBuf> {
    std::env::var_os("HOME")
        .filter(|home| !home.is_empty())
        .map(|home| Path::new(&home).join("Library/Logs/Bamboo"))
}

/// The log file of this run, which stops growing at [`CAP`].
pub struct LogFile {
    state: Mutex<FileState>,
}

struct FileState {
    writer: BufWriter<File>,
    written: u64,
    capped: bool,
}

impl LogFile {
    /// Starts a new log in `dir`: the one of the last run becomes the previous one.
    pub fn open(dir: &Path) -> std::io::Result<Self> {
        std::fs::create_dir_all(dir)?;
        let path = dir.join(FILE);
        if path.exists() {
            std::fs::rename(&path, dir.join(PREVIOUS))?;
        }
        Ok(Self {
            state: Mutex::new(FileState {
                writer: BufWriter::with_capacity(8 * 1024, File::create(path)?),
                written: 0,
                capped: false,
            }),
        })
    }

    fn write(&self, bytes: &[u8]) -> std::io::Result<()> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if state.capped {
            return Ok(());
        }
        if state.written + bytes.len() as u64 > CAP {
            state.capped = true;
            state.writer.write_all(CAPPED)?;
            return state.writer.flush();
        }
        state.written += bytes.len() as u64;
        state.writer.write_all(bytes)
    }

    fn flush(&self) -> std::io::Result<()> {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.writer.flush()
    }
}

/// One line of the log, written to the file and flushed when it is done, so a crash
/// loses nothing.
pub struct LogLine<'a> {
    file: &'a LogFile,
}

impl Write for LogLine<'_> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.file.write(bytes)?;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.file.flush()
    }
}

impl Drop for LogLine<'_> {
    fn drop(&mut self) {
        let _ = self.file.flush();
    }
}

impl<'a> MakeWriter<'a> for LogFile {
    type Writer = LogLine<'a>;

    fn make_writer(&'a self) -> Self::Writer {
        LogLine { file: self }
    }
}

/// The filter in use, to change it when `log-level` changes.
static FILTER: OnceLock<reload::Handle<Targets, Registry>> = OnceLock::new();
/// Whether `BAMBOO_LOG` chose the filter, so `log-level` is left alone.
static FROM_VARIABLE: OnceLock<bool> = OnceLock::new();
/// The `log-level` applied last, to say when it changes.
static APPLIED: Mutex<Option<String>> = Mutex::new(None);

/// Starts the log: the filter of `BAMBOO_LOG` (or `info` until the configuration is
/// read), the file, stderr if it is a terminal, and panics written to the log.
pub fn init() {
    let variable = std::env::var(VARIABLE)
        .ok()
        .filter(|text| !text.trim().is_empty());
    let (targets, invalid) = match variable.as_deref().map(filter) {
        Some(Ok(targets)) => (targets, None),
        Some(Err(error)) => (filter("").unwrap_or_default(), Some(error)),
        None => (filter("").unwrap_or_default(), None),
    };
    let _ = FROM_VARIABLE.set(variable.is_some() && invalid.is_none());
    let (targets, handle) = reload::Layer::new(targets);
    let _ = FILTER.set(handle);

    let file = log_dir().map(|dir| LogFile::open(&dir).map_err(|error| (dir, error)));
    let stderr = std::io::stderr().is_terminal().then(|| {
        tracing_subscriber::fmt::layer()
            .with_writer(std::io::stderr)
            .with_ansi(true)
    });
    let (file_layer, file_error) = match file {
        Some(Ok(file)) => (
            Some(
                tracing_subscriber::fmt::layer()
                    .with_writer(file)
                    .with_ansi(false),
            ),
            None,
        ),
        Some(Err((dir, error))) => (None, Some(format!("{}: {error}", dir.display()))),
        None => (None, Some("neither $HOME nor a folder for it".to_string())),
    };
    tracing_subscriber::registry()
        .with(targets)
        .with(stderr)
        .with(file_layer)
        .init();
    if let Some(error) = invalid {
        tracing::warn!("{VARIABLE}: ignored ({error})");
    } else if let Some(text) = &variable {
        tracing::info!("logging {text} ({VARIABLE}; log-level is not used)");
    }
    if let Some(error) = file_error {
        tracing::warn!("the log file cannot be written, only stderr: {error}");
    }
    log_panics();
}

/// Uses `log-level` from the configuration, unless `BAMBOO_LOG` chose. Called when the
/// configuration is read and each time it is reloaded.
pub fn set_level(text: &str) {
    if FROM_VARIABLE.get().copied().unwrap_or(false) {
        return;
    }
    let Some(handle) = FILTER.get() else {
        return;
    };
    let mut applied = APPLIED.lock().unwrap_or_else(PoisonError::into_inner);
    if applied.as_deref() == Some(text) {
        return;
    }
    // Said before the change, so a level that hides `info` still shows it.
    let verb = if applied.is_some() {
        "now logging"
    } else {
        "logging"
    };
    tracing::info!("{verb} {text} (log-level)");
    // The configuration already checked the text; a filter it would not take keeps `info`.
    let targets = filter(text).unwrap_or_default();
    if let Err(error) = handle.reload(targets) {
        tracing::warn!(%error, "log-level cannot be applied");
        return;
    }
    *applied = Some(text.to_owned());
}

/// What a panic says: its message and where in the code.
pub fn panic_message(message: &str, location: Option<(&str, u32)>) -> String {
    match location {
        Some((file, line)) => format!("panic: {message} at {file}:{line}"),
        None => format!("panic: {message}"),
    }
}

/// Writes panics to the log before what Rust does with them (print them to stderr).
fn log_panics() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let payload = info.payload();
        let message = payload
            .downcast_ref::<&str>()
            .copied()
            .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
            .unwrap_or("(no message)");
        let location = info.location().map(|at| (at.file(), at.line()));
        tracing::error!(target: "bamboo_app::panic", "{}", panic_message(message, location));
        previous(info);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;
    use tracing::Level;

    fn enables(targets: &Targets, target: &str, level: Level) -> bool {
        targets.would_enable(target, &level)
    }

    #[test]
    fn without_a_filter_info_is_logged() {
        for text in ["", "  "] {
            let targets = filter(text).unwrap();
            assert!(enables(&targets, "bamboo_app", Level::INFO));
            assert!(!enables(&targets, "bamboo_app", Level::DEBUG));
        }
    }

    #[test]
    fn a_level_and_targets_add_to_info() {
        let targets = filter("debug").unwrap();
        assert!(enables(&targets, "anything", Level::DEBUG));
        let targets = filter("bamboo_term::unsupported=debug").unwrap();
        assert!(enables(&targets, "bamboo_term::unsupported", Level::DEBUG));
        assert!(!enables(&targets, "bamboo_term", Level::DEBUG));
        assert!(enables(&targets, "bamboo_term", Level::INFO));
        let targets = filter("warn, bamboo_app::latency=debug").unwrap();
        assert!(!enables(&targets, "bamboo_app", Level::INFO));
        assert!(enables(&targets, "bamboo_app::latency", Level::DEBUG));
    }

    #[test]
    fn a_filter_that_does_not_parse_is_an_error() {
        assert!(filter("bamboo=loud").is_err());
    }

    fn temporary(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("bamboo-log-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn each_run_keeps_the_log_of_the_previous_one() {
        let dir = temporary("rotate");
        let first = LogFile::open(&dir).unwrap();
        first.make_writer().write_all(b"first run\n").unwrap();
        drop(first);
        let second = LogFile::open(&dir).unwrap();
        second.make_writer().write_all(b"second run\n").unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.join(PREVIOUS)).unwrap(),
            "first run\n"
        );
        assert_eq!(
            std::fs::read_to_string(dir.join(FILE)).unwrap(),
            "second run\n"
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_log_stops_at_its_cap_and_says_so() {
        let dir = temporary("cap");
        let file = LogFile::open(&dir).unwrap();
        let line = vec![b'x'; 1024 * 1024];
        for _ in 0..12 {
            file.make_writer().write_all(&line).unwrap();
        }
        let size = std::fs::metadata(dir.join(FILE)).unwrap().len();
        assert_eq!(size, CAP + CAPPED.len() as u64);
        let text = std::fs::read(dir.join(FILE)).unwrap();
        assert!(text.ends_with(CAPPED));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_folder_that_cannot_be_made_is_an_error() {
        let dir = temporary("blocked");
        std::fs::write(&dir, b"a file where the folder would go").unwrap();
        assert!(LogFile::open(&dir.join("Bamboo")).is_err());
        let _ = std::fs::remove_file(dir);
    }

    #[test]
    fn a_panic_says_what_and_where() {
        assert_eq!(
            panic_message("index out of bounds", Some(("src/grid.rs", 42))),
            "panic: index out of bounds at src/grid.rs:42"
        );
        assert_eq!(panic_message("boom", None), "panic: boom");
    }
}
