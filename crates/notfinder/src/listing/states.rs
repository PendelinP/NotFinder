//! Empty, loading and error states of a listing (spec 12, 00-decisions #14).

use std::path::Path;

use gpui::{
    div, prelude::*, px, AnyElement, FontWeight, IntoElement, ParentElement, SharedString, Styled,
};
use nf_core::privacy::{privacy_area, PrivacyArea};
use nf_core::ListError;
use nf_i18n::{tf, tr};

use crate::theme::Colors;

/// Centered state shown instead of rows when a folder can't be read.
/// `path` is the folder's local path, if it has one: a folder blocked by a
/// macOS privacy protection gets precise instructions and a button that
/// opens the right pane of System Settings.
pub(super) fn error_view(
    error: &ListError,
    folder: &str,
    path: Option<&Path>,
    theme: &Colors,
) -> AnyElement {
    let glyph = match error {
        ListError::PermissionDenied | ListError::BlockedByPrivacy => "🔒",
        _ => "⚠",
    };
    let privacy = match (error, path) {
        (ListError::BlockedByPrivacy, Some(path)) => {
            std::env::home_dir().map(|home| privacy_area(path, &home))
        }
        _ => None,
    };
    let message: SharedString = match privacy {
        Some(area) => privacy_message(folder, area, running_from_bundle()).into(),
        None => error.message(folder).into(),
    };
    div()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .px(px(32.))
        .child(
            div()
                .text_size(px(28.))
                .text_color(theme.text_dim)
                .child(glyph),
        )
        .child(
            div()
                .text_size(px(15.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.text)
                .child(error.title()),
        )
        .child(
            div()
                .max_w(px(460.))
                .text_size(px(13.))
                .text_center()
                .text_color(theme.text_muted)
                .child(message),
        )
        .when_some(privacy, |d, area| {
            d.child(
                div()
                    .mt(px(8.))
                    .flex()
                    .flex_row()
                    .gap(px(8.))
                    .child(
                        button(
                            "privacy-open-settings",
                            tr("Open Privacy Settings"),
                            true,
                            theme,
                        )
                        .on_click(move |_, _, cx| cx.open_url(area.settings_url())),
                    )
                    .child(
                        button("privacy-try-again", tr("Try Again"), false, theme).on_click(
                            |_, window, cx| {
                                window.dispatch_action(
                                    Box::new(crate::actions::navigation::Refresh),
                                    cx,
                                )
                            },
                        ),
                    ),
            )
        })
        .into_any_element()
}

/// The explanation for a folder that a privacy protection blocks.
fn privacy_message(folder: &str, area: PrivacyArea, bundled: bool) -> String {
    let mut text = tf!(
        "macOS keeps NotFinder out of “{folder}” until you allow it. To see it, {}, \
         then try again.",
        area.instruction("NotFinder")
    );
    if area == PrivacyArea::FullDiskAccess {
        text.push_str(tr(
            " macOS may ask you to reopen NotFinder after the change.",
        ));
    }
    if !bundled {
        text.push_str(tr(
            " This copy runs outside NotFinder.app, so macOS asks on behalf of the app \
             that started it (for example your terminal): allow that app instead, or \
             run the bundled NotFinder.app.",
        ));
    }
    text
}

/// Whether this process runs from inside an app bundle. Development builds
/// started from a terminal don't, and macOS then applies the terminal's
/// privacy permissions.
fn running_from_bundle() -> bool {
    std::env::current_exe()
        .map(|exe| exe.to_string_lossy().contains(".app/Contents/MacOS/"))
        .unwrap_or(true)
}

fn button(
    id: &'static str,
    label: &'static str,
    primary: bool,
    theme: &Colors,
) -> gpui::Stateful<gpui::Div> {
    let hover = theme.hover;
    div()
        .id(id)
        .px(px(12.))
        .py(px(5.))
        .rounded(px(6.))
        .text_size(px(13.))
        .cursor_pointer()
        .when(primary, |d| d.bg(theme.accent).text_color(gpui::white()))
        .when(!primary, |d| {
            d.border_1()
                .border_color(theme.border_strong)
                .text_color(theme.text)
                .hover(move |s| s.bg(hover))
        })
        .child(label)
}

/// A dim hint centered over the list ("Folder is empty", "Loading…").
pub(super) fn hint(text: &'static str, theme: &Colors) -> AnyElement {
    div()
        .absolute()
        .inset_0()
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(13.))
        .text_color(theme.text_dim)
        .child(text)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn privacy_messages_name_the_switch() {
        let desktop = PrivacyArea::FilesAndFolders("Desktop Folder");
        let text = privacy_message("Desktop", desktop, true);
        assert!(text.contains("out of “Desktop”"), "{text}");
        assert!(text.contains("“Desktop Folder” for NotFinder"), "{text}");
        assert!(!text.contains("terminal"), "{text}");
        assert!(privacy_message("Desktop", desktop, false).contains("terminal"));
        assert!(privacy_message("Mail", PrivacyArea::FullDiskAccess, true).contains("reopen"));
    }
}
