//! What Bamboo remembers between sessions on its own: the size and the place of the
//! window and the width of the sidebar. It lives apart from the configuration, which the user writes.

use std::path::{Path, PathBuf};

/// The largest size, in points, that a saved value may have.
const MAX_POINTS: f32 = 100_000.0;

/// What was saved when Bamboo last closed. Every field may be missing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SavedState {
    /// The inner size of the window, in points.
    pub window: Option<(f32, f32)>,
    /// The top left corner of the frame of the window, in points, in the coordinates of
    /// the desktop; negative on a screen left of or above the main one.
    pub position: Option<(f32, f32)>,
    /// The width unfolding goes back to, in points.
    pub sidebar_width: Option<f32>,
    pub sidebar_folded: Option<bool>,
}

/// Where the state is: `$XDG_STATE_HOME/bamboo/state.conf`, or
/// `~/.local/state/bamboo/state.conf`.
pub fn state_path_with(env: &dyn Fn(&str) -> Option<String>) -> Option<PathBuf> {
    let set = |name: &str| env(name).filter(|value| !value.is_empty());
    if let Some(dir) = set("XDG_STATE_HOME") {
        return Some(Path::new(&dir).join("bamboo/state.conf"));
    }
    set("HOME").map(|home| Path::new(&home).join(".local/state/bamboo/state.conf"))
}

/// [`state_path_with`] on the real environment.
pub fn state_path() -> Option<PathBuf> {
    state_path_with(&|name| std::env::var(name).ok())
}

/// A size in points that makes sense.
fn points(value: &str) -> Option<f32> {
    value
        .parse::<f32>()
        .ok()
        .filter(|value| value.is_finite() && *value > 0.0 && *value <= MAX_POINTS)
}

/// A coordinate in points that makes sense: it may be negative.
fn coordinate(value: &str) -> Option<f32> {
    value
        .parse::<f32>()
        .ok()
        .filter(|value| value.is_finite() && value.abs() <= MAX_POINTS)
}

/// Reads the lines `key = value` of the state; what it does not understand is left out.
pub fn parse(text: &str) -> SavedState {
    let mut state = SavedState::default();
    let (mut width, mut height) = (None, None);
    let (mut x, mut y) = (None, None);
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            tracing::debug!(line, "state: a line without `=`");
            continue;
        };
        let (key, value) = (key.trim(), value.trim());
        let known = match key {
            "window-width" => points(value).map(|value| width = Some(value)),
            "window-height" => points(value).map(|value| height = Some(value)),
            "window-x" => coordinate(value).map(|value| x = Some(value)),
            "window-y" => coordinate(value).map(|value| y = Some(value)),
            "sidebar-width" => points(value).map(|value| state.sidebar_width = Some(value)),
            "sidebar-folded" => value
                .parse::<bool>()
                .ok()
                .map(|value| state.sidebar_folded = Some(value)),
            _ => None,
        };
        if known.is_none() {
            tracing::debug!(key, value, "state: a line left out");
        }
    }
    state.window = width.zip(height);
    state.position = x.zip(y);
    state
}

/// The text of the state, with only the keys that have a value.
pub fn format(state: &SavedState) -> String {
    let mut text = String::from("# Written by Bamboo when it closes. Not meant to be edited.\n");
    if let Some((width, height)) = state.window {
        text.push_str(&format!(
            "window-width = {width}\nwindow-height = {height}\n"
        ));
    }
    if let Some((x, y)) = state.position {
        text.push_str(&format!("window-x = {x}\nwindow-y = {y}\n"));
    }
    if let Some(width) = state.sidebar_width {
        text.push_str(&format!("sidebar-width = {width}\n"));
    }
    if let Some(folded) = state.sidebar_folded {
        text.push_str(&format!("sidebar-folded = {folded}\n"));
    }
    text
}

/// The state at `path`; nothing if it is not there or cannot be read.
pub fn load_from(path: &Path) -> SavedState {
    match std::fs::read_to_string(path) {
        Ok(text) => parse(&text),
        Err(error) => {
            if error.kind() != std::io::ErrorKind::NotFound {
                tracing::warn!(%error, path = %path.display(), "the saved state cannot be read");
            }
            SavedState::default()
        }
    }
}

/// The state saved last time, or nothing.
pub fn load() -> SavedState {
    state_path().map_or_else(SavedState::default, |path| load_from(&path))
}

/// Writes the state to `path` at once: a file beside it, then renamed over it.
pub fn save_to(path: &Path, state: &SavedState) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let temporary = path.with_extension("conf.tmp");
    std::fs::write(&temporary, format(state))?;
    std::fs::rename(&temporary, path)
}

/// Saves the state where it lives; a failure only goes to the log.
pub fn save(state: &SavedState) {
    let Some(path) = state_path() else {
        tracing::warn!("no place to save the state: neither $XDG_STATE_HOME nor $HOME");
        return;
    };
    match save_to(&path, state) {
        Ok(()) => tracing::debug!(path = %path.display(), "state saved"),
        Err(error) => tracing::warn!(%error, path = %path.display(), "the state cannot be saved"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn env<'a>(vars: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |name| {
            vars.iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| value.to_string())
        }
    }

    #[test]
    fn the_state_lives_in_the_xdg_folder_of_state_or_under_home() {
        let both = [("XDG_STATE_HOME", "/xdg"), ("HOME", "/home/u")];
        assert_eq!(
            state_path_with(&env(&both)),
            Some(PathBuf::from("/xdg/bamboo/state.conf"))
        );
        let empty = [("XDG_STATE_HOME", ""), ("HOME", "/home/u")];
        assert_eq!(
            state_path_with(&env(&empty)),
            Some(PathBuf::from("/home/u/.local/state/bamboo/state.conf"))
        );
        assert_eq!(state_path_with(&env(&[])), None);
    }

    #[test]
    fn what_is_written_reads_back_the_same() {
        let state = SavedState {
            window: Some((1032.5, 640.0)),
            position: Some((-1440.0, 25.5)),
            sidebar_width: Some(120.0),
            sidebar_folded: Some(false),
        };
        assert_eq!(parse(&format(&state)), state);
        assert_eq!(
            parse(&format(&SavedState::default())),
            SavedState::default()
        );
    }

    #[test]
    fn bad_lines_and_values_out_of_range_are_left_out() {
        let state = parse(
            "garbage\n\
             window-width = 800\n\
             window-height = -3\n\
             sidebar-width = NaN\n\
             sidebar-folded = yes\n\
             unknown = 1\n",
        );
        // The width alone is no size.
        assert_eq!(state, SavedState::default());
        let state = parse("sidebar-width = 1e9\nsidebar-folded = true\nwindow-width=0\n");
        assert_eq!(state.sidebar_width, None);
        assert_eq!(state.sidebar_folded, Some(true));
        assert_eq!(state.window, None);
    }

    #[test]
    fn saving_creates_the_folder_and_replaces_the_file() {
        let dir = std::env::temp_dir().join(format!("bamboo-state-{}", std::process::id()));
        let path = dir.join("nested/state.conf");
        let first = SavedState {
            window: Some((900.0, 600.0)),
            ..SavedState::default()
        };
        save_to(&path, &first).unwrap();
        assert_eq!(load_from(&path), first);
        let second = SavedState {
            sidebar_folded: Some(true),
            ..first
        };
        save_to(&path, &second).unwrap();
        assert_eq!(load_from(&path), second);
        assert!(!path.with_extension("conf.tmp").exists());
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(load_from(&path), SavedState::default());
    }

    #[test]
    fn the_position_takes_both_coordinates_and_may_be_negative() {
        let state = parse("window-x = -1920\nwindow-y = 0\n");
        assert_eq!(state.position, Some((-1920.0, 0.0)));
        // One alone is no position; out of range or not a number is left out.
        assert_eq!(parse("window-x = 100\n").position, None);
        for bad in ["inf", "NaN", "200000", "-100001", "left"] {
            let state = parse(&format!("window-x = {bad}\nwindow-y = 10\n"));
            assert_eq!(state.position, None, "{bad}");
        }
        assert!(
            format(&SavedState::default())
                .lines()
                .all(|line| !line.starts_with("window-x"))
        );
    }
}
