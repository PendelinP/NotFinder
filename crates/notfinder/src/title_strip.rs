//! The 34 px strip at the top of the window behind the traffic lights
//! (spec 10 "Custom titlebar strip"). It is empty; dragging it moves the
//! window (handled by macOS) and double-clicking performs the system's
//! titlebar action.

use gpui::{div, prelude::*, px, App, IntoElement, ParentElement, Pixels, Styled, Window};

use crate::theme::ActiveTheme;

pub const HEIGHT: Pixels = px(34.);

pub fn render(_window: &mut Window, cx: &App) -> impl IntoElement {
    div()
        .id("title-strip")
        .flex_none()
        .h(HEIGHT)
        .w_full()
        .bg(cx.theme().title_strip)
        .on_click(|event, window, _| {
            if event.click_count() == 2 {
                window.titlebar_double_click();
            }
        })
        .child(div())
}
