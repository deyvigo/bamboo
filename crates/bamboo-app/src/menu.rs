//! The context menu of the sidebar: a menu of the system under the pointer, so the
//! application needs no menu of its own (H9.4).

use std::cell::Cell;

use objc2::encode::{Encode, Encoding};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{ClassType, class, define_class, msg_send, sel};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

use crate::dialog::ns_string;

/// What the menu offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuChoice {
    Rename,
    Close,
    NewSpace,
}

impl MenuChoice {
    const ALL: [Self; 3] = [Self::Rename, Self::Close, Self::NewSpace];

    fn title(self) -> &'static str {
        match self {
            Self::Rename => "Rename Space",
            Self::Close => "Close Space",
            Self::NewSpace => "New Space",
        }
    }

    /// The tag of its item, which tells the choice back.
    fn tag(self) -> isize {
        Self::ALL
            .iter()
            .position(|choice| *choice == self)
            .unwrap_or(0) as isize
    }

    fn from_tag(tag: isize) -> Option<Self> {
        usize::try_from(tag)
            .ok()
            .and_then(|index| Self::ALL.get(index))
            .copied()
    }
}

/// The items of the menu: the ones for an entry when there is one, a separator, and
/// `New Space`. `None` is the separator.
pub fn menu_items(on_entry: bool) -> Vec<Option<MenuChoice>> {
    if on_entry {
        vec![
            Some(MenuChoice::Rename),
            Some(MenuChoice::Close),
            None,
            Some(MenuChoice::NewSpace),
        ]
    } else {
        vec![Some(MenuChoice::NewSpace)]
    }
}

thread_local! {
    /// The tag of the item chosen while the menu was open.
    static CHOSEN: Cell<Option<isize>> = const { Cell::new(None) };
}

define_class!(
    // SAFETY: `NSObject` has no requirements for subclasses, and `MenuTarget` does not
    // implement `Drop`.
    #[unsafe(super(NSObject))]
    #[name = "BambooMenuTarget"]
    struct MenuTarget;

    impl MenuTarget {
        /// The action of every item: it keeps the tag of the one chosen.
        #[unsafe(method(choose:))]
        fn choose(&self, item: &AnyObject) {
            // SAFETY: `item` is the `NSMenuItem` that sends the action.
            let tag: isize = unsafe { msg_send![item, tag] };
            CHOSEN.set(Some(tag));
        }
    }
);

/// An `NSPoint`.
#[repr(C)]
#[derive(Clone, Copy)]
struct Point {
    x: f64,
    y: f64,
}

// SAFETY: two `CGFloat`s, which are `f64` on the 64-bit Macs Bamboo runs on.
unsafe impl Encode for Point {
    const ENCODING: Encoding = Encoding::Struct("CGPoint", &[f64::ENCODING, f64::ENCODING]);
}

/// Opens a menu with `items` at `point` of `window`, in points from its top left
/// corner, and returns what was chosen, `None` when it closes without a choice. It
/// blocks until it closes.
pub fn context_menu(
    window: &Window,
    point: (f64, f64),
    items: &[Option<MenuChoice>],
) -> Option<MenuChoice> {
    let handle = window.window_handle().ok()?;
    let RawWindowHandle::AppKit(handle) = handle.as_raw() else {
        return None;
    };
    // SAFETY: the view of the window lives as long as `window`, and the event loop
    // calls this on the main thread; every object is made here and used only inside.
    unsafe {
        let view: &AnyObject = handle.ns_view.cast::<AnyObject>().as_ref();
        let target: Retained<AnyObject> = msg_send![MenuTarget::class(), new];
        let menu: Retained<AnyObject> = msg_send![class!(NSMenu), new];
        let _: () = msg_send![&*menu, setAutoenablesItems: false];
        for item in items {
            let item: Retained<AnyObject> = match item {
                Some(choice) => {
                    let item: Retained<AnyObject> = msg_send![class!(NSMenuItem), new];
                    let _: () = msg_send![&*item, setTitle: ns_string(choice.title())];
                    let _: () = msg_send![&*item, setAction: sel!(choose:)];
                    let _: () = msg_send![&*item, setTarget: &*target];
                    let _: () = msg_send![&*item, setTag: choice.tag()];
                    item
                }
                None => msg_send![class!(NSMenuItem), separatorItem],
            };
            let _: () = msg_send![&*menu, addItem: &*item];
        }
        // The view counts from the bottom unless it is flipped.
        let flipped: bool = msg_send![view, isFlipped];
        let y = if flipped {
            point.1
        } else {
            let size = window.inner_size().to_logical::<f64>(window.scale_factor());
            size.height - point.1
        };
        CHOSEN.set(None);
        let _: bool = msg_send![
            &*menu,
            popUpMenuPositioningItem: None::<&AnyObject>,
            atLocation: Point { x: point.0, y },
            inView: view
        ];
    }
    CHOSEN.take().and_then(MenuChoice::from_tag)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_entry_offers_rename_and_close_and_anywhere_a_new_space() {
        assert_eq!(
            menu_items(true),
            [
                Some(MenuChoice::Rename),
                Some(MenuChoice::Close),
                None,
                Some(MenuChoice::NewSpace),
            ]
        );
        assert_eq!(menu_items(false), [Some(MenuChoice::NewSpace)]);
    }

    #[test]
    fn every_choice_comes_back_from_its_tag() {
        for choice in MenuChoice::ALL {
            assert_eq!(MenuChoice::from_tag(choice.tag()), Some(choice));
        }
        assert_eq!(MenuChoice::from_tag(-1), None);
        assert_eq!(MenuChoice::from_tag(3), None);
    }
}
