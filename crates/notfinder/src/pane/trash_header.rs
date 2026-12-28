//! The bar above the Trash (spec 40 F33): how much it holds and Empty
//! Trash…. Not shown when the Trash is empty or can't be read.

use gpui::{div, prelude::*, px, App, IntoElement, ParentElement, Styled};
use nf_i18n::{tf, tr};

use super::tab::Tab;
use crate::actions::file_ops::EmptyTrash;
use crate::theme::ActiveTheme;
use crate::ui::tooltip;

pub(super) fn render(tab: &Tab, cx: &App) -> Option<impl IntoElement> {
    let summary = tab.listing()?.read(cx).trash_summary()?;
    let theme = cx.theme();
    let hover = theme.hover;
    let tip = match crate::keymap::display_binding("file.empty_trash", cx) {
        Some(keys) => tf!("Delete everything in the Trash ({keys})"),
        None => tr("Delete everything in the Trash").to_string(),
    };
    let empty = div()
        .id("trash-empty")
        .flex_none()
        .px(px(10.))
        .h(px(22.))
        .flex()
        .items_center()
        .rounded(px(6.))
        .border_1()
        .border_color(theme.border_strong)
        .text_color(theme.error)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .child(tr("Empty Trash…"))
        .tooltip(tooltip(tip))
        .on_click(|_, window, cx| window.dispatch_action(Box::new(EmptyTrash), cx));
    Some(
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(12.))
            .py(px(6.))
            .border_b_1()
            .border_color(theme.border)
            .text_size(px(12.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(theme.text_muted)
                    .child(summary),
            )
            .child(empty),
    )
}
