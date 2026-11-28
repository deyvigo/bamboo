//! The `.conf` file: its keys, defaults, parser and location, and the text `bamboo
//! +show-config` prints.
//!
//! This crate knows nothing about the window or the renderer: it returns a [`Config`] and
//! the [`Warning`]s found while reading it, and the application decides what to do with
//! both.

mod color;
mod config;
mod keys;
mod load;
mod loader;
mod themes;

pub use bamboo_input::KeybindEntry;
pub use color::Color;
pub use config::{
    BlinkStyle, Config, CursorShape, Feature, LigaturesCursor, SaveState, ShellIntegration,
    WorkingDirectory,
};
pub use keys::{default_template, effective};
pub use load::{
    Loaded, candidate_paths, candidate_paths_with, load, load_path_with, load_with, parse,
    read_config, read_config_with,
};

/// Something wrong in the configuration that did not stop it from being used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Warning {
    /// The file it is about, when the text came from one.
    pub file: Option<std::path::PathBuf>,
    /// The line of the file, from 1, or `None` when it is about the file as a whole.
    pub line: Option<usize>,
    pub message: String,
}

impl std::fmt::Display for Warning {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match (&self.file, self.line) {
            (Some(file), Some(line)) => write!(f, "{}:{line}: {}", file.display(), self.message),
            (Some(file), None) => write!(f, "{}: {}", file.display(), self.message),
            (None, Some(line)) => write!(f, "line {line}: {}", self.message),
            (None, None) => f.write_str(&self.message),
        }
    }
}
