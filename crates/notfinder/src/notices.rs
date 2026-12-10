//! Notice and error toasts from anywhere with an `App` (spec 14 "Toasts").
//!
//! [`show`] for a notice that hides after 6 s, [`show_sticky`] for one that
//! stays until replaced, [`show_error`] for an error toast that stays until
//! dismissed. One notice and one error exist at a time; a new one replaces
//! the old one in place. The toasts themselves live in `crate::toasts`.
//!
//! [`show_sticky`] and [`show_owned_error`] return a [`ToastId`]. The owner
//! passes it back to [`update_sticky`], [`clear`] and [`dismiss_error`],
//! which act only on that toast, never on one someone else has shown since.

use gpui::{App, SharedString};

pub use crate::toasts::ToastId;

/// A notice that hides itself after 6 s (paused while the pointer rests on
/// it).
pub fn show(cx: &mut App, message: impl Into<SharedString>) {
    let message = message.into();
    log::info!("notice: {message}");
    crate::toasts::with_toasts(cx, |t, cx| {
        t.show_notice(message, false, cx);
    });
}

/// A notice that stays until another notice replaces it or its owner
/// [`clear`]s it. `None` when there is no main window.
pub fn show_sticky(cx: &mut App, message: impl Into<SharedString>) -> Option<ToastId> {
    let message = message.into();
    crate::toasts::with_toasts(cx, |t, cx| t.show_notice(message, true, cx)).flatten()
}

/// New text for the sticky notice `id` (progress). Swapped in place; shown
/// again if another notice replaced it; ignored if the user closed it.
pub fn update_sticky(cx: &mut App, id: Option<ToastId>, message: impl Into<SharedString>) {
    let Some(id) = id else {
        return;
    };
    let message = message.into();
    crate::toasts::with_toasts(cx, |t, cx| t.update_sticky(id, message, cx));
}

/// Take down the sticky notice `id` once its owner is done with it (it
/// fades out, as on ✕). Does nothing if another notice has replaced it.
pub fn clear(cx: &mut App, id: Option<ToastId>) {
    let Some(id) = id else {
        return;
    };
    crate::toasts::with_toasts(cx, |t, cx| t.clear_sticky(id, cx));
}

/// The error toast; stays until dismissed or replaced.
pub fn show_error(cx: &mut App, message: impl Into<SharedString>) {
    show_owned_error(cx, message);
}

/// The error toast, for an owner that may take it down later with
/// [`dismiss_error`].
pub fn show_owned_error(cx: &mut App, message: impl Into<SharedString>) -> Option<ToastId> {
    let message = message.into();
    log::warn!("error toast: {message}");
    crate::toasts::with_toasts(cx, |t, cx| t.show_error(message, cx))
}

/// Dismiss error `id`, as its ✕ does, if it still shows.
pub fn dismiss_error(cx: &mut App, id: ToastId) {
    crate::toasts::with_toasts(cx, |t, cx| t.dismiss_error(id, cx));
}
