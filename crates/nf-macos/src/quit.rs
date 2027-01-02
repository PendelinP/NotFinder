//! Lets the app have a say before it quits. ⌘Q, Quit in the menu of its Dock
//! icon, logging out and shutting down all end in `terminate:`, which asks the
//! delegate first. GPUI's delegate has no answer to that, so it gets one here.

use std::cell::RefCell;
use std::ffi::CStr;

use objc2::ffi::class_addMethod;
use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
use objc2::sel;
use objc2_app_kit::NSApplicationTerminateReply;

type MayQuit = Box<dyn Fn() -> bool>;
type Handler = unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject) -> usize;

/// `-(NSUInteger)applicationShouldTerminate:(id)sender`
const SIGNATURE: &CStr = c"Q@:@";

thread_local! {
    static MAY_QUIT: RefCell<Option<MayQuit>> = const { RefCell::new(None) };
}

/// Ask `may_quit` whenever the app is about to quit; `false` keeps it open.
/// `delegate` is the class of the app's delegate. Call it on the main thread,
/// where `may_quit` is asked too. Returns whether it is installed: `false` if
/// there is no such class, or if it already has an answer.
pub fn ask_first(delegate: &CStr, may_quit: impl Fn() -> bool + 'static) -> bool {
    let Some(class) = AnyClass::get(delegate) else {
        return false;
    };
    // SAFETY: both are function pointers, and the signature below is the
    // handler's.
    let handler: Imp = unsafe { std::mem::transmute::<Handler, Imp>(should_terminate) };
    // SAFETY: a registered class, which takes new methods at any time.
    let added = unsafe {
        class_addMethod(
            (class as *const AnyClass).cast_mut(),
            sel!(applicationShouldTerminate:),
            handler,
            SIGNATURE.as_ptr(),
        )
    };
    if added.as_bool() {
        MAY_QUIT.set(Some(Box::new(may_quit)));
    }
    added.as_bool()
}

unsafe extern "C-unwind" fn should_terminate(
    _: *mut AnyObject,
    _: Sel,
    _: *mut AnyObject,
) -> usize {
    let may_quit = MAY_QUIT.with_borrow(|ask| ask.as_ref().is_none_or(|ask| ask()));
    let reply = match may_quit {
        true => NSApplicationTerminateReply::TerminateNow,
        false => NSApplicationTerminateReply::TerminateCancel,
    };
    reply.0
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use objc2::rc::Retained;
    use objc2::{define_class, msg_send, ClassType};
    use objc2_foundation::NSObject;

    use super::*;

    define_class!(
        // A delegate without an answer, as GPUI's.
        // SAFETY: NSObject has no subclassing requirements; no Drop impl.
        #[unsafe(super = NSObject)]
        #[name = "NFTestQuitDelegate"]
        struct Delegate;
    );

    #[test]
    fn the_app_has_a_say() {
        let _ = Delegate::class();
        let busy = Rc::new(Cell::new(true));
        let asked = busy.clone();
        assert!(ask_first(c"NFTestQuitDelegate", move || !asked.get()));
        // SAFETY: NSObject's new.
        let delegate: Retained<Delegate> = unsafe { msg_send![Delegate::class(), new] };
        let reply = || -> usize {
            let sender: Option<&AnyObject> = None;
            // SAFETY: the method was added with this signature.
            unsafe { msg_send![&*delegate, applicationShouldTerminate: sender] }
        };
        assert_eq!(reply(), NSApplicationTerminateReply::TerminateCancel.0);
        busy.set(false);
        assert_eq!(reply(), NSApplicationTerminateReply::TerminateNow.0);

        assert!(!ask_first(c"NFTestQuitDelegate", || true), "only once");
        assert!(!ask_first(c"NFNoSuchClass", || true));
    }
}
