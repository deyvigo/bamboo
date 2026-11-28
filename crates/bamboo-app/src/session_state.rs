//! The windows of the sidebar and their tabs, saved when Bamboo closes and opened again
//! when it opens, with `window-save-state = always` (H11.3). It lives in its own file
//! beside the state of the window (`state.rs`), which is saved either way.

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use bamboo_ui::EDIT_MAX_CHARS;

/// The most windows and tabs (in all) opened again; the rest is left out.
pub const MAX_WINDOWS: usize = 64;
pub const MAX_TABS: usize = 256;

/// A tab as it was: its folder and the name it was given.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SavedTab {
    pub dir: Option<PathBuf>,
    pub name: Option<String>,
}

/// A window of the sidebar as it was.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SavedWindow {
    pub name: Option<String>,
    /// The color of its icon, as an index of the sidebar's colors.
    pub icon: usize,
    pub active_tab: usize,
    pub tabs: Vec<SavedTab>,
}

/// The windows and tabs when Bamboo closed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SavedSession {
    pub windows: Vec<SavedWindow>,
    pub active_window: usize,
}

/// Where it is: `session.conf` beside the state of the window.
pub fn session_path() -> Option<PathBuf> {
    crate::state::state_path().map(|path| path.with_file_name("session.conf"))
}

/// `bytes` with `%`, `=`, the blanks and the control characters as `%XX`, so a value is
/// one word of its line.
fn encode(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len());
    let mut rest = bytes;
    while !rest.is_empty() {
        // Whole characters go as they are; the bytes that are not text, encoded.
        let valid = match std::str::from_utf8(rest) {
            Ok(all) => all,
            Err(error) => std::str::from_utf8(&rest[..error.valid_up_to()]).unwrap_or_default(),
        };
        for ch in valid.chars() {
            if ch == '%' || ch == '=' || ch.is_whitespace() || ch.is_control() {
                let mut buffer = [0; 4];
                for byte in ch.encode_utf8(&mut buffer).bytes() {
                    text.push_str(&format!("%{byte:02X}"));
                }
            } else {
                text.push(ch);
            }
        }
        rest = &rest[valid.len()..];
        if let Some((&byte, tail)) = rest.split_first() {
            text.push_str(&format!("%{byte:02X}"));
            rest = tail;
        }
    }
    text
}

/// The bytes of a value written by [`encode`]; `None` if a `%` is not followed by two
/// hexadecimal digits.
fn decode(text: &str) -> Option<Vec<u8>> {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == b'%' {
            let hex = std::str::from_utf8(bytes.get(at + 1..at + 3)?).ok()?;
            decoded.push(u8::from_str_radix(hex, 16).ok()?);
            at += 3;
        } else {
            decoded.push(bytes[at]);
            at += 1;
        }
    }
    Some(decoded)
}

/// A name read back: text, cut as a name being edited is, and not empty.
fn name(value: &str) -> Option<String> {
    let bytes = decode(value)?;
    let text = String::from_utf8_lossy(&bytes);
    let cut: String = text.chars().take(EDIT_MAX_CHARS).collect();
    (!cut.trim().is_empty()).then_some(cut)
}

/// The fields `key=value` of a line, separated by blanks.
fn fields(text: &str) -> impl Iterator<Item = (&str, &str)> {
    text.split_whitespace()
        .filter_map(|field| field.split_once('='))
}

/// Reads the session back; what it does not understand is left out. Windows without
/// tabs are dropped, and the active window and tabs are kept in range.
pub fn parse(text: &str) -> SavedSession {
    let mut session = SavedSession::default();
    let mut tabs = 0;
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match key.trim() {
            "active-window" => {
                if let Ok(index) = value.trim().parse() {
                    session.active_window = index;
                }
            }
            "window" if session.windows.len() < MAX_WINDOWS => {
                let mut window = SavedWindow::default();
                for (field, value) in fields(value) {
                    match field {
                        "name" => window.name = name(value),
                        "icon" => window.icon = value.parse().unwrap_or(0),
                        "active-tab" => window.active_tab = value.parse().unwrap_or(0),
                        _ => {}
                    }
                }
                session.windows.push(window);
            }
            "tab" if tabs < MAX_TABS => {
                let Some(window) = session.windows.last_mut() else {
                    continue;
                };
                let mut tab = SavedTab::default();
                for (field, value) in fields(value) {
                    match field {
                        "dir" => {
                            tab.dir = decode(value)
                                .map(|bytes| PathBuf::from(OsStr::from_bytes(&bytes)))
                                .filter(|dir| dir.is_absolute());
                        }
                        "name" => tab.name = name(value),
                        _ => {}
                    }
                }
                window.tabs.push(tab);
                tabs += 1;
            }
            _ => {}
        }
    }
    // A window without tabs is not opened; the active one counts the ones before it
    // that are kept.
    let active = session.active_window;
    let mut kept = 0;
    let mut new_active = 0;
    for (index, window) in session.windows.iter().enumerate() {
        if window.tabs.is_empty() {
            continue;
        }
        if index == active {
            new_active = kept;
        }
        kept += 1;
    }
    session.windows.retain(|window| !window.tabs.is_empty());
    session.active_window = new_active;
    for window in &mut session.windows {
        if window.active_tab >= window.tabs.len() {
            window.active_tab = 0;
        }
    }
    session
}

/// The text of the session.
pub fn format(session: &SavedSession) -> String {
    let mut text = String::from("# Written by Bamboo when it closes. Not meant to be edited.\n");
    text.push_str(&format!("active-window = {}\n", session.active_window));
    for window in &session.windows {
        text.push_str(&format!(
            "window = icon={} active-tab={}",
            window.icon, window.active_tab
        ));
        if let Some(name) = &window.name {
            text.push_str(&format!(" name={}", encode(name.as_bytes())));
        }
        text.push('\n');
        for tab in &window.tabs {
            text.push_str("tab =");
            if let Some(dir) = &tab.dir {
                text.push_str(&format!(" dir={}", encode(dir.as_os_str().as_bytes())));
            }
            if let Some(name) = &tab.name {
                text.push_str(&format!(" name={}", encode(name.as_bytes())));
            }
            text.push('\n');
        }
    }
    text
}

/// The session at `path`; `None` if it is not there, cannot be read or has no tab.
pub fn load_from(path: &Path) -> Option<SavedSession> {
    match std::fs::read_to_string(path) {
        Ok(text) => Some(parse(&text)).filter(|session| !session.windows.is_empty()),
        Err(error) => {
            if error.kind() != std::io::ErrorKind::NotFound {
                tracing::warn!(%error, "the saved windows cannot be read");
            }
            None
        }
    }
}

/// The session saved last time, if any.
pub fn load() -> Option<SavedSession> {
    session_path().and_then(|path| load_from(&path))
}

/// Writes the session to `path` at once: a file beside it, then renamed over it.
pub fn save_to(path: &Path, session: &SavedSession) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let temporary = path.with_extension("conf.tmp");
    std::fs::write(&temporary, format(session))?;
    std::fs::rename(&temporary, path)
}

/// Saves the session where it lives; a failure only goes to the log.
pub fn save(session: &SavedSession) {
    let Some(path) = session_path() else {
        return;
    };
    match save_to(&path, session) {
        Ok(()) => tracing::debug!("windows saved"),
        Err(error) => tracing::warn!(%error, "the windows cannot be saved"),
    }
}

/// Removes the session at `path`, if there is one.
pub fn remove_at(path: &Path) {
    match std::fs::remove_file(path) {
        Ok(()) => tracing::debug!("saved windows removed"),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => tracing::warn!(%error, "the saved windows cannot be removed"),
    }
}

/// Removes the saved session: nothing is to be opened again.
pub fn remove() {
    if let Some(path) = session_path() {
        remove_at(&path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tab(dir: &str, name: Option<&str>) -> SavedTab {
        SavedTab {
            dir: Some(PathBuf::from(dir)),
            name: name.map(str::to_owned),
        }
    }

    fn session() -> SavedSession {
        SavedSession {
            windows: vec![
                SavedWindow {
                    name: Some("dev = work 100%".to_owned()),
                    icon: 3,
                    active_tab: 1,
                    tabs: vec![
                        tab("/Users/me/dev", Some("server\nlogs")),
                        tab("/Users/me/my notes", None),
                    ],
                },
                SavedWindow {
                    name: None,
                    icon: 5,
                    active_tab: 0,
                    tabs: vec![SavedTab::default()],
                },
            ],
            active_window: 1,
        }
    }

    #[test]
    fn a_session_reads_back_as_it_was_written() {
        let text = format(&session());
        assert_eq!(parse(&text), session());
        assert!(text.contains("dir=/Users/me/my%20notes"), "{text}");
        assert!(text.contains("name=dev%20%3D%20work%20100%25"), "{text}");
        // Every value is one word of its line.
        assert_eq!(text.lines().count(), 7, "{text}");
    }

    #[test]
    fn a_path_that_is_not_text_reads_back_too() {
        let dir = PathBuf::from(OsStr::from_bytes(b"/tmp/a\xffb"));
        let saved = SavedSession {
            windows: vec![SavedWindow {
                tabs: vec![SavedTab {
                    dir: Some(dir.clone()),
                    name: None,
                }],
                ..SavedWindow::default()
            }],
            active_window: 0,
        };
        assert_eq!(parse(&format(&saved)).windows[0].tabs[0].dir, Some(dir));
    }

    #[test]
    fn what_is_not_understood_is_left_out_and_the_active_ones_stay_in_range() {
        let text = "\
tab = dir=/orphan
active-window = 7
window = icon=1 active-tab=9 bad
tab = dir=relative name=%zz other=1
garbage
window = icon=2
window = icon=4
tab = dir=/a
";
        let session = parse(text);
        assert_eq!(session.windows.len(), 2, "the empty window is dropped");
        assert_eq!(session.windows[0].active_tab, 0);
        assert_eq!(session.windows[0].tabs, [SavedTab::default()]);
        assert_eq!(session.windows[1].icon, 4);
        assert_eq!(session.active_window, 0);
        assert!(parse("").windows.is_empty());
    }

    #[test]
    fn names_are_cut_and_the_windows_and_tabs_are_limited() {
        let long = "x".repeat(EDIT_MAX_CHARS + 10);
        let session = parse(&format!("window = name={long}\ntab = name={long}\n"));
        assert_eq!(
            session.windows[0]
                .name
                .as_ref()
                .map(|name| name.chars().count()),
            Some(EDIT_MAX_CHARS)
        );
        let many: String = (0..MAX_WINDOWS + 5)
            .map(|_| "window =\ntab =\ntab =\ntab =\ntab =\n")
            .collect();
        let session = parse(&many);
        let tabs: usize = session.windows.iter().map(|window| window.tabs.len()).sum();
        assert_eq!(tabs, MAX_TABS);
        assert!(session.windows.len() <= MAX_WINDOWS);
    }

    #[test]
    fn saving_writes_the_file_at_once_and_removing_it_leaves_nothing() {
        let dir = std::env::temp_dir().join(format!("bamboo-session-{}", std::process::id()));
        let path = dir.join("bamboo/session.conf");
        save_to(&path, &session()).unwrap();
        assert_eq!(load_from(&path), Some(session()));
        assert!(!path.with_extension("conf.tmp").exists());
        remove_at(&path);
        assert!(!path.exists());
        assert_eq!(load_from(&path), None);
        remove_at(&path);
        let _ = std::fs::remove_dir_all(dir);
    }
}
