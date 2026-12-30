//! The update toast (docs/specs/28-updater.md "Update toast"): the topmost
//! card of the toast column (`crate::toasts`), drawn from the updater's
//! state.

use gpui::{prelude::*, AnyElement, App, MouseButton, SharedString};
use nf_i18n::{tf, tr};

use super::{version, UpdateToast};
use crate::theme::ActiveTheme;
use crate::toasts::card;

/// The update toast for the current state, or nothing.
pub fn render(cx: &App) -> Option<AnyElement> {
    let state = cx.try_global::<super::UpdaterGlobal>()?.toast.clone();
    let theme = cx.theme();
    let body = card::card("update-toast", theme);
    let message = |text: String| SharedString::from(text);
    let element = match state {
        UpdateToast::Hidden => return None,
        UpdateToast::Available(release) => {
            let label = if super::can_self_update(cx) {
                tr("Update")
            } else {
                tr("Download manually")
            };
            let close = card::close("update-toast-dismiss", theme)
                .on_mouse_down(MouseButton::Left, |_, _, cx| super::dismiss(cx));
            body.child(card::row(
                "↑",
                theme.accent,
                message(tf!(
                    "NotFinder {} is available (you have v{}).",
                    release.tag,
                    version::CURRENT
                )),
                Some(card::NOTICE_LINES),
                Some(close.into_any_element()),
            ))
            .child(
                card::actions()
                    .child(
                        card::quiet_action("update-toast-later", tr("Later"), theme)
                            .on_mouse_down(MouseButton::Left, |_, _, cx| super::hide_toast(cx)),
                    )
                    .child(
                        card::action("update-toast-install", label, theme)
                            .on_mouse_down(MouseButton::Left, |_, _, cx| super::install(cx)),
                    ),
            )
        }
        UpdateToast::Downloading(release) => body.child(card::row(
            "↓",
            theme.accent,
            message(tf!(
                "Downloading NotFinder {}… the app will relaunch itself.",
                release.tag
            )),
            Some(card::NOTICE_LINES),
            None,
        )),
        UpdateToast::Failed { reason, url } => {
            let close = card::close("update-toast-close", theme)
                .on_mouse_down(MouseButton::Left, |_, _, cx| super::hide_toast(cx));
            body.child(card::row(
                "⚠",
                theme.error,
                message(tf!("Update failed: {reason}.")),
                Some(card::ERROR_LINES),
                Some(close.into_any_element()),
            ))
            .child(
                card::actions().child(
                    card::action("update-toast-manual", tr("Download manually"), theme)
                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                            super::download_manually(&url, cx)
                        }),
                ),
            )
        }
    };
    Some(card::animate(element, "update-toast-anim", false))
}
