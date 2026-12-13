//! The system Quick Look panel (QLPreviewPanel) for a list of files
//! (docs/specs/22-open-with-and-default-app.md "Quick Look").
//!
//! The panel looks for its controller along the key window's responder
//! chain. [`show`] inserts a small controller object right after the app
//! window in that chain; it serves the current items as the panel's data
//! source and forwards arrow keys pressed in the panel to the app window,
//! so the file list's selection moves and [`update`] makes the panel
//! follow. Main thread only.

use std::cell::RefCell;
use std::ffi::c_void;
use std::path::PathBuf;

use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyObject, NSObjectProtocol, ProtocolObject};
use objc2::{
    define_class, msg_send, sel, ClassType, DefinedClass, MainThreadMarker, MainThreadOnly,
};
use objc2_app_kit::{NSEvent, NSEventType, NSResponder, NSView, NSWindow, NSWindowDelegate};
use objc2_foundation::{NSInteger, NSString, NSURL};
use objc2_quick_look_ui::{
    QLPreviewItem, QLPreviewPanel, QLPreviewPanelDataSource, QLPreviewPanelDelegate,
};

#[derive(Default)]
struct State {
    items: Vec<Retained<NSURL>>,
    controller: Option<Retained<Controller>>,
    /// [`show`] asked for the panel and it hasn't opened yet.
    open_pending: bool,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

struct ControllerIvars {
    /// The app window whose list the panel follows.
    window: RefCell<Weak<NSWindow>>,
}

define_class!(
    // SAFETY: NSResponder has no subclassing requirements; no Drop impl.
    #[unsafe(super(NSResponder))]
    #[thread_kind = MainThreadOnly]
    #[name = "NFQuickLookController"]
    #[ivars = ControllerIvars]
    struct Controller;

    impl Controller {
        #[unsafe(method(acceptsPreviewPanelControl:))]
        fn accepts_preview_panel_control(&self, _panel: Option<&QLPreviewPanel>) -> bool {
            true
        }

        #[unsafe(method(beginPreviewPanelControl:))]
        fn begin_preview_panel_control(&self, panel: Option<&QLPreviewPanel>) {
            if let Some(panel) = panel {
                // SAFETY: the controller outlives its use as data source
                // and delegate (it is kept in STATE).
                unsafe {
                    panel.setDataSource(Some(ProtocolObject::from_ref(self)));
                    let delegate: &AnyObject = self.as_ref();
                    panel.setDelegate(Some(delegate));
                    panel.reloadData();
                }
            }
        }

        /// The second half of [`show`], from the run loop.
        #[unsafe(method(openPanel:))]
        fn open_panel(&self, _sender: Option<&AnyObject>) {
            self.open();
        }

        #[unsafe(method(endPreviewPanelControl:))]
        fn end_preview_panel_control(&self, panel: Option<&QLPreviewPanel>) {
            if let Some(panel) = panel {
                // SAFETY: clearing the unretained references.
                unsafe {
                    panel.setDataSource(None);
                    panel.setDelegate(None);
                }
            }
        }
    }

    unsafe impl NSObjectProtocol for Controller {}

    unsafe impl NSWindowDelegate for Controller {}

    unsafe impl QLPreviewPanelDataSource for Controller {
        #[unsafe(method(numberOfPreviewItemsInPreviewPanel:))]
        fn number_of_preview_items(&self, _panel: Option<&QLPreviewPanel>) -> NSInteger {
            STATE.with(|s| s.borrow().items.len() as NSInteger)
        }

        #[unsafe(method_id(previewPanel:previewItemAtIndex:))]
        fn preview_item_at_index(
            &self,
            _panel: Option<&QLPreviewPanel>,
            index: NSInteger,
        ) -> Option<Retained<ProtocolObject<dyn QLPreviewItem>>> {
            STATE
                .with(|s| s.borrow().items.get(index.max(0) as usize).cloned())
                .map(ProtocolObject::from_retained)
        }
    }

    unsafe impl QLPreviewPanelDelegate for Controller {
        #[unsafe(method(previewPanel:handleEvent:))]
        fn handle_event(&self, panel: Option<&QLPreviewPanel>, event: Option<&NSEvent>) -> bool {
            event.is_some_and(|event| self.handle_key(panel, event))
        }
    }
);

/// The space bar's key code.
const SPACE_KEY: u16 = 49;

/// Left, right, down and up arrow key codes.
fn is_arrow_key(code: u16) -> bool {
    (123..=126).contains(&code)
}

impl Controller {
    /// Keys pressed while the panel has the keyboard: arrows move the
    /// selection in the app window (the panel then follows through
    /// [`update`]); Space closes the panel, as in Finder.
    fn handle_key(&self, panel: Option<&QLPreviewPanel>, event: &NSEvent) -> bool {
        if event.r#type() != NSEventType::KeyDown {
            return false;
        }
        let code = event.keyCode();
        if code == SPACE_KEY {
            if let Some(panel) = panel {
                panel.orderOut(None);
            }
            return true;
        }
        if !is_arrow_key(code) {
            return false;
        }
        let window = self.ivars().window.borrow().load();
        match window {
            Some(window) => {
                window.sendEvent(event);
                true
            }
            None => false,
        }
    }

    /// Open the panel on the current items, unless [`close`] came first.
    fn open(&self) {
        let pending = STATE.with(|s| std::mem::take(&mut s.borrow_mut().open_pending));
        if !pending {
            return;
        }
        // SAFETY: plain AppKit calls on the main thread.
        unsafe {
            let Some(panel) = QLPreviewPanel::sharedPreviewPanel(self.mtm()) else {
                return;
            };
            panel.updateController();
            if panel.currentController().is_none() {
                // The app window isn't key (the app is inactive): serve
                // the panel directly instead of through the responder
                // chain.
                panel.setDataSource(Some(ProtocolObject::from_ref(self)));
                let delegate: &AnyObject = self.as_ref();
                panel.setDelegate(Some(delegate));
            }
            panel.reloadData();
            panel.setCurrentPreviewItemIndex(0);
            panel.makeKeyAndOrderFront(None);
        }
    }

    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(ControllerIvars {
            window: RefCell::new(Weak::default()),
        });
        // SAFETY: NSResponder's init has this signature.
        unsafe { msg_send![super(this), init] }
    }
}

fn urls(paths: &[PathBuf]) -> Vec<Retained<NSURL>> {
    paths
        .iter()
        .map(|p| NSURL::fileURLWithPath(&NSString::from_str(&p.to_string_lossy())))
        .collect()
}

/// Put the controller into `window`'s responder chain (once).
fn attach(controller: &Controller, window: &NSWindow) {
    *controller.ivars().window.borrow_mut() = Weak::from(window);
    let own: *const NSResponder = controller.as_super();
    // SAFETY: walking and extending the responder chain of a live window on
    // the main thread; the controller is kept alive in STATE.
    unsafe {
        let mut responder = window.nextResponder();
        while let Some(r) = responder {
            if std::ptr::eq(&*r, own) {
                return;
            }
            responder = r.nextResponder();
        }
        controller.setNextResponder(window.nextResponder().as_deref());
        window.setNextResponder(Some(controller.as_super()));
    }
}

/// Show the Quick Look panel for `paths` in front of the window that owns
/// `ns_view` (a pointer to the app window's content NSView). An empty list
/// closes the panel.
///
/// The panel opens right after the caller returns to the run loop, not
/// during this call: opening loads the first preview in a nested run loop,
/// which runs the app's other main-thread work (timers, queued tasks,
/// events) meanwhile, so whatever the caller holds would still be held.
/// (From an action handler, a timer then found the UI state borrowed and
/// the app aborted.) It opens from the run loop and not from the main
/// dispatch queue because the panel needs that queue while loading: from a
/// block on it, the panel waits out its timeout.
///
/// # Safety
///
/// `ns_view` must point to a live NSView. Call on the main thread.
pub unsafe fn show(ns_view: *mut c_void, paths: &[PathBuf]) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    if paths.is_empty() {
        close();
        return;
    }
    // SAFETY: the caller passes a live NSView.
    let Some(view) = (unsafe { ns_view.cast::<NSView>().as_ref() }) else {
        return;
    };
    let Some(window) = view.window() else {
        return;
    };
    let controller = STATE.with(|s| {
        let mut state = s.borrow_mut();
        state.items = urls(paths);
        state.open_pending = true;
        state
            .controller
            .get_or_insert_with(|| Controller::new(mtm))
            .clone()
    });
    attach(&controller, &window);
    // SAFETY: NSObject's perform method, with `openPanel:`'s one object
    // argument; the controller is kept alive in STATE.
    unsafe {
        let _: () = msg_send![
            &*controller,
            performSelectorOnMainThread: sel!(openPanel:),
            withObject: None::<&AnyObject>,
            waitUntilDone: false
        ];
    }
}

/// Replace the panel's items while it is open (the selection moved).
pub fn update(paths: &[PathBuf]) {
    if !is_visible() {
        return;
    }
    if paths.is_empty() {
        return;
    }
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let changed = STATE.with(|s| {
        let mut state = s.borrow_mut();
        let new = urls(paths);
        let same = new.len() == state.items.len()
            && new
                .iter()
                .zip(&state.items)
                .all(|(a, b)| a.isEqual(Some(b)));
        if !same {
            state.items = new;
        }
        !same
    });
    if changed {
        // SAFETY: plain AppKit calls on the main thread.
        unsafe {
            if let Some(panel) = QLPreviewPanel::sharedPreviewPanel(mtm) {
                panel.reloadData();
                panel.setCurrentPreviewItemIndex(0);
            }
        }
    }
}

/// True while the panel is on screen.
pub fn is_visible() -> bool {
    let Some(mtm) = MainThreadMarker::new() else {
        return false;
    };
    // SAFETY: plain AppKit calls on the main thread.
    unsafe {
        QLPreviewPanel::sharedPreviewPanelExists(mtm)
            && QLPreviewPanel::sharedPreviewPanel(mtm).is_some_and(|p| p.isVisible())
    }
}

/// Close the panel if it is open (or about to open).
pub fn close() {
    STATE.with(|s| s.borrow_mut().open_pending = false);
    if !is_visible() {
        return;
    }
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    // SAFETY: plain AppKit calls on the main thread.
    unsafe {
        if let Some(panel) = QLPreviewPanel::sharedPreviewPanel(mtm) {
            panel.orderOut(None);
        }
    }
}
