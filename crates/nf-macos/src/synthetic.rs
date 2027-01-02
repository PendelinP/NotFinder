//! Synthetic mouse events for the developer smoke test (`NF_SMOKE_KEYS`
//! steps `click:`, `dblclick:`, `press:`, `drag:`, `release:`,
//! `rightclick:`, `back:` and `forward:`): real AppKit events sent to the
//! app's own window, so they travel the same path as a trackpad click or
//! drag. No permission is needed for events an app sends to itself. (An
//! `NSEvent` made here always says button 0, so the right, back and forward
//! buttons are made from a `CGEvent`, which does carry the button.)
//!
//! A native file drag follows the real pointer and can't be made this way.
//! A `drag:` that begins one goes without the native session, and
//! [`file_drag`] sends the window what AppKit would send it as the drag's
//! destination (steps `file-enter:`, `file-move:`, `file-leave:` and
//! `file-drop:`).

use std::cell::RefCell;
use std::ffi::c_void;
use std::path::PathBuf;

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2::{msg_send, MainThreadMarker};
use objc2_app_kit::{
    NSApplication, NSDragOperation, NSEvent, NSEventModifierFlags, NSEventType,
    NSFilePromiseProvider, NSMenu, NSPasteboard, NSPasteboardItem, NSPasteboardWriting, NSView,
    NSWindowButton, NSWorkspace, NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification,
};
use objc2_core_graphics::{
    CGDisplayBounds, CGEvent, CGEventFlags, CGEventType, CGMainDisplayID, CGMouseButton,
};
use objc2_foundation::{NSArray, NSPoint, NSString};

pub use objc2_app_kit::NSEventModifierFlags as Modifiers;

use crate::drag;

/// Tell the app that a display setting in System Settings › Accessibility
/// changed (step `contrast:`), as macOS does, but only this process.
pub fn display_options_changed() {
    let center = NSWorkspace::sharedWorkspace().notificationCenter();
    // SAFETY: the notification comes without an object.
    unsafe {
        center.postNotificationName_object(
            NSWorkspaceAccessibilityDisplayOptionsDidChangeNotification,
            None,
        )
    };
}

/// What the mouse does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mouse {
    /// Move without a button.
    Move,
    Press,
    /// Move with the button held.
    Drag,
    Release,
    /// Press and release the right button.
    Right,
    /// Press and release the back button of a mouse.
    Back,
    /// Press and release the forward button of a mouse.
    Forward,
}

/// Click the left button `clicks` times at `(x, y)` (points from the top
/// left of the view's window), with ⌥ held if `option`.
///
/// # Safety
/// `ns_view` must be a live `NSView` in a window, and this must run on the
/// main thread outside any GPUI update (the events are handled right away).
pub unsafe fn click(ns_view: *mut c_void, x: f64, y: f64, clicks: isize, option: bool) {
    for count in 1..=clicks {
        for kind in [Mouse::Press, Mouse::Release] {
            // SAFETY: passed on from the caller.
            unsafe { mouse(ns_view, kind, x, y, count, option) };
        }
    }
}

/// One mouse event at `(x, y)` (points from the top left of the
/// view's window), as the `click_count`th click, with ⌥ held if `option`.
/// A drag is a `Press`, `Drag`s and a `Release`, sent as separate steps so
/// the app draws frames in between, as it would for a real drag.
///
/// # Safety
/// As for [`click`].
pub unsafe fn mouse(
    ns_view: *mut c_void,
    kind: Mouse,
    x: f64,
    y: f64,
    click_count: isize,
    option: bool,
) {
    // SAFETY: the caller passes a live NSView.
    let view: &NSView = unsafe { &*(ns_view as *const NSView) };
    let Some(window) = view.window() else {
        return;
    };
    let height = window
        .contentView()
        .map(|v| v.frame().size.height)
        .unwrap_or(0.0);
    let location = NSPoint::new(x, height - y);
    let kind = match kind {
        Mouse::Move => NSEventType::MouseMoved,
        Mouse::Press => NSEventType::LeftMouseDown,
        Mouse::Drag => NSEventType::LeftMouseDragged,
        Mouse::Release => NSEventType::LeftMouseUp,
        Mouse::Right => return other_button(view, 1, location),
        Mouse::Back => return other_button(view, 3, location),
        Mouse::Forward => return other_button(view, 4, location),
    };
    let modifiers = if option {
        NSEventModifierFlags::Option
    } else {
        NSEventModifierFlags::empty()
    };
    let event: Option<Retained<NSEvent>> =
        NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            kind,
            location,
            modifiers,
            0.0,
            window.windowNumber(),
            None,
            0,
            click_count,
            1.0,
        );
    // A file drag swallows the mouse-up.
    if kind == NSEventType::LeftMouseUp && drag::end_simulated() {
        return;
    }
    let Some(event) = event else { return };
    if kind == NSEventType::MouseMoved {
        // The window would drop it: AppKit sends moves by tracking areas.
        view.mouseMoved(&event);
    } else {
        drag::simulating(|| window.sendEvent(&event));
    }
}

/// Press and release mouse button `number` (1: right, 3: back, 4: forward)
/// at `location`, in AppKit's coordinates of the view's window.
fn other_button(view: &NSView, number: u32, location: NSPoint) {
    // The event belongs to no window, so AppKit reports its place on the
    // screen, measured from the bottom, as its place in the window.
    let screen_height = CGDisplayBounds(CGMainDisplayID()).size.height;
    let position = NSPoint::new(location.x, screen_height - location.y);
    let (down, up) = match number {
        1 => (CGEventType::RightMouseDown, CGEventType::RightMouseUp),
        _ => (CGEventType::OtherMouseDown, CGEventType::OtherMouseUp),
    };
    for kind in [down, up] {
        let event = CGEvent::new_mouse_event(None, kind, position, CGMouseButton(number));
        let Some(event) = event.and_then(|e| NSEvent::eventWithCGEvent(&e)) else {
            return;
        };
        match kind {
            CGEventType::RightMouseDown => view.rightMouseDown(&event),
            CGEventType::RightMouseUp => view.rightMouseUp(&event),
            CGEventType::OtherMouseDown => view.otherMouseDown(&event),
            _ => view.otherMouseUp(&event),
        }
    }
}

/// Close the view's window as its red button does (the window may ask or
/// save first).
///
/// # Safety
/// As for [`click`].
pub unsafe fn close(ns_view: *mut c_void) {
    // SAFETY: the caller passes a live NSView.
    let view: &NSView = unsafe { &*(ns_view as *const NSView) };
    if let Some(window) = view.window() {
        window.performClose(None);
    }
}

/// Click the red button of the view's window with ⌥ held. The click waits in
/// the app's event queue, because the button takes over the mouse until it
/// is let go.
///
/// # Safety
/// As for [`click`].
pub unsafe fn option_close(ns_view: *mut c_void) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    // SAFETY: the caller passes a live NSView.
    let view: &NSView = unsafe { &*(ns_view as *const NSView) };
    let Some(window) = view.window() else {
        return;
    };
    let Some(button) = window.standardWindowButton(NSWindowButton::CloseButton) else {
        return;
    };
    let frame = button.convertRect_toView(button.bounds(), None);
    let middle = NSPoint::new(
        frame.origin.x + frame.size.width / 2.0,
        frame.origin.y + frame.size.height / 2.0,
    );
    let app = NSApplication::sharedApplication(mtm);
    for kind in [NSEventType::LeftMouseDown, NSEventType::LeftMouseUp] {
        let event = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
            kind,
            middle,
            NSEventModifierFlags::Option,
            0.0,
            window.windowNumber(),
            None,
            0,
            1,
            1.0,
        );
        if let Some(event) = event {
            app.postEvent_atStart(&event, false);
        }
    }
}

/// Press and release the key with the hardware `code` (13 is W) and these
/// modifiers. The key travels as a real one does: the key window first, then
/// the menu bar.
pub fn press_key(code: u16, modifiers: Modifiers) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let app = NSApplication::sharedApplication(mtm);
    for down in [true, false] {
        let Some(event) = CGEvent::new_keyboard_event(None, code, down) else {
            return;
        };
        // The device-independent bits are the same in both frameworks.
        CGEvent::set_flags(Some(&event), CGEventFlags(modifiers.0 as u64));
        if let Some(event) = NSEvent::eventWithCGEvent(&event) {
            app.postEvent_atStart(&event, false);
        }
    }
}

/// The items of the menu bar's menu `title`, checked for whether they can
/// be used right now, as when the user opens it: `New Tab [⌘t]`, with `(off)`
/// behind a greyed one and `(with ⌥)` behind one that shows only then, in
/// place of the item before it. Call it outside any GPUI update.
pub fn menu_items(title: &str) -> Vec<String> {
    let Some(mtm) = MainThreadMarker::new() else {
        return Vec::new();
    };
    let menu = NSApplication::sharedApplication(mtm)
        .mainMenu()
        .and_then(|bar| bar.itemWithTitle(&NSString::from_str(title)))
        .and_then(|item| item.submenu());
    menu.map(|menu| describe_items(&menu)).unwrap_or_default()
}

fn describe_items(menu: &NSMenu) -> Vec<String> {
    menu.update();
    let items = menu.itemArray();
    items
        .iter()
        .filter(|item| !item.isSeparatorItem() && !item.isHidden())
        .map(|item| {
            let mut text = item.title().to_string();
            let key = item.keyEquivalent().to_string();
            if !key.is_empty() {
                let mask = item.keyEquivalentModifierMask();
                let modifiers: String = [
                    (NSEventModifierFlags::Control, '⌃'),
                    (NSEventModifierFlags::Option, '⌥'),
                    (NSEventModifierFlags::Shift, '⇧'),
                    (NSEventModifierFlags::Command, '⌘'),
                ]
                .into_iter()
                .filter_map(|(flag, sign)| mask.contains(flag).then_some(sign))
                .collect();
                text.push_str(&format!(" [{modifiers}{key}]"));
            }
            if item.isAlternate() {
                text.push_str(" (with ⌥)");
            }
            if !item.isEnabled() {
                text.push_str(" (off)");
            }
            text
        })
        .collect()
}

/// Hand `path` to the app as macOS does for `open <folder>` or a drop on
/// the Dock icon. Call it outside any GPUI update.
pub fn open_from_outside(path: &std::path::Path) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let app = NSApplication::sharedApplication(mtm);
    if let Some(delegate) = app.delegate() {
        let urls = NSArray::from_retained_slice(&[crate::files::file_url(path)]);
        // SAFETY: an NSApplicationDelegate method; GPUI's delegate has it.
        let _: () = unsafe { msg_send![&*delegate, application: &*app, openURLs: &*urls] };
    }
}

/// Quit as the Dock icon's menu does. Call it outside any GPUI update.
pub fn terminate() {
    if let Some(mtm) = MainThreadMarker::new() {
        NSApplication::sharedApplication(mtm).terminate(None);
    }
}

/// Click the app's Dock icon. Call it outside any GPUI update.
pub fn dock_click() {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let app = NSApplication::sharedApplication(mtm);
    if let Some(delegate) = app.delegate() {
        let visible = app.windows().iter().any(|w| w.isVisible());
        // SAFETY: as above; GPUI's version returns nothing.
        let _: () = unsafe {
            msg_send![&*delegate, applicationShouldHandleReopen: &*app, hasVisibleWindows: visible]
        };
    }
}

/// The items the app adds to its Dock icon's right-click menu, as in
/// [`menu_items`]. Call it outside any GPUI update.
pub fn dock_menu_items() -> Vec<String> {
    dock_menu()
        .map(|menu| describe_items(&menu))
        .unwrap_or_default()
}

/// Choose `title` in the Dock icon's right-click menu; whether it is there.
/// Call it outside any GPUI update.
pub fn choose_in_dock_menu(title: &str) -> bool {
    let Some(menu) = dock_menu() else {
        return false;
    };
    menu.update();
    let index = menu.indexOfItemWithTitle(&NSString::from_str(title));
    if index >= 0 {
        menu.performActionForItemAtIndex(index);
    }
    index >= 0
}

fn dock_menu() -> Option<Retained<NSMenu>> {
    let app = NSApplication::sharedApplication(MainThreadMarker::new()?);
    let delegate = app.delegate()?;
    // SAFETY: an NSApplicationDelegate method; GPUI's delegate has it and
    // returns a menu or nil.
    unsafe { msg_send![&*delegate, applicationDockMenu: &*app] }
}

/// Where files dragged over the view are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileDrag {
    Enter,
    Move,
    /// Out of the window.
    Leave,
    /// Let go: the files land, and a simulated drag ends.
    Drop,
}

/// A pasteboard of its own with promises of files with these names.
pub(crate) fn promising(names: &[String]) -> Retained<NSPasteboard> {
    let pasteboard = crate::pasteboard::own_pasteboard();
    let writers: Vec<Retained<ProtocolObject<dyn NSPasteboardWriting>>> = names
        .iter()
        .map(|_| ProtocolObject::from_retained(promise("com.apple.mail.email")))
        .collect();
    pasteboard.writeObjects(&NSArray::from_retained_slice(&writers));
    pasteboard
}

/// A promise of a file of this type.
fn promise(kind: &str) -> Retained<NSFilePromiseProvider> {
    let provider = NSFilePromiseProvider::new();
    provider.setFileType(&NSString::from_str(kind));
    provider
}

/// A pasteboard of its own with web addresses and their titles, as browsers
/// fill it. `promised`: with the promise of a file of this type for the
/// first, as Safari has for its address bar and every browser for a picture.
pub(crate) fn linking(
    links: &[(String, String)],
    promised: Option<&str>,
) -> Retained<NSPasteboard> {
    let pasteboard = crate::pasteboard::own_pasteboard();
    let text = NSString::from_str;
    let mut writers: Vec<Retained<ProtocolObject<dyn NSPasteboardWriting>>> = Vec::new();
    for (address, title) in links {
        let item = NSPasteboardItem::new();
        item.setString_forType(&text(address), &text(crate::links::ADDRESS));
        item.setString_forType(&text(title), &text(crate::links::TITLE));
        writers.push(ProtocolObject::from_retained(item));
    }
    if let Some(kind) = promised {
        writers.push(ProtocolObject::from_retained(promise(kind)));
    }
    pasteboard.writeObjects(&NSArray::from_retained_slice(&writers));
    pasteboard
}

thread_local! {
    /// The running drag of promised files or links: the same one until it is
    /// dropped.
    static PROMISING: RefCell<Option<Retained<NSPasteboard>>> = const { RefCell::new(None) };
}

/// What a drag brings along.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Dragged {
    Files(Vec<PathBuf>),
    /// Names of files that the other app writes only when they are dropped.
    /// One that starts with "broken" never arrives.
    Promised(Vec<String>),
    /// Web addresses and their titles, from a browser.
    Links(Vec<(String, String)>),
}

/// Tell the view's window that `dragged` is dragged over it, at `(x, y)`
/// (points from its top left), or dropped there. Returns the
/// `NSDragOperation` the window answers with, which picks the cursor badge.
///
/// # Safety
/// As for [`click`]; the window must be a dragging destination, as GPUI's
/// windows are.
pub unsafe fn file_drag(
    ns_view: *mut c_void,
    kind: FileDrag,
    x: f64,
    y: f64,
    dragged: &Dragged,
) -> usize {
    // SAFETY: the caller passes a live NSView.
    let view: &NSView = unsafe { &*(ns_view as *const NSView) };
    let Some(window) = view.window() else {
        return 0;
    };
    let (pasteboard, allowed) = match dragged {
        Dragged::Files(paths) => (
            drag::pasteboard_with(paths),
            NSDragOperation::Copy | NSDragOperation::Move | NSDragOperation::Generic,
        ),
        Dragged::Promised(_) | Dragged::Links(_) => {
            if kind == FileDrag::Enter {
                PROMISING.set(match dragged {
                    Dragged::Promised(names) => Some(promising(names)),
                    Dragged::Links(links) => Some(linking(links, None)),
                    Dragged::Files(_) => None,
                });
            }
            let Some(pasteboard) = PROMISING.with(|p| p.borrow().clone()) else {
                return 0;
            };
            if let (FileDrag::Drop, Dragged::Promised(names)) = (kind, dragged) {
                crate::promises::simulate(names.clone());
            }
            let allowed = match dragged {
                Dragged::Links(_) => NSDragOperation::Copy | NSDragOperation::Link,
                _ => NSDragOperation::Copy,
            };
            (pasteboard, allowed)
        }
    };
    let location = NSPoint::new(x, view.frame().size.height - y);
    let info = drag::DraggingInfo::new(pasteboard.clone(), location, allowed);
    // SAFETY: the NSDraggingDestination methods take the
    // dragging info and, but for the last one, return an operation.
    unsafe {
        let operation = match kind {
            FileDrag::Enter => msg_send![&*window, draggingEntered: &*info],
            FileDrag::Move => msg_send![&*window, draggingUpdated: &*info],
            FileDrag::Leave => {
                let _: () = msg_send![&*window, draggingExited: &*info];
                0
            }
            FileDrag::Drop => {
                let operation = msg_send![&*window, draggingUpdated: &*info];
                let _: bool = msg_send![&*window, performDragOperation: &*info];
                let _: () = msg_send![&*window, concludeDragOperation: &*info];
                drag::end_simulated();
                operation
            }
        };
        // A drag of promised files or links goes on with its pasteboard.
        if matches!(dragged, Dragged::Files(_)) || kind == FileDrag::Drop {
            let _: () = msg_send![&*pasteboard, releaseGlobally];
        }
        operation
    }
}
