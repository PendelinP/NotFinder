//! The folder picker's layout: places left, the folder tree right,
//! Cancel / Choose below.

use std::path::PathBuf;

use gpui::{
    div, img, prelude::*, px, AnyElement, ClickEvent, Context, Div, IntoElement, Render,
    SharedString, Window,
};
use nf_i18n::tr;

use super::folders::Place;
use super::tree::{Note, Row, RowKind};
use super::{FolderPicker, Pick};
use crate::dialogs::common::{button, button_row, card, note, title, ButtonKind};
use crate::theme::{ActiveTheme, Colors};
use crate::ui::glyphs::{glyph, Glyph};
use crate::ui::text_input::{Cancel, Submit};

const WIDTH: f32 = 680.0;
const LIST_H: f32 = 320.0;
const PLACES_W: f32 = 180.0;
/// Indentation per tree level, as in the sidebar's tree (F01).
const INDENT: f32 = 16.0;
/// Width of the triangle slot, as in the sidebar.
const DISCLOSURE_W: f32 = 12.0;

impl Render for FolderPicker {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        div()
            .id("folder-picker")
            // As a text field, so the browser's keys (⌘↑, ⌘↓, Space) stay
            // out of the dialog; ↩ and Esc arrive as Submit and Cancel.
            .key_context("TextInput FolderPicker")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &Submit, window, cx| this.activate(window, cx)))
            .on_action(cx.listener(|_, _: &Cancel, _, cx| cx.emit(gpui::DismissEvent)))
            .on_key_down(cx.listener(|this, event, _, cx| this.key_down(event, cx)))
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
                            .child(self.tree_list(&theme, cx)),
                    )
                    .child(
                        button_row()
                            .items_center()
                            .child(div().flex_1().child(note(self.hint(), cx)))
                            .child(
                                button("picker-cancel", tr("Cancel"), ButtonKind::Normal, true, cx)
                                    .on_click(
                                        cx.listener(|_, _, _, cx| cx.emit(gpui::DismissEvent)),
                                    ),
                            )
                            .child(
                                button(
                                    "picker-choose",
                                    tr("Choose"),
                                    ButtonKind::Primary,
                                    self.tree.choice(self.pick).is_some(),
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
        for (_, heading, places) in &self.sections {
            if places.is_empty() {
                continue;
            }
            column = column.child(
                div()
                    .px(px(10.))
                    .pt(px(6.))
                    .pb(px(2.))
                    .text_size(px(11.))
                    .text_color(theme.sidebar_heading)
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
        let current = self.tree.selected.as_ref() == Some(&place.path);
        let hover = theme.sidebar_hover;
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
            .on_click(cx.listener(move |this, _, _, cx| this.reveal(path.clone(), true, cx)))
            .into_any_element()
    }

    fn tree_list(&self, theme: &Colors, cx: &mut Context<Self>) -> Div {
        let home = nf_core::places::home_dir();
        let shown_path = self.tree.selected.as_ref().unwrap_or(&self.tree.root);
        let shown = nf_core::places::abbreviate_home(shown_path, &home);
        let at_root = self.tree.root.parent().is_none();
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
            .on_click(cx.listener(|this, _, _, cx| this.go_up(cx)));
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
        let rows = self.tree.rows();
        let selected = self.tree.selected_index(&rows);
        let rows: Vec<AnyElement> = rows
            .into_iter()
            .enumerate()
            .map(|(ix, row)| self.tree_row(ix, row, selected == Some(ix), theme, cx))
            .collect();
        let body = div()
            .id("picker-folders")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .py(px(4.))
            .children(rows);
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
            Pick::Folder => tr("Click selects · double-click or → expands · Return chooses"),
            Pick::File(_) => tr("Double-click expands a folder or picks a file · ← collapses"),
        }
    }

    fn tree_row(
        &self,
        ix: usize,
        row: Row,
        selected: bool,
        theme: &Colors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let indent = px(4. + row.depth as f32 * INDENT);
        let base = div()
            .id(("picker-row", ix))
            .mx(px(4.))
            .pl(indent)
            .pr(px(8.))
            .h(px(24.))
            .flex()
            .items_center()
            .gap(px(4.))
            .rounded(px(5.))
            .text_size(px(13.));
        let (name, is_dir, icon, disclosure) = match row.kind {
            RowKind::Note(note) => {
                let text = match (note, self.pick) {
                    (Note::Reading, _) => tr("Reading…"),
                    (Note::Empty, Pick::Folder) => tr("No folders here"),
                    (Note::Empty, Pick::File(_)) => tr("Nothing to choose here"),
                };
                return base
                    .child(div().flex_none().w(px(DISCLOSURE_W)))
                    .text_color(theme.text_muted)
                    .child(text)
                    .into_any_element();
            }
            RowKind::Folder {
                name,
                expanded,
                has_items,
            } => {
                let disclosure = (has_items == Some(true)).then_some(expanded);
                let (name, icon) = if row.depth == 0 {
                    (self.root_label(cx), crate::icons::path_icon(&row.path, cx))
                } else {
                    (name, crate::icons::folder_icon(cx))
                };
                (name, true, icon, disclosure)
            }
            RowKind::File { name } => {
                let icon = crate::icons::name_icon(&name, cx);
                (name, false, icon, None)
            }
        };
        let hover = theme.hover;
        let path = row.path;
        base.when(selected, |d| d.bg(theme.accent).text_color(theme.on_accent))
            .when(!selected, |d| {
                d.text_color(theme.text).hover(move |s| s.bg(hover))
            })
            .child(self.disclosure(ix, disclosure, path.clone(), selected, theme, cx))
            .when_some(icon, |d, icon| d.child(img(icon).size(px(16.)).flex_none()))
            .child(div().pl(px(2.)).truncate().child(SharedString::from(name)))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                if event.click_count() >= 2 {
                    this.activate_row(path.clone(), is_dir, window, cx);
                } else {
                    this.select(path.clone(), cx);
                }
            }))
            .into_any_element()
    }

    /// The triangle slot: ▾ / ▸ when the folder lists anything (a click
    /// only expands or collapses), else an empty slot of the same width.
    fn disclosure(
        &self,
        ix: usize,
        expanded: Option<bool>,
        path: PathBuf,
        selected: bool,
        theme: &Colors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let slot = div()
            .flex_none()
            .w(px(DISCLOSURE_W))
            .flex()
            .justify_center()
            .text_size(px(10.));
        let Some(expanded) = expanded else {
            return slot.into_any_element();
        };
        let (color, hover) = if selected {
            (theme.on_accent, theme.on_accent)
        } else {
            (theme.text_dim, theme.text)
        };
        slot.id(("picker-disclosure", ix))
            .text_color(color)
            .hover(move |s| s.text_color(hover))
            .child(if expanded { "▾" } else { "▸" })
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.toggle(&path, cx);
            }))
            .into_any_element()
    }

    /// The root row's label: the startup disk's name for `/`, else the
    /// folder's name.
    fn root_label(&self, cx: &Context<Self>) -> String {
        match self.tree.root.file_name() {
            Some(name) => name.to_string_lossy().into_owned(),
            None => crate::sidebar::boot_volume_name(cx),
        }
    }
}
