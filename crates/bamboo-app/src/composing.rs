//! The text the input method is composing (H11.5): a dead key waiting for the next one,
//! or a word of Japanese before it is chosen. It is drawn where the text goes, but it
//! is not text yet: the field and the shell only get what the input method commits.

use bamboo_render::Preedit;
use bamboo_ui::LineEdit;

/// The composition of a winit `Ime::Preedit`: its text and its cursor, given in bytes,
/// turned into characters (the end when there is none). `None` for an empty text, which
/// ends the composition.
pub fn preedit(text: &str, cursor: Option<(usize, usize)>) -> Option<Preedit> {
    if text.is_empty() {
        return None;
    }
    let cursor = cursor
        .and_then(|(start, _)| text.get(..start))
        .map_or_else(|| text.chars().count(), |before| before.chars().count());
    Some(Preedit {
        text: text.to_owned(),
        cursor,
    })
}

/// What a field shows: its text with the composition at the cursor.
#[derive(Debug, PartialEq, Eq)]
pub struct Composed {
    pub text: String,
    /// The cursor, in characters of `text`.
    pub cursor: usize,
    pub selected: bool,
    /// The characters of `text` being composed, as `(first, count)`.
    pub composing: Option<(usize, usize)>,
}

/// The text of `edit` with `preedit` at its cursor. While something is composed, the
/// selection does not show: what is committed replaces it.
pub fn compose(edit: &LineEdit, preedit: Option<&Preedit>) -> Composed {
    let cursor = edit.cursor_chars();
    let Some(preedit) = preedit else {
        return Composed {
            text: edit.text().to_owned(),
            cursor,
            selected: edit.all_selected(),
            composing: None,
        };
    };
    let chars: Vec<char> = edit.text().chars().collect();
    let count = preedit.text.chars().count();
    let text = chars[..cursor]
        .iter()
        .copied()
        .chain(preedit.text.chars())
        .chain(chars[cursor..].iter().copied())
        .collect();
    Composed {
        text,
        cursor: cursor + preedit.cursor.min(count),
        selected: false,
        composing: Some((cursor, count)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bamboo_ui::EditKey;

    #[test]
    fn the_cursor_of_the_input_method_is_counted_in_characters() {
        assert_eq!(preedit("", None), None);
        let dead = preedit("´", None).unwrap();
        assert_eq!(dead.cursor, 1, "without one, at the end");
        // `にほ` with the cursor after `に`: byte 3.
        assert_eq!(preedit("にほ", Some((3, 3))).unwrap().cursor, 1);
    }

    #[test]
    fn a_field_shows_the_composition_at_its_cursor_without_changing_its_text() {
        let mut edit = LineEdit::new("ac");
        // From all selected, left goes to the start; right, past `a`.
        edit.key(EditKey::Left(bamboo_ui::EditMods::NONE));
        edit.key(EditKey::Right(bamboo_ui::EditMods::NONE));
        assert_eq!(edit.cursor_chars(), 1);
        let shown = compose(&edit, preedit("´", None).as_ref());
        assert_eq!(
            shown,
            Composed {
                text: "a´c".to_owned(),
                cursor: 2,
                selected: false,
                composing: Some((1, 1)),
            }
        );
        assert_eq!(edit.text(), "ac");
        let plain = compose(&LineEdit::new("ac"), None);
        assert!(plain.selected);
        assert_eq!(plain.composing, None);
    }
}
