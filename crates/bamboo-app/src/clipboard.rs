//! The system clipboard, behind a small interface so what is copied and pasted can be
//! tested without it.

use bamboo_term::Terminal;

/// Plain text in and out of a clipboard.
pub trait Clipboard {
    /// The text in the clipboard, `None` when it is empty, holds no text or cannot be read.
    fn get(&mut self) -> Option<String>;
    /// Replaces the contents with `text`.
    fn set(&mut self, text: &str);
}

/// The clipboard of the system. When it cannot be opened, the failure is logged once and
/// copying and pasting do nothing.
pub struct SystemClipboard(Option<arboard::Clipboard>);

impl SystemClipboard {
    pub fn new() -> Self {
        match arboard::Clipboard::new() {
            Ok(clipboard) => Self(Some(clipboard)),
            Err(error) => {
                tracing::warn!(%error, "the clipboard is not available");
                Self(None)
            }
        }
    }
}

impl Clipboard for SystemClipboard {
    fn get(&mut self) -> Option<String> {
        match self.0.as_mut()?.get_text() {
            Ok(text) => Some(text),
            Err(error) => {
                tracing::warn!(%error, "failed to read the clipboard");
                None
            }
        }
    }

    fn set(&mut self, text: &str) {
        if let Some(Err(error)) = self.0.as_mut().map(|clipboard| clipboard.set_text(text)) {
            tracing::warn!(%error, "failed to write the clipboard");
        }
    }
}

/// Copies the selection of `terminal` to `clipboard`. Says whether there was one: without
/// it the clipboard is left as it was.
pub fn copy_selection(terminal: &Terminal, clipboard: &mut dyn Clipboard) -> bool {
    match terminal.selection_text() {
        Some(text) if !text.is_empty() => {
            clipboard.set(&text);
            true
        }
        _ => false,
    }
}

#[cfg(test)]
pub mod tests {
    use bamboo_term::{Processor, SelectionKind};

    use super::*;

    /// A clipboard that is a string.
    #[derive(Default)]
    pub struct Fake {
        pub text: Option<String>,
        pub writes: usize,
    }

    impl Clipboard for Fake {
        fn get(&mut self) -> Option<String> {
            self.text.clone()
        }

        fn set(&mut self, text: &str) {
            self.text = Some(text.to_string());
            self.writes += 1;
        }
    }

    fn terminal(text: &str) -> Terminal {
        let mut terminal = Terminal::new(4, 20);
        Processor::new().advance(&mut terminal, text.as_bytes());
        terminal
    }

    #[test]
    fn copying_puts_the_selected_text_in_the_clipboard() {
        let mut terminal = terminal("hello world\r\nsecond");
        terminal.select_start(SelectionKind::Simple, 0, 6);
        terminal.select_update(1, 2);
        let mut clipboard = Fake::default();
        assert!(copy_selection(&terminal, &mut clipboard));
        assert_eq!(clipboard.text.as_deref(), Some("world\nsec"));
    }

    #[test]
    fn copying_without_a_selection_leaves_the_clipboard_alone() {
        let mut terminal = terminal("hello");
        let mut clipboard = Fake {
            text: Some("keep".into()),
            writes: 0,
        };
        assert!(!copy_selection(&terminal, &mut clipboard));
        // A click that did not drag selects nothing either.
        terminal.select_start(SelectionKind::Simple, 0, 1);
        assert!(!copy_selection(&terminal, &mut clipboard));
        assert_eq!(clipboard.text.as_deref(), Some("keep"));
        assert_eq!(clipboard.writes, 0);
    }

    #[test]
    fn an_empty_selection_is_not_copied() {
        let mut terminal = terminal("hi");
        terminal.select_start(SelectionKind::Word, 0, 10);
        let mut clipboard = Fake::default();
        assert!(!copy_selection(&terminal, &mut clipboard));
        assert_eq!(clipboard.writes, 0);
    }
}
