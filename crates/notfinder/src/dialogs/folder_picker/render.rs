//! The folder picker's layout: places left, the current folder's
//! subfolders (and wanted files) right, Cancel / Choose below.

use gpui::{
    div, img, prelude::*, px, AnyElement, ClickEvent, Context, Div, IntoElement, Render,
    SharedString, Window,
};

use super::folders::Place;
use super::{FolderPicker, Pick};
use crate::dialogs::common::{button, button_row, card, note, title, ButtonKind};
use crate::theme::{ActiveTheme, Colors};
use crate::ui::glyphs::{glyph, Glyph};

const WIDTH: f32 = 680.0;
const LIST_H: f32 = 320.0;
const PLACES_W: f32 = 180.0;

impl Render for FolderPicker {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        div()
            .id("folder-picker")
            .key_context("FolderPicker")
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(|this, event, window, cx| this.key_down(event, window, cx)))
            .child(
                card(WIDTH, cx)
                    .child(title(self.title))
                    .child(
                        div()
                            .flex()
                            .h(px(LIST_H))
                            .rounded(px(6.))
                            .border_1()
                            .border_color(theme.border_strong)
                            .bg(theme.background)
                            .overflow_hidden()
                            .child(self.places(&theme, cx))
                            .child(self.folder_list(&theme, cx)),
                    )
                    .child(
                        button_row()
                            .items_center()
                            .child(div().flex_1().child(note(self.hint(), cx)))
                            .child(
                                button("picker-cancel", "Cancel", ButtonKind::Normal, true, cx)
                                    .on_click(
                                        cx.listener(|_, _, _, cx| cx.emit(gpui::DismissEvent)),
                                    ),
                            )
                            .child(
                                button(
                                    "picker-choose",
                                    "Choose",
                                    ButtonKind::Primary,
                                    self.choice().is_some(),
                                    cx,
                                )
                                .on_click(
                                    cx.listener(|this, _, window, cx| this.choose(window, cx)),
                                ),
                            ),
                    ),
            )
    }
}

impl FolderPicker {
    fn places(&self, theme: &Colors, cx: &mut Context<Self>) -> Div {
        let mut column = div()
            .id("picker-places")
            .flex_none()
            .w(px(PLACES_W))
            .h_full()
            .overflow_y_scroll()
            .py(px(6.))
            .bg(theme.sidebar)
            .border_r_1()
            .border_color(theme.border);
        let mut n = 0;
        for (heading, places) in &self.sections {
            if places.is_empty() {
                continue;
            }
            column = column.child(
                div()
                    .px(px(10.))
                    .pt(px(6.))
                    .pb(px(2.))
                    .text_size(px(11.))
                    .text_color(theme.text_dim)
                    .child(heading.to_uppercase()),
            );
            for place in places {
                column = column.child(self.place_row(n, place, theme, cx));
                n += 1;
            }
        }
        div().flex_none().h_full().child(column)
    }

    fn place_row(
        &self,
        n: usize,
        place: &Place,
        theme: &Colors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let current = place.path == self.current;
        let hover = theme.hover;
        let path = place.path.clone();
        let icon = crate::icons::path_icon(&place.path, cx);
        div()
            .id(("picker-place", n))
            .mx(px(4.))
            .px(px(6.))
            .h(px(24.))
            .flex()
            .items_center()
            .gap(px(6.))
            .rounded(px(5.))
            .text_size(px(13.))
            .text_color(theme.sidebar_text)
            .cursor_pointer()
            .when(current, |d| d.bg(theme.accent_tint))
            .hover(move |s| s.bg(hover))
            .when_some(icon, |d, icon| d.child(img(icon).size(px(16.)).flex_none()))
            .child(div().truncate().child(place.label.clone()))
            .on_click(cx.listener(move |this, _, _, cx| this.open(path.clone(), cx)))
            .into_any_element()
    }

    fn folder_list(&self, theme: &Colors, cx: &mut Context<Self>) -> Div {
        let home = nf_core::places::home_dir();
        let shown = nf_core::places::abbreviate_home(&self.current, &home);
        let at_root = self.current.parent().is_none();
        let hover = theme.hover;
        let up = div()
            .id("picker-up")
            .flex_none()
            .size(px(22.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(5.))
            .when(at_root, |d| d.opacity(0.35))
            .when(!at_root, |d| d.cursor_pointer().hover(move |s| s.bg(hover)))
            .child(glyph(Glyph::ArrowUp, 14., theme.text_muted))
            .on_click(cx.listener(|this, _, _, cx| this.open_parent(cx)));
        let header = div()
            .flex_none()
            .h(px(32.))
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(6.))
            .border_b_1()
            .border_color(theme.border)
            .child(up)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(12.))
                    .text_color(theme.text_muted)
                    .child(shown),
            );
        let body: AnyElement = if self.items.is_empty() {
            let message = match (self.loading, self.pick) {
                (true, _) => "Reading…",
                (false, Pick::Folder) => "No folders here",
                (false, Pick::File(_)) => "Nothing to choose here",
            };
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .text_color(theme.text_dim)
                .child(message)
                .into_any_element()
        } else {
            let folder_icon = crate::icons::folder_icon(cx);
            let rows: Vec<_> = self
                .items
                .iter()
                .enumerate()
                .map(|(ix, item)| {
                    let icon = if item.is_dir {
                        folder_icon.clone()
                    } else {
                        crate::icons::name_icon(&item.name, cx)
                    };
                    self.item_row(ix, &item.name, icon, theme, cx)
                })
                .collect();
            div()
                .id("picker-folders")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .track_scroll(&self.scroll)
                .py(px(4.))
                .children(rows)
                .into_any_element()
        };
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(header)
            .child(body)
    }

    fn hint(&self) -> &'static str {
        match self.pick {
            Pick::Folder => "Double-click or → opens a folder, ← goes up",
            Pick::File(_) => "Double-click opens a folder or picks a file, ← goes up",
        }
    }

    fn item_row(
        &self,
        ix: usize,
        name: &str,
        icon: Option<std::sync::Arc<gpui::RenderImage>>,
        theme: &Colors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let selected = self.selected == Some(ix);
        let hover = theme.hover;
        div()
            .id(("picker-folder", ix))
            .mx(px(4.))
            .px(px(8.))
            .h(px(24.))
            .flex()
            .items_center()
            .gap(px(6.))
            .rounded(px(5.))
            .text_size(px(13.))
            .when(selected, |d| d.bg(theme.accent).text_color(theme.on_accent))
            .when(!selected, |d| {
                d.text_color(theme.text).hover(move |s| s.bg(hover))
            })
            .when_some(icon, |d, icon| d.child(img(icon).size(px(16.)).flex_none()))
            .child(div().truncate().child(SharedString::from(name.to_string())))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                if event.click_count() >= 2 {
                    this.selected = Some(ix);
                    this.activate(window, cx);
                } else {
                    this.select(ix, cx);
                }
            }))
            .into_any_element()
    }
}
