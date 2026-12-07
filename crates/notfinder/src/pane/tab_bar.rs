//! The 30 px tab strip (spec 11 "Tab strip"): chips up to 180 px wide that
//! shrink to 80 px and then scroll, each with a close button, and a + button.

use gpui::{div, prelude::*, px, Context, IntoElement, MouseButton, ParentElement, Styled, Window};

use super::Pane;
use crate::theme::ActiveTheme;

pub(super) fn render(
    pane: &Pane,
    _window: &mut Window,
    cx: &mut Context<Pane>,
) -> impl IntoElement {
    let theme = cx.theme().clone();
    let boot = crate::sidebar::boot_volume_name(cx);
    let chips = pane.tabs().enumerate().map(|(index, tab)| {
        let title = tab.read(cx).location().title(&boot);
        let active = index == pane.active;
        let highlighted = active && pane.is_active_pane;
        let (bg, fg) = if highlighted {
            (Some(theme.tab_active), theme.tab_text_active)
        } else if active {
            (Some(theme.tab_active.opacity(0.5)), theme.tab_text_active)
        } else {
            (None, theme.tab_text)
        };
        let (hover, pressed, dim) = (theme.tab_hover, theme.pressed, theme.text_dim);
        let close_hover = theme.text;
        div()
            .id(("tab-chip", index))
            .flex_shrink()
            .min_w(px(80.))
            .max_w(px(180.))
            .w(px(180.))
            .h(px(24.))
            .px(px(8.))
            .gap(px(4.))
            .flex()
            .flex_row()
            .items_center()
            .rounded(px(6.))
            .text_size(px(12.))
            .text_color(fg)
            .cursor_pointer()
            .when_some(bg, |d, bg| d.bg(bg))
            .when(!highlighted, |d| {
                d.hover(move |s| s.bg(hover)).active(move |s| s.bg(pressed))
            })
            .child(div().flex_1().min_w_0().truncate().child(title))
            .child(
                div()
                    .id(("tab-close", index))
                    .flex_none()
                    .size(px(16.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(4.))
                    .text_color(dim)
                    .hover(move |s| s.bg(hover).text_color(close_hover))
                    .child("×")
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |pane, _, window, cx| {
                        cx.stop_propagation();
                        pane.close_tab(index, window, cx);
                    })),
            )
            .on_click(cx.listener(move |pane, _, window, cx| pane.activate(index, window, cx)))
    });

    let plus_hover = theme.hover;
    div()
        .id("tab-strip")
        .flex_none()
        .h(px(30.))
        .w_full()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(4.))
        .px(px(4.))
        .bg(theme.tab_bar)
        .border_b_1()
        .border_color(theme.border)
        .overflow_x_scroll()
        .children(chips)
        .child(
            div()
                .id("new-tab")
                .flex_none()
                .size(px(22.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(5.))
                .text_color(theme.text_muted)
                .cursor_pointer()
                .hover(move |s| s.bg(plus_hover))
                .child("+")
                .tooltip(crate::ui::tooltip("New Tab"))
                .on_click(cx.listener(|pane, _, window, cx| pane.new_tab(window, cx))),
        )
}
