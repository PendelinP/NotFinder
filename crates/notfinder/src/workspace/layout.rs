//! Rendering the workspace (spec 10 "Region layout"): title strip, banners,
//! main row (sidebar | canvas | right panel), status bar, overlay layer.

use gpui::{div, prelude::*, px, Context, IntoElement, Render, Window};

use super::Workspace;
use crate::theme::ActiveTheme;

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();

        let canvas = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_row()
            .children(self.panes.iter().enumerate().map(|(i, pane)| {
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .when(i > 0, |d| d.border_l_1().border_color(theme.border_strong))
                    .child(pane.clone())
            }));

        let right_panel = self.right_panel.clone().map(|panel| {
            div()
                .flex_none()
                .h_full()
                .bg(theme.sidebar)
                .border_l_1()
                .border_color(theme.border)
                .child(panel)
        });

        let main_row = div()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_row()
            .child(self.sidebar.clone())
            .child(canvas)
            .children(right_panel);

        let root = div()
            .id("workspace")
            .key_context("Workspace")
            .track_focus(&self.focus_handle)
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.background)
            .text_color(theme.text)
            .text_size(px(13.))
            .child(crate::title_strip::render(window, cx))
            .children(crate::updater::banner::render(cx))
            .child(self.notices.clone())
            .child(main_row)
            .child(self.status_bar.clone())
            .children(self.render_overlay(cx));
        super::actions::register(root, cx)
    }
}
