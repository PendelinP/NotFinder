//! Notice and error toasts from anywhere with an `App` (spec 14 "Toasts").
//!
//! [`show`] for a notice that hides after 6 s, [`show_sticky`] for one that
//! stays until replaced, [`show_error`] for an error toast that stays until
//! dismissed. One notice and one error exist at a time; a new one replaces
//! the old one in place. The toasts themselves live in `crate::toasts`.

use gpui::{App, SharedString};

/// A notice that hides itself after 6 s (paused while the pointer rests on
/// it).
pub fn show(cx: &mut App, message: impl Into<SharedString>) {
    let message = message.into();
    log::info!("notice: {message}");
    crate::toasts::with_toasts(cx, |t, cx| t.show_notice(message, false, cx));
}

/// A notice that stays until another notice replaces it.
pub fn show_sticky(cx: &mut App, message: impl Into<SharedString>) {
    let message = message.into();
    crate::toasts::with_toasts(cx, |t, cx| t.show_notice(message, true, cx));
}

/// Take down a sticky notice its owner is done with (it fades out, as on ✕).
pub fn clear(cx: &mut App) {
    crate::toasts::with_toasts(cx, |t, cx| t.close_notice(cx));
}

/// The error toast; stays until dismissed or replaced.
pub fn show_error(cx: &mut App, message: impl Into<SharedString>) {
    let message = message.into();
    log::warn!("error toast: {message}");
    crate::toasts::with_toasts(cx, |t, cx| t.show_error(message, cx));
}

/// Dismiss the error toast, as its ✕ does.
pub fn dismiss_error(cx: &mut App) {
    crate::toasts::with_toasts(cx, |t, cx| t.close_error(cx));
}
