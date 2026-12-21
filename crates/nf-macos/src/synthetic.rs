//! Synthetic mouse events for the developer smoke test (`NF_SMOKE_KEYS`
//! steps `click:`, `dblclick:`, `press:`, `drag:` and `release:`): real
//! AppKit events sent to the app's own window, so they travel the same path
//! as a trackpad click or drag. No permission is needed for events an app
//! sends to itself. (Right clicks can't be made this way: AppKit reports
//! them as button 0.)

use std::ffi::c_void;

use objc2::rc::Retained;
use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSEventType, NSView};
use objc2_foundation::NSPoint;

/// What the left button does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mouse {
    Press,
    /// Move with the button held.
    Drag,
    Release,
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

/// One left-button event at `(x, y)` (points from the top left of the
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
        Mouse::Press => NSEventType::LeftMouseDown,
        Mouse::Drag => NSEventType::LeftMouseDragged,
        Mouse::Release => NSEventType::LeftMouseUp,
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
    if let Some(event) = event {
        window.sendEvent(&event);
    }
}
