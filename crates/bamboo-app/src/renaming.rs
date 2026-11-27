//! The name of a tab or of a window being edited in its bar: which one, the field, and
//! the keys of the window system in the terms of the field.

use bamboo_ui::{EditKey, EditMods, LineEdit};
use winit::event::KeyEvent;
use winit::keyboard::{Key as WinitKey, ModifiersState, NamedKey};

use crate::session::SessionId;

/// Whose name is being edited: one field at a time, in the tab bar or in the sidebar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RenameTarget {
    /// A tab of the window shown.
    Tab(SessionId),
    /// A window of the sidebar, by its id.
    Window(u64),
}

/// The tab or the window whose name is being edited, and its field.
pub struct Renaming {
    pub target: RenameTarget,
    pub edit: LineEdit,
}

impl Renaming {
    /// The tab being renamed, if it is a tab.
    pub fn tab(&self) -> Option<SessionId> {
        match self.target {
            RenameTarget::Tab(id) => Some(id),
            RenameTarget::Window(_) => None,
        }
    }

    /// The window being renamed, if it is a window.
    pub fn window(&self) -> Option<u64> {
        match self.target {
            RenameTarget::Window(id) => Some(id),
            RenameTarget::Tab(_) => None,
        }
    }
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
