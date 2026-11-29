//! The questions the application asks with the system's own dialogs, so it needs no
//! interface of its own for them.

use std::ffi::CString;

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};

/// What `NSAlert` returns for its first button.
const FIRST_BUTTON: isize = 1000;

/// An `NSString` with `text`; the autorelease pool of the event loop owns it.
///
/// # Safety
/// Call it on the main thread.
pub(crate) unsafe fn ns_string(text: &str) -> Option<&'static AnyObject> {
    // A NUL cannot be in a C string; nothing here has one.
    let text = CString::new(text.replace('\0', "")).ok()?;
    unsafe { msg_send![class!(NSString), stringWithUTF8String: text.as_ptr()] }
}

/// Asks whether to paste text of `lines` lines, which a shell would run line by line.
/// `true` is «Paste». It blocks until the user answers.
pub fn confirm_paste(lines: usize) -> bool {
    let message = format!("Paste {lines} lines?");
    let detail = "The shell can run each line as soon as it arrives.";
    // SAFETY: on the main thread, where the event loop calls it; every object is made
    // here and used only inside this function.
    unsafe {
        let alert: Retained<AnyObject> = msg_send![class!(NSAlert), new];
        let _: () = msg_send![&*alert, setMessageText: ns_string(&message)];
        let _: () = msg_send![&*alert, setInformativeText: ns_string(detail)];
        let _: Option<&AnyObject> = msg_send![&*alert, addButtonWithTitle: ns_string("Paste")];
        let _: Option<&AnyObject> = msg_send![&*alert, addButtonWithTitle: ns_string("Cancel")];
        let response: isize = msg_send![&*alert, runModal];
        response == FIRST_BUTTON
    }
}

/// Asks whether to close a tab where `program` still runs, which closing ends. `true` is
/// «Close». It blocks until the user answers.
pub fn confirm_close_tab(program: Option<&str>) -> bool {
    let detail = crate::closing::running_detail(program);
    // SAFETY: as in `confirm_paste`.
    unsafe {
        let alert: Retained<AnyObject> = msg_send![class!(NSAlert), new];
        let _: () = msg_send![&*alert, setMessageText: ns_string("Close this tab?")];
        let _: () = msg_send![&*alert, setInformativeText: ns_string(&detail)];
        let _: Option<&AnyObject> = msg_send![&*alert, addButtonWithTitle: ns_string("Close")];
        let _: Option<&AnyObject> = msg_send![&*alert, addButtonWithTitle: ns_string("Cancel")];
        let response: isize = msg_send![&*alert, runModal];
        response == FIRST_BUTTON
    }
}

/// Asks whether to close a pane where `program` still runs, which closing ends (H13.1).
/// `true` is «Close». It blocks until the user answers.
pub fn confirm_close_pane(program: Option<&str>) -> bool {
    confirm_close("Close this pane?", &crate::closing::running_detail(program))
}

/// Asks whether to close a tab whose panes run programs; `detail` says which (H13.1).
pub fn confirm_close_tab_detail(detail: &str) -> bool {
    confirm_close("Close this tab?", detail)
}

/// Asks `message`, with `detail` below, and «Close» and «Cancel». `true` is «Close».
fn confirm_close(message: &str, detail: &str) -> bool {
    // SAFETY: as in `confirm_paste`.
    unsafe {
        let alert: Retained<AnyObject> = msg_send![class!(NSAlert), new];
        let _: () = msg_send![&*alert, setMessageText: ns_string(message)];
        let _: () = msg_send![&*alert, setInformativeText: ns_string(detail)];
        let _: Option<&AnyObject> = msg_send![&*alert, addButtonWithTitle: ns_string("Close")];
        let _: Option<&AnyObject> = msg_send![&*alert, addButtonWithTitle: ns_string("Cancel")];
        let response: isize = msg_send![&*alert, runModal];
        response == FIRST_BUTTON
    }
}

/// Asks whether to close a window of the sidebar where programs still run, which closing
/// ends; `detail` says which. `true` is «Close». It blocks until the user answers.
pub fn confirm_close_space(detail: &str) -> bool {
    // SAFETY: as in `confirm_paste`.
    unsafe {
        let alert: Retained<AnyObject> = msg_send![class!(NSAlert), new];
        let _: () = msg_send![&*alert, setMessageText: ns_string("Close this space?")];
        let _: () = msg_send![&*alert, setInformativeText: ns_string(detail)];
        let _: Option<&AnyObject> = msg_send![&*alert, addButtonWithTitle: ns_string("Close")];
        let _: Option<&AnyObject> = msg_send![&*alert, addButtonWithTitle: ns_string("Cancel")];
        let response: isize = msg_send![&*alert, runModal];
        response == FIRST_BUTTON
    }
}
