//! What pasting does: how many lines the text has, whether to ask first, and the bytes
//! that reach the shell.

use bamboo_input::paste_bytes;

use crate::clipboard::Clipboard;

/// How many lines `text` has: its line breaks plus one, not counting one at the end.
/// `\n`, `\r` and `\r\n` are one break each.
pub fn line_count(text: &str) -> usize {
    let text = text
        .strip_suffix("\r\n")
        .or_else(|| text.strip_suffix(['\n', '\r']))
        .unwrap_or(text);
    let mut breaks = 0;
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\r' => {
                breaks += 1;
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
            }
            '\n' => breaks += 1,
            _ => {}
        }
    }
    breaks + 1
}

/// Whether a paste of `text` asks first: it has `threshold` lines or more (`0` never
/// asks) and the program did not ask for bracketed paste, which lets it tell a paste
/// from what is typed.
pub fn needs_confirmation(text: &str, threshold: usize, bracketed: bool) -> bool {
    threshold > 0 && !bracketed && line_count(text) >= threshold
}

/// The bytes to write to the shell to paste the clipboard, or `None` when there is
/// nothing to paste or the user, asked through `confirm` with the number of lines,
/// cancels.
pub fn paste(
    clipboard: &mut dyn Clipboard,
    bracketed: bool,
    threshold: usize,
    confirm: &mut dyn FnMut(usize) -> bool,
) -> Option<Vec<u8>> {
    let text = clipboard.get().filter(|text| !text.is_empty())?;
    if needs_confirmation(&text, threshold, bracketed) && !confirm(line_count(&text)) {
        return None;
    }
    Some(paste_bytes(&text, bracketed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clipboard::tests::Fake;

    fn clipboard(text: &str) -> Fake {
        Fake {
            text: Some(text.to_string()),
            writes: 0,
        }
    }

    #[test]
    fn lines_are_breaks_plus_one_without_the_one_at_the_end() {
        for (text, lines) in [
            ("", 1),
            ("one", 1),
            ("one\n", 1),
            ("one\r\n", 1),
            ("one\r", 1),
            ("one\ntwo", 2),
            ("one\r\ntwo\r\n", 2),
            ("one\rtwo\rthree", 3),
            ("one\n\n", 2),
            ("\n", 1),
            ("a\nb\nc\n", 3),
        ] {
            assert_eq!(line_count(text), lines, "{text:?}");
        }
    }

    #[test]
    fn it_asks_from_the_threshold_only_without_bracketed_paste() {
        assert!(!needs_confirmation("one line\n", 2, false));
        assert!(needs_confirmation("a\nb", 2, false));
        assert!(needs_confirmation("a\nb\nc", 2, false));
        assert!(!needs_confirmation("a\nb", 3, false));
        assert!(needs_confirmation("a\nb\nc", 3, false));
        assert!(!needs_confirmation("a\nb\nc", 2, true), "the program knows");
        assert!(!needs_confirmation("a\nb\nc", 0, false), "0 never asks");
    }

    #[test]
    fn a_single_line_pastes_without_asking() {
        let mut asked = Vec::new();
        let bytes = paste(&mut clipboard("ls -l"), false, 2, &mut |n| {
            asked.push(n);
            true
        });
        assert_eq!(bytes.as_deref(), Some(&b"ls -l"[..]));
        assert!(asked.is_empty());
    }

    #[test]
    fn several_lines_ask_with_their_count_and_cancelling_sends_nothing() {
        let mut asked = Vec::new();
        let cancelled = paste(&mut clipboard("a\nb\nc\n"), false, 2, &mut |n| {
            asked.push(n);
            false
        });
        assert_eq!(cancelled, None);
        let accepted = paste(&mut clipboard("a\nb\nc\n"), false, 2, &mut |n| {
            asked.push(n);
            true
        });
        assert_eq!(accepted.as_deref(), Some(&b"a\rb\rc\r"[..]));
        assert_eq!(asked, [3, 3]);
    }

    #[test]
    fn bracketed_paste_wraps_the_text_and_never_asks() {
        let bytes = paste(&mut clipboard("a\nb"), true, 2, &mut |_| panic!("asked"));
        assert_eq!(bytes.as_deref(), Some(&b"\x1b[200~a\nb\x1b[201~"[..]));
    }

    #[test]
    fn nothing_to_paste_sends_nothing() {
        let mut never = |_: usize| -> bool { panic!("asked") };
        assert_eq!(paste(&mut Fake::default(), false, 2, &mut never), None);
        assert_eq!(paste(&mut clipboard(""), true, 2, &mut never), None);
    }
}
