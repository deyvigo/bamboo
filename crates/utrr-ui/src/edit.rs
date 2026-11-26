//! A field of one line of text, edited in place: the name of a tab. It knows nothing of
//! the keyboard of the window system; the application translates its keys to
//! [`EditKey`].

/// The most characters the text keeps, like a title set by a program.
pub const EDIT_MAX_CHARS: usize = 256;

/// What a key does to the field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditKey<'a> {
    /// Text typed or pasted. Only its first line counts, without control characters.
    Text(&'a str),
    Backspace(EditMods),
    Delete,
    Left(EditMods),
    Right(EditMods),
    Home,
    End,
    SelectAll,
    Enter,
    Escape,
}

/// How far an arrow or `backspace` reaches.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EditMods {
    /// A word (`alt`).
    pub word: bool,
    /// To the start or the end of the line (`cmd`).
    pub line: bool,
}

impl EditMods {
    pub const NONE: Self = Self {
        word: false,
        line: false,
    };
    pub const WORD: Self = Self {
        word: true,
        line: false,
    };
    pub const LINE: Self = Self {
        word: false,
        line: true,
    };
}

/// What happened after a key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditOutcome {
    /// The field goes on.
    Editing,
    /// `enter`: the text is kept.
    Commit(String),
    /// `escape`: nothing changes.
    Cancel,
}

/// A line of text with a cursor, all of it selected when it opens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineEdit {
    text: String,
    /// A byte index on a character boundary.
    cursor: usize,
    all_selected: bool,
}

impl LineEdit {
    /// A field with `text`, all of it selected and the cursor at its end.
    pub fn new(text: &str) -> Self {
        let mut edit = Self {
            text: String::new(),
            cursor: 0,
            all_selected: false,
        };
        edit.insert(text);
        edit.all_selected = !edit.text.is_empty();
        edit
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// The cursor, counted in characters.
    pub fn cursor_chars(&self) -> usize {
        self.text[..self.cursor].chars().count()
    }

    /// Whether all the text is selected: typing replaces it.
    pub fn all_selected(&self) -> bool {
        self.all_selected
    }

    pub fn key(&mut self, key: EditKey<'_>) -> EditOutcome {
        match key {
            EditKey::Enter => return EditOutcome::Commit(self.text.clone()),
            EditKey::Escape => return EditOutcome::Cancel,
            EditKey::SelectAll => {
                self.all_selected = !self.text.is_empty();
                self.cursor = self.text.len();
            }
            EditKey::Text(text) => {
                self.take_selection();
                self.insert(text);
            }
            EditKey::Backspace(mods) => {
                if !self.take_selection() {
                    let start = if mods.line {
                        0
                    } else if mods.word {
                        self.word_start()
                    } else {
                        self.previous_char()
                    };
                    self.text.replace_range(start..self.cursor, "");
                    self.cursor = start;
                }
            }
            EditKey::Delete => {
                if !self.take_selection() {
                    let end = self.next_char();
                    self.text.replace_range(self.cursor..end, "");
                }
            }
            EditKey::Left(mods) => {
                let was_selected = std::mem::take(&mut self.all_selected);
                self.cursor = if mods.line || (was_selected && !mods.word) {
                    0
                } else if mods.word {
                    self.word_start()
                } else {
                    self.previous_char()
                };
            }
            EditKey::Right(mods) => {
                self.all_selected = false;
                self.cursor = if mods.line {
                    self.text.len()
                } else if mods.word {
                    self.word_end()
                } else {
                    self.next_char()
                };
            }
            EditKey::Home => {
                self.all_selected = false;
                self.cursor = 0;
            }
            EditKey::End => {
                self.all_selected = false;
                self.cursor = self.text.len();
            }
        }
        EditOutcome::Editing
    }

    /// Removes the selected text, if all of it is. Returns whether it was.
    fn take_selection(&mut self) -> bool {
        if !std::mem::take(&mut self.all_selected) {
            return false;
        }
        self.text.clear();
        self.cursor = 0;
        true
    }

    /// Inserts the first line of `text` at the cursor, without control characters and
    /// up to [`EDIT_MAX_CHARS`].
    fn insert(&mut self, text: &str) {
        let line = text.split(['\r', '\n']).next().unwrap_or_default();
        let room = EDIT_MAX_CHARS.saturating_sub(self.text.chars().count());
        let clean: String = line
            .chars()
            .filter(|ch| !ch.is_control())
            .take(room)
            .collect();
        self.text.insert_str(self.cursor, &clean);
        self.cursor += clean.len();
    }

    fn previous_char(&self) -> usize {
        self.text[..self.cursor]
            .char_indices()
            .next_back()
            .map_or(0, |(index, _)| index)
    }

    fn next_char(&self) -> usize {
        self.text[self.cursor..]
            .chars()
            .next()
            .map_or(self.cursor, |ch| self.cursor + ch.len_utf8())
    }

    /// The start of the word before the cursor: past the separators, then past the word.
    fn word_start(&self) -> usize {
        let before: Vec<(usize, char)> = self.text[..self.cursor].char_indices().collect();
        let mut index = before.len();
        while index > 0 && !is_word_char(before[index - 1].1) {
            index -= 1;
        }
        while index > 0 && is_word_char(before[index - 1].1) {
            index -= 1;
        }
        before.get(index).map_or(self.cursor, |(byte, _)| *byte)
    }

    /// The end of the word after the cursor: past the separators, then past the word.
    fn word_end(&self) -> usize {
        let mut chars = self.text[self.cursor..].char_indices().peekable();
        while chars.next_if(|(_, ch)| !is_word_char(*ch)).is_some() {}
        while chars.next_if(|(_, ch)| is_word_char(*ch)).is_some() {}
        chars
            .peek()
            .map_or(self.text.len(), |(offset, _)| self.cursor + offset)
    }
}

/// What a word is made of: letters, digits and `_`.
fn is_word_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The text with `|` at the cursor, and `[…]` around it when all is selected.
    fn shown(edit: &LineEdit) -> String {
        if edit.all_selected() {
            return format!("[{}]", edit.text());
        }
        let (before, after) = edit.text().split_at(edit.cursor);
        format!("{before}|{after}")
    }

    fn keys(text: &str, keys: &[EditKey<'_>]) -> LineEdit {
        let mut edit = LineEdit::new(text);
        for key in keys {
            edit.key(*key);
        }
        edit
    }

    #[test]
    fn it_opens_with_all_the_text_selected_and_typing_replaces_it() {
        let edit = LineEdit::new("zsh");
        assert_eq!(shown(&edit), "[zsh]");
        assert_eq!(edit.cursor_chars(), 3);
        assert_eq!(shown(&keys("zsh", &[EditKey::Text("api")])), "api|");
        assert_eq!(shown(&LineEdit::new("")), "|", "nothing to select");
    }

    #[test]
    fn backspace_and_delete_remove_the_selection_or_a_character() {
        assert_eq!(
            shown(&keys("zsh", &[EditKey::Backspace(EditMods::NONE)])),
            "|"
        );
        assert_eq!(shown(&keys("zsh", &[EditKey::Delete])), "|");
        let edit = keys("zsh", &[EditKey::End, EditKey::Backspace(EditMods::NONE)]);
        assert_eq!(shown(&edit), "zs|");
        let edit = keys("zsh", &[EditKey::Home, EditKey::Delete]);
        assert_eq!(shown(&edit), "|sh");
        let edit = keys("", &[EditKey::Backspace(EditMods::NONE), EditKey::Delete]);
        assert_eq!(shown(&edit), "|", "nothing to remove at the ends");
    }

    #[test]
    fn the_arrows_drop_the_selection_and_move_by_characters() {
        assert_eq!(
            shown(&keys("zsh", &[EditKey::Right(EditMods::NONE)])),
            "zsh|"
        );
        assert_eq!(
            shown(&keys("zsh", &[EditKey::Left(EditMods::NONE)])),
            "|zsh"
        );
        let edit = keys(
            "zsh",
            &[
                EditKey::End,
                EditKey::Left(EditMods::NONE),
                EditKey::Left(EditMods::NONE),
            ],
        );
        assert_eq!(shown(&edit), "z|sh");
        assert_eq!(shown(&keys("zsh", &[EditKey::Home])), "|zsh");
    }

    #[test]
    fn words_are_reached_with_alt_and_the_ends_with_cmd() {
        let at_end = [EditKey::End];
        let edit = keys(
            "cargo run --release",
            &[at_end[0], EditKey::Left(EditMods::WORD)],
        );
        assert_eq!(shown(&edit), "cargo run --|release");
        let edit = keys(
            "cargo run --release",
            &[
                EditKey::Home,
                EditKey::Right(EditMods::WORD),
                EditKey::Right(EditMods::WORD),
            ],
        );
        assert_eq!(shown(&edit), "cargo run| --release");
        let edit = keys(
            "cargo run --release",
            &[at_end[0], EditKey::Backspace(EditMods::WORD)],
        );
        assert_eq!(shown(&edit), "cargo run --|");
        let edit = keys(
            "cargo run",
            &[
                EditKey::End,
                EditKey::Left(EditMods::NONE),
                EditKey::Backspace(EditMods::LINE),
            ],
        );
        assert_eq!(shown(&edit), "|n");
        let edit = keys(
            "cargo run",
            &[EditKey::Home, EditKey::Right(EditMods::LINE)],
        );
        assert_eq!(shown(&edit), "cargo run|");
    }

    #[test]
    fn select_all_selects_again() {
        let edit = keys("zsh", &[EditKey::Home, EditKey::SelectAll]);
        assert_eq!(shown(&edit), "[zsh]");
    }

    #[test]
    fn only_the_first_line_is_inserted_without_control_characters() {
        let edit = keys("", &[EditKey::Text("a\tb\x1bc\nsecond line")]);
        assert_eq!(edit.text(), "abc");
        let edit = keys("x", &[EditKey::End, EditKey::Text("\r\nrest")]);
        assert_eq!(edit.text(), "x");
    }

    #[test]
    fn accents_and_wide_characters_move_as_one() {
        let edit = keys("", &[EditKey::Text("añ漢"), EditKey::Left(EditMods::NONE)]);
        assert_eq!(shown(&edit), "añ|漢");
        assert_eq!(edit.cursor_chars(), 2);
        let edit = keys("añ漢", &[EditKey::End, EditKey::Backspace(EditMods::NONE)]);
        assert_eq!(edit.text(), "añ");
    }

    #[test]
    fn the_text_is_kept_to_its_limit() {
        let edit = keys("", &[EditKey::Text(&"x".repeat(300))]);
        assert_eq!(edit.text().chars().count(), EDIT_MAX_CHARS);
        let mut edit = edit;
        edit.key(EditKey::Text("y"));
        assert_eq!(edit.text().chars().count(), EDIT_MAX_CHARS);
        assert_eq!(LineEdit::new(&"x".repeat(300)).text().len(), EDIT_MAX_CHARS);
    }

    #[test]
    fn enter_gives_the_text_and_escape_cancels() {
        let mut edit = keys("zsh", &[EditKey::Text("api")]);
        assert_eq!(edit.key(EditKey::Enter), EditOutcome::Commit("api".into()));
        assert_eq!(edit.key(EditKey::Escape), EditOutcome::Cancel);
        assert_eq!(edit.key(EditKey::Home), EditOutcome::Editing);
    }
}
