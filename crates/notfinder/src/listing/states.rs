//! Empty, loading and error states of a listing (spec 12, 00-decisions #14).

use gpui::{div, px, AnyElement, FontWeight, IntoElement, ParentElement, Styled};
use nf_core::ListError;

use crate::theme::Colors;

/// Centered state shown instead of rows when a folder can't be read.
pub(super) fn error_view(error: &ListError, folder: &str, theme: &Colors) -> AnyElement {
    let glyph = match error {
        ListError::PermissionDenied => "🔒",
        _ => "⚠",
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
                .max_w(px(440.))
                .text_size(px(13.))
                .text_center()
                .text_color(theme.text_muted)
                .child(error.message(folder)),
        )
        .into_any_element()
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
