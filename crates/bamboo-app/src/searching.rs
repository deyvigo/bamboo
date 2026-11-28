//! The field of a search over the terminal of a tab (H11.1): which tab, the field, and
//! what the keys of the window system do in it.

use bamboo_ui::{EditKey, LineEdit};
use winit::event::KeyEvent;
use winit::keyboard::{Key as WinitKey, ModifiersState, NamedKey};

use crate::renaming::{RenameInput, rename_input};
use crate::session::SessionId;

/// The search of a tab being typed.
pub struct SearchField {
    /// The tab whose terminal is searched.
    pub session: SessionId,
    pub edit: LineEdit,
}

/// What a key does while the field is open.
#[derive(Debug, PartialEq, Eq)]
pub enum SearchInput<'a> {
    /// Edits the text.
    Key(EditKey<'a>),
    /// `cmd+v`: the clipboard goes into the field.
    Paste,
    /// To the older match (`enter`, `cmd+g`), or the newer one (`shift+enter`,
    /// `cmd+shift+g`).
    Step { older: bool },
    /// `escape`: the field closes.
    Close,
}

/// What a key of the field is, apart from the text it types.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldKey<'a> {
    Enter,
    Escape,
    /// A character, without the modifiers.
    Char(&'a str),
    Other,
}

/// The commands of the field that are not editing: `enter`, `escape` and `cmd+g`, with
/// `shift` going the other way. `None` for the other keys, which edit the text.
pub fn command(key: FieldKey<'_>, mods: ModifiersState) -> Option<SearchInput<'static>> {
    let (cmd, shift) = (mods.super_key(), mods.shift_key());
    match key {
        FieldKey::Enter if !cmd && !mods.control_key() => Some(SearchInput::Step { older: !shift }),
        FieldKey::Escape => Some(SearchInput::Close),
        FieldKey::Char(text) if cmd && !mods.control_key() && text.eq_ignore_ascii_case("g") => {
            Some(SearchInput::Step { older: !shift })
        }
        _ => None,
    }
}

/// What the key of `event`, with `mods` held, does to the field. `None` for the keys
/// that do nothing there.
pub fn search_input(event: &KeyEvent, mods: ModifiersState) -> Option<SearchInput<'_>> {
    use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;
    let without = event.key_without_modifiers();
    let key = match (&event.logical_key, &without) {
        (WinitKey::Named(NamedKey::Enter), _) => FieldKey::Enter,
        (WinitKey::Named(NamedKey::Escape), _) => FieldKey::Escape,
        (_, WinitKey::Character(text)) => FieldKey::Char(text.as_str()),
        _ => FieldKey::Other,
    };
    if let Some(command) = command(key, mods) {
        return Some(command);
    }
    match rename_input(event, mods)? {
        RenameInput::Key(key) => Some(SearchInput::Key(key)),
        RenameInput::Paste => Some(SearchInput::Paste),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mods(cmd: bool, shift: bool) -> ModifiersState {
        let mut mods = ModifiersState::empty();
        mods.set(ModifiersState::SUPER, cmd);
        mods.set(ModifiersState::SHIFT, shift);
        mods
    }

    #[test]
    fn enter_and_cmd_g_go_up_and_with_shift_down() {
        let up = Some(SearchInput::Step { older: true });
        let down = Some(SearchInput::Step { older: false });
        assert_eq!(command(FieldKey::Enter, mods(false, false)), up);
        assert_eq!(command(FieldKey::Enter, mods(false, true)), down);
        assert_eq!(command(FieldKey::Char("g"), mods(true, false)), up);
        assert_eq!(command(FieldKey::Char("G"), mods(true, true)), down);
    }

    #[test]
    fn escape_closes_and_the_rest_edits_the_text() {
        assert_eq!(
            command(FieldKey::Escape, mods(false, false)),
            Some(SearchInput::Close)
        );
        assert_eq!(command(FieldKey::Char("g"), mods(false, false)), None);
        assert_eq!(command(FieldKey::Char("a"), mods(true, false)), None);
        assert_eq!(command(FieldKey::Other, mods(true, false)), None);
    }
}
