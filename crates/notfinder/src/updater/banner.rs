//! The slim update banner under the title strip (docs/specs/28-updater.md
//! "Update banner"). The workspace layout shows it with
//! `.children(crate::updater::banner::render(cx))`.

use gpui::{div, prelude::*, px, AnyElement, App, MouseButton, SharedString};

use super::{version, Banner};
use crate::theme::ActiveTheme;

fn button(id: &'static str, label: &'static str, cx: &App) -> gpui::Stateful<gpui::Div> {
    let theme = cx.theme();
    div()
        .id(id)
        .px(px(10.))
        .py(px(2.))
        .rounded(px(5.))
        .bg(theme.on_accent.opacity(0.2))
        .hover(|s| s.bg(gpui::white().opacity(0.3)))
        .cursor_pointer()
        .child(label)
}

fn close(id: &'static str) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .px(px(6.))
        .rounded(px(4.))
        .hover(|s| s.bg(gpui::white().opacity(0.25)))
        .cursor_pointer()
        .child("✕")
}

/// The banner for the current state, or nothing.
pub fn render(cx: &App) -> Option<AnyElement> {
    let banner = cx.try_global::<super::UpdaterGlobal>()?.banner.clone();
    let theme = cx.theme();
    let bar = div()
        .id("update-banner")
        .flex_none()
        .w_full()
        .h(px(28.))
        .px(px(12.))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.))
        .bg(theme.accent)
        .text_color(theme.on_accent)
        .text_size(px(12.));
    let text = |glyph: &str, message: String| {
        div()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .whitespace_nowrap()
            .child(SharedString::from(format!("{glyph}  {message}")))
    };
    let element = match banner {
        Banner::Hidden => return None,
        Banner::Available(release) => {
            let label = if super::can_self_update(cx) {
                "Update"
            } else {
                "Download manually"
            };
            bar.child(text(
                "↑",
                format!(
                    "NotFinder {} is available (you have v{}).",
                    release.tag,
                    version::CURRENT
                ),
            ))
            .child(
                button("update-banner-install", label, cx)
                    .on_mouse_down(MouseButton::Left, |_, _, cx| super::install(cx)),
            )
            .child(
                close("update-banner-dismiss")
                    .on_mouse_down(MouseButton::Left, |_, _, cx| super::dismiss(cx)),
            )
        }
        Banner::Downloading(release) => bar.child(text(
            "↓",
            format!(
                "Downloading NotFinder {}… the app will relaunch itself.",
                release.tag
            ),
        )),
        Banner::Failed { reason, url } => bar
            .child(text("⚠", format!("Update failed: {reason}.")))
            .child(
                button("update-banner-manual", "Download manually", cx)
                    .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                        super::download_manually(&url, cx)
                    }),
            )
            .child(
                close("update-banner-close")
                    .on_mouse_down(MouseButton::Left, |_, _, cx| super::hide_banner(cx)),
            ),
    };
    Some(element.into_any_element())
}
