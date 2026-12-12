//! Synthetic mouse clicks for the developer smoke test (`NF_SMOKE_KEYS`
//! steps `click:` and `dblclick:`): real AppKit events sent to the app's
//! own window, so they travel the same path as a trackpad click. No
//! permission is needed for events an app sends to itself. (Right clicks
//! can't be made this way: AppKit reports them as button 0.)

use std::ffi::c_void;

use objc2::rc::Retained;
use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSEventType, NSView};
use objc2_foundation::NSPoint;

/// Click the left button `clicks` times at `(x, y)` (points from the top
/// left of the view's window).
///
/// # Safety
/// `ns_view` must be a live `NSView` in a window, and this must run on the
/// main thread outside any GPUI update (the events are handled right away).
pub unsafe fn click(ns_view: *mut c_void, x: f64, y: f64, clicks: isize) {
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
    for count in 1..=clicks {
        for kind in [NSEventType::LeftMouseDown, NSEventType::LeftMouseUp] {
            let event: Option<Retained<NSEvent>> =
                NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
                    kind,
                    location,
                    NSEventModifierFlags::empty(),
                    0.0,
                    window.windowNumber(),
                    None,
                    0,
                    count,
                    1.0,
                );
            if let Some(event) = event {
                window.sendEvent(&event);
            }
        }
    }
}
