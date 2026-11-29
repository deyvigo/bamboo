//! The click on the Dock icon (H12.5): macOS sends the application the "reopen" Apple
//! event, also when it is opened again from Spotlight, Finder or `open` while it runs.
//! winit does not pass it on, so a handler of its own turns it into
//! [`UserEvent::Reopen`].

use std::cell::RefCell;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{ClassType, class, define_class, msg_send, sel};
use winit::event_loop::EventLoopProxy;

use crate::app::UserEvent;

/// `kCoreEventClass`: `'aevt'`.
const CORE_EVENT_CLASS: u32 = u32::from_be_bytes(*b"aevt");
/// `kAEReopenApplication`: `'rapp'`.
const REOPEN_APPLICATION: u32 = u32::from_be_bytes(*b"rapp");

thread_local! {
    /// Where the event goes; the handler runs on the main thread, as the event loop.
    static PROXY: RefCell<Option<EventLoopProxy<UserEvent>>> = const { RefCell::new(None) };
}

define_class!(
    // SAFETY: `NSObject` has no requirements for subclasses, and `ReopenHandler` does
    // not implement `Drop`.
    #[unsafe(super(NSObject))]
    #[name = "BambooReopenHandler"]
    struct ReopenHandler;

    impl ReopenHandler {
        #[unsafe(method(handleReopen:withReplyEvent:))]
        fn handle_reopen(&self, _event: &AnyObject, _reply: &AnyObject) {
            PROXY.with_borrow(|proxy| {
                if let Some(proxy) = proxy {
                    let _ = proxy.send_event(UserEvent::Reopen);
                }
            });
        }
    }
);

/// Sends [`UserEvent::Reopen`] through `proxy` each time macOS asks to reopen. Called
/// once, on the main thread, after the application finished launching.
pub fn install(proxy: EventLoopProxy<UserEvent>) {
    PROXY.set(Some(proxy));
    // SAFETY: on the main thread, with `NSApp` running; the event manager does not keep
    // the handler, so it is left alive for the rest of the run.
    unsafe {
        let handler: Retained<AnyObject> = msg_send![ReopenHandler::class(), new];
        let manager: *mut AnyObject =
            msg_send![class!(NSAppleEventManager), sharedAppleEventManager];
        if manager.is_null() {
            tracing::warn!("no Apple event manager: the Dock icon will not reopen the window");
            return;
        }
        let _: () = msg_send![
            &*manager,
            setEventHandler: &*handler,
            andSelector: sel!(handleReopen:withReplyEvent:),
            forEventClass: CORE_EVENT_CLASS,
            andEventID: REOPEN_APPLICATION
        ];
        std::mem::forget(handler);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_codes_are_the_four_letters_of_apple() {
        assert_eq!(CORE_EVENT_CLASS, 0x6165_7674);
        assert_eq!(REOPEN_APPLICATION, 0x7261_7070);
    }
}
