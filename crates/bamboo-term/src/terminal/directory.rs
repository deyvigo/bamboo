//! The directory a program says it is in, with `OSC 7 ; file://<host>/<path>`.

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;

/// The longest path kept, in bytes; a longer one is ignored.
pub const MAX_PATH_BYTES: usize = 4096;

/// The current directory of the program, as it told it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CurrentDirectory {
    /// The machine it is on, as written; empty when not given.
    pub host: String,
    /// An absolute path, decoded.
    pub path: PathBuf,
}

/// The directory in the parameters after `OSC 7`. They were split at each `;`, which may
/// be part of a path written without encoding. `None` if it is not a `file://` URL with
/// an absolute path of at most [`MAX_PATH_BYTES`] and well-formed `%XX`.
pub(super) fn parse(parts: &[&[u8]]) -> Option<CurrentDirectory> {
    let url = parts.join(&b';');
    let rest = url.strip_prefix(b"file://")?;
    let slash = rest.iter().position(|&byte| byte == b'/')?;
    let (host, path) = rest.split_at(slash);
    let host = std::str::from_utf8(host).ok()?;
    let path = decode(path)?;
    if path.len() > MAX_PATH_BYTES {
        return None;
    }
    Some(CurrentDirectory {
        host: host.to_owned(),
        path: PathBuf::from(OsStr::from_bytes(&path)),
    })
}

/// `bytes` with each `%XX` turned into its byte. `None` if a `%` is not followed by two
/// hexadecimal digits.
fn decode(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut rest = bytes;
    while let Some((&byte, tail)) = rest.split_first() {
        if byte == b'%' {
            let hex = tail.get(..2)?;
            let hex = std::str::from_utf8(hex).ok()?;
            if !hex.bytes().all(|digit| digit.is_ascii_hexdigit()) {
                return None;
            }
            decoded.push(u8::from_str_radix(hex, 16).ok()?);
            rest = &tail[2..];
        } else {
            decoded.push(byte);
            rest = tail;
        }
    }
    Some(decoded)
}
