//! A minimal About panel shown as a modal overlay. The Settings/About work
//! (spec 34) replaces its contents.

use gpui::{
    div, prelude::*, px, Context, DismissEvent, EventEmitter, FocusHandle, Focusable, FontWeight,
    IntoElement, KeyDownEvent, Render, Window,
};

use crate::theme::ActiveTheme;

pub struct AboutPanel {
    focus_handle: FocusHandle,
}

impl AboutPanel {
    pub fn new(cx: &mut Context<Self>) -> Self {
        AboutPanel {
            focus_handle: cx.focus_handle(),
        }
    }
}

impl EventEmitter<DismissEvent> for AboutPanel {}

impl Focusable for AboutPanel {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for AboutPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        div()
            .id("about-panel")
            .key_context("AboutPanel")
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(|_, event: &KeyDownEvent, _, cx| {
                if matches!(event.keystroke.key.as_str(), "escape" | "enter") {
                    cx.emit(DismissEvent);
                }
            }))
            .w(px(320.))
            .p(px(24.))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(8.))
            .rounded(px(12.))
            .bg(theme.surface)
            .border_1()
            .border_color(theme.border_strong)
            .shadow_lg()
            .child(
                div()
                    .text_size(px(20.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.text)
                    .child("NotFinder"),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(theme.text_muted)
                    .child(format!("Version {}", env!("CARGO_PKG_VERSION"))),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .text_center()
                    .text_color(theme.text_muted)
                    .child("A fast, GPU-rendered file manager for macOS."),
            )
            .child(
                div()
                    .id("about-ok")
                    .mt(px(8.))
                    .px(px(16.))
                    .py(px(4.))
                    .rounded(px(6.))
                    .bg(theme.accent)
                    .text_color(theme.on_accent)
                    .text_size(px(13.))
                    .cursor_pointer()
                    .child("OK")
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent))),
            )
    }
}
