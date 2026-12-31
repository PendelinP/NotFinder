//! Keeps the app from freezing when a window only seems to become the key
//! window.
//!
//! While another app is active, macOS sometimes sends a window
//! `windowDidBecomeKey:` although it isn't the key window. GPUI 0.2.2 answers
//! with `resignKeyWindow`, but holds the lock of the window's state meanwhile.
//! AppKit sends `windowDidResignKey:` right away, whose handler waits for the
//! same lock, forever. Zed fixed it in GPUI after 0.2.2
//! (<https://github.com/zed-industries/zed/pull/51035>): drop this module once
//! we use a GPUI with that fix.

use std::ffi::CStr;

use block2::RcBlock;
use objc2::ffi::imp_implementationWithBlock;
use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
use objc2::{msg_send, sel};

type KeyHandler = unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject);

/// Answer a false `windowDidBecomeKey:` for all windows of `class` before its
/// own handler sees it, the way the fix in GPUI does. Call it once per class,
/// before the first window opens. `false` if there is no such class, or it
/// has no handler for it.
pub fn answer_false_key_windows(class: &CStr) -> bool {
    let became_key = sel!(windowDidBecomeKey:);
    let Some(method) = AnyClass::get(class).and_then(|c| c.instance_method(became_key)) else {
        return false;
    };
    // SAFETY: every handler of this selector has this signature
    // (`-(void)windowDidBecomeKey:(NSNotification *)notification`).
    let original = unsafe { std::mem::transmute::<Imp, KeyHandler>(method.implementation()) };
    let handler = RcBlock::new(
        move |window: *mut AnyObject, notification: *mut AnyObject| {
            // SAFETY: AppKit's own arguments: a live window, on the main thread.
            unsafe {
                let is_key: bool = msg_send![window, isKeyWindow];
                if is_key {
                    original(window, became_key, notification);
                } else {
                    // Balances the false message, as GPUI does, but without its
                    // lock: the window hears `windowDidResignKey:` right away.
                    let _: () = msg_send![window, resignKeyWindow];
                }
            }
        },
    );
    // SAFETY: the block takes what the method takes, without the selector.
    // The runtime copies it and keeps it for good.
    unsafe {
        let hook = imp_implementationWithBlock(RcBlock::as_ptr(&handler).cast());
        method.set_implementation(hook);
    }
    true
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::sync::{Mutex, Once};

    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2::{define_class, msg_send, AllocAnyThread, ClassType, DefinedClass};
    use objc2_foundation::NSObject;

    use super::*;

    #[derive(Debug, PartialEq)]
    enum Heard {
        Active,
        Inactive,
        /// The handler ran while it was still running, with its lock held:
        /// GPUI waits here and the app is frozen.
        Frozen,
    }

    #[derive(Default)]
    struct State {
        is_key: Cell<bool>,
        lock: Mutex<()>,
        heard: RefCell<Vec<Heard>>,
    }

    define_class!(
        // A window as far as the key window is concerned, with the handlers
        // of GPUI 0.2.2 (`window_did_change_key_status`). A real NSWindow
        // needs the main thread, which tests don't run on.
        // SAFETY: NSObject has no subclassing requirements; no Drop impl.
        #[unsafe(super = NSObject)]
        #[name = "NFTestKeyWindow"]
        #[ivars = State]
        struct TestWindow;

        impl TestWindow {
            #[unsafe(method(isKeyWindow))]
            fn is_key_window(&self) -> bool {
                self.ivars().is_key.get()
            }

            #[unsafe(method(resignKeyWindow))]
            fn resign_key_window(&self) {
                self.ivars().is_key.set(false);
                self.tell(false);
            }

            #[unsafe(method(windowDidBecomeKey:))]
            fn did_become_key(&self, _: Option<&AnyObject>) {
                self.key_status_changed(true);
            }

            #[unsafe(method(windowDidResignKey:))]
            fn did_resign_key(&self, _: Option<&AnyObject>) {
                self.key_status_changed(false);
            }
        }
    );

    impl TestWindow {
        fn new(is_key: bool) -> Retained<TestWindow> {
            static ONCE: Once = Once::new();
            ONCE.call_once(|| {
                let class = TestWindow::class().name();
                assert!(answer_false_key_windows(class));
            });
            let this = TestWindow::alloc().set_ivars(State::default());
            // SAFETY: NSObject's initializer.
            let this: Retained<TestWindow> = unsafe { msg_send![super(this), init] };
            this.ivars().is_key.set(is_key);
            this
        }

        /// What AppKit does with a change: it calls the handler right away.
        fn tell(&self, became_key: bool) {
            let none: Option<&AnyObject> = None;
            // SAFETY: the methods above.
            unsafe {
                if became_key {
                    let _: () = msg_send![self, windowDidBecomeKey: none];
                } else {
                    let _: () = msg_send![self, windowDidResignKey: none];
                }
            }
        }

        fn key_status_changed(&self, became_key: bool) {
            let state = self.ivars();
            let Ok(lock) = state.lock.try_lock() else {
                state.heard.borrow_mut().push(Heard::Frozen);
                return;
            };
            let active = state.is_key.get();
            if became_key && !active {
                // SAFETY: the method above.
                let _: () = unsafe { msg_send![self, resignKeyWindow] };
                return;
            }
            drop(lock);
            let heard = if active {
                Heard::Active
            } else {
                Heard::Inactive
            };
            state.heard.borrow_mut().push(heard);
        }

        fn heard(&self) -> Vec<Heard> {
            self.ivars().heard.take()
        }
    }

    #[test]
    fn a_window_that_only_seems_key_does_not_freeze() {
        let window = TestWindow::new(false);
        window.tell(true);
        assert_eq!(window.heard(), [Heard::Inactive]);
        // It still hears of the real thing afterwards.
        window.ivars().is_key.set(true);
        window.tell(true);
        assert_eq!(window.heard(), [Heard::Active]);
    }

    #[test]
    fn real_changes_reach_the_window_as_before() {
        let window = TestWindow::new(true);
        window.tell(true);
        assert_eq!(window.heard(), [Heard::Active]);
        // SAFETY: the method above.
        let _: () = unsafe { msg_send![&*window, resignKeyWindow] };
        assert_eq!(window.heard(), [Heard::Inactive]);
    }

    #[test]
    fn says_when_there_is_nothing_to_answer_for() {
        assert!(!answer_false_key_windows(c"NFNoSuchWindow"));
        // A class without the handler.
        assert!(!answer_false_key_windows(c"NSObject"));
    }
}
