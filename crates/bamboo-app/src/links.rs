//! What `cmd+click` on a link does (H11.2): which links open, and how.

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;
use std::process::Command;

use crate::directory;

/// The schemes that open with the application of the system, in lowercase.
const OPENED: [&str; 4] = ["http:", "https:", "ftp:", "mailto:"];

/// What clicking a link does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// Opens the URL with the application of the system for its scheme.
    Open(String),
    /// Shows the file in Finder, selected: a file is never opened, as it could be a
    /// program (`.command`, `.app`).
    Reveal(PathBuf),
}

/// What clicking `uri` does on this machine, called `hostname`. `None` for the schemes
/// that are not opened, and for a `file://` of another machine or badly encoded.
pub fn target(uri: &str, hostname: &str) -> Option<Target> {
    let lower = uri.get(..8).unwrap_or(uri).to_ascii_lowercase();
    if OPENED.iter().any(|scheme| lower.starts_with(scheme)) {
        return Some(Target::Open(uri.to_owned()));
    }
    if !lower.starts_with("file://") {
        return None;
    }
    let rest = &uri["file://".len()..];
    let slash = rest.find('/')?;
    let (host, path) = rest.split_at(slash);
    if !directory::is_local(host, hostname) {
        return None;
    }
    let path = decode(path.as_bytes())?;
    Some(Target::Reveal(PathBuf::from(OsStr::from_bytes(&path))))
}

/// `bytes` with each `%XX` turned into its byte; `None` if a `%` is not followed by two
/// hexadecimal digits.
fn decode(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut rest = bytes;
    while let Some((&byte, tail)) = rest.split_first() {
        if byte == b'%' {
            let hex = std::str::from_utf8(tail.get(..2)?).ok()?;
            decoded.push(u8::from_str_radix(hex, 16).ok()?);
            rest = &tail[2..];
        } else {
            decoded.push(byte);
            rest = tail;
        }
    }
    Some(decoded)
}

/// The command that does `target`: `open` with the URL, or `open -R` with the path, each
/// one argument and no shell, so the text of a link cannot run anything.
pub fn command(target: &Target) -> Command {
    let mut command = Command::new("open");
    match target {
        Target::Open(url) => command.arg(url),
        Target::Reveal(path) => command.arg("-R").arg(path),
    };
    command
}

/// Does `target` without waiting for it. A failure is logged with the kind of target,
/// not its text.
pub fn open(target: &Target) {
    match command(target).spawn() {
        // `open` ends at once; a thread reaps it.
        Ok(mut child) => {
            std::thread::spawn(move || child.wait());
        }
        Err(error) => tracing::warn!(%error, "could not open a link"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn web_and_mail_links_open_and_other_schemes_do_not() {
        for uri in [
            "https://a.io",
            "HTTP://a.io",
            "ftp://f.net/x",
            "mailto:me@x.org",
        ] {
            assert_eq!(
                target(uri, "mac"),
                Some(Target::Open(uri.to_owned())),
                "{uri}"
            );
        }
        for uri in ["ssh://host", "javascript:alert(1)", "x-man-page://ls", ""] {
            assert_eq!(target(uri, "mac"), None, "{uri}");
        }
    }

    #[test]
    fn a_local_file_is_shown_in_finder_and_never_opened() {
        let reveal = |path: &str| Some(Target::Reveal(PathBuf::from(path)));
        assert_eq!(
            target("file:///tmp/a%20b.command", "mac"),
            reveal("/tmp/a b.command")
        );
        assert_eq!(target("file://localhost/tmp/x", "mac"), reveal("/tmp/x"));
        assert_eq!(target("file://MAC/tmp/x", "mac"), reveal("/tmp/x"));
        assert_eq!(target("file://other/tmp/x", "mac"), None);
        assert_eq!(target("file:///tmp/%zz", "mac"), None);
    }

    #[test]
    fn the_link_is_one_argument_of_open_without_a_shell() {
        let url = "https://a.io/$(rm -rf ~);ls";
        let command = command(&Target::Open(url.to_owned()));
        assert_eq!(command.get_program(), "open");
        assert_eq!(command.get_args().collect::<Vec<_>>(), [url]);
        let command = command_of_reveal();
        assert_eq!(command.get_args().collect::<Vec<_>>(), ["-R", "/tmp/x y"]);
    }

    fn command_of_reveal() -> Command {
        command(&Target::Reveal(PathBuf::from("/tmp/x y")))
    }
}
