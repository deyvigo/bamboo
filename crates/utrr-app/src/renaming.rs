//! The name of a tab being edited in the bar: which tab, the field, and the keys of the
//! window system in the terms of the field.

use utrr_ui::{EditKey, EditMods, LineEdit};
use winit::event::KeyEvent;
use winit::keyboard::{Key as WinitKey, ModifiersState, NamedKey};

use crate::session::SessionId;

/// The tab whose name is being edited, and its field.
pub struct Renaming {
    pub id: SessionId,
    pub edit: LineEdit,
}

/// What a key does while a name is being edited.
#[derive(Debug, PartialEq, Eq)]
pub enum RenameInput<'a> {
    Key(EditKey<'a>),
    /// `cmd+v`: the clipboard goes into the field.
    Paste,
}

/// What the key of `event`, with `mods` held, does to the field. `None` for the keys
/// that do nothing there: the combinations with `cmd` or `ctrl` it does not know.
pub fn rename_input(event: &KeyEvent, mods: ModifiersState) -> Option<RenameInput<'_>> {
    use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;
    let cmd = mods.super_key();
    let ctrl = mods.control_key();
    let reach = if cmd {
        EditMods::LINE
    } else if mods.alt_key() {
        EditMods::WORD
    } else {
        EditMods::NONE
    };
    let key = match &event.logical_key {
        WinitKey::Named(NamedKey::Enter) => EditKey::Enter,
        WinitKey::Named(NamedKey::Escape) => EditKey::Escape,
        WinitKey::Named(NamedKey::Backspace) => EditKey::Backspace(reach),
        WinitKey::Named(NamedKey::Delete) => EditKey::Delete,
        WinitKey::Named(NamedKey::ArrowLeft) => EditKey::Left(reach),
        WinitKey::Named(NamedKey::ArrowRight) => EditKey::Right(reach),
        WinitKey::Named(NamedKey::Home) => EditKey::Home,
        WinitKey::Named(NamedKey::End) => EditKey::End,
        _ if cmd || ctrl => {
            let WinitKey::Character(text) = event.key_without_modifiers() else {
                return None;
            };
            return match (cmd, ctrl, text.as_str()) {
                (true, false, "a") => Some(RenameInput::Key(EditKey::SelectAll)),
                (true, false, "v") => Some(RenameInput::Paste),
                (false, true, "a") => Some(RenameInput::Key(EditKey::Home)),
                (false, true, "e") => Some(RenameInput::Key(EditKey::End)),
                _ => None,
            };
        }
        _ => EditKey::Text(event.text.as_ref()?.as_str()),
    };
    Some(RenameInput::Key(key))
}
