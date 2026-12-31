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
                message(available(&release.tag, version::CURRENT)),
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

/// The offer's message, a sentence per line. Without brackets: GPUI may break
/// a line in front of a closing one, which then stands alone on the next.
fn available(tag: &str, current: &str) -> String {
    tf!("NotFinder {} is available.\nYou have v{}.", tag, current)
}

#[cfg(test)]
mod tests {
    use nf_i18n::{with_language, Language};

    use super::*;

    /// The characters GPUI may move to the next line although no space is in
    /// front of them: all but letters, digits and those its
    /// `LineWrapper::is_word_char` lists.
    fn loose_characters(text: &str) -> Vec<char> {
        let sticks = |c: char| c.is_alphanumeric() || "-_.'$%@#^~,=:".contains(c);
        text.chars()
            .zip(text.chars().skip(1))
            .filter(|(before, c)| !before.is_whitespace() && !c.is_whitespace() && !sticks(*c))
            .map(|(_, c)| c)
            .collect()
    }

    #[test]
    fn no_character_of_the_offer_ends_up_alone_on_a_line() {
        for language in [Language::ENGLISH, Language::GERMAN] {
            for (tag, current) in [
                ("v0.1.33", "0.1.32"),
                ("v0.2.0", "0.1.9"),
                ("v1.10.12", "1.9.0"),
            ] {
                let text = with_language(language, || available(tag, current));
                assert!(loose_characters(&text).is_empty(), "{text}");
            }
        }
    }
}
