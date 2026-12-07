//! List view: column header and virtualized 24 px rows (spec 12 "List
//! view"). Only visible rows are built, so huge folders scroll smoothly.

use std::ops::Range;

use gpui::{
    div, img, prelude::*, px, uniform_list, AnyElement, Context, Div, ElementId, FontWeight,
    MouseButton, Pixels, SharedString, Window,
};

use super::columns::{Column, LIST_COLUMNS, NAME_MIN_WIDTH};
use super::{states, Listing, LoadState};
use crate::theme::{ActiveTheme, Colors};

pub const ROW_HEIGHT: Pixels = px(24.);
const ROW_PADDING: Pixels = px(12.);
const ICON_SLOT: Pixels = px(18.);
const ICON_SIZE: Pixels = px(16.);
const NAME_GAP: Pixels = px(8.);

pub(super) fn render(
    this: &mut Listing,
    window: &mut Window,
    cx: &mut Context<Listing>,
) -> AnyElement {
    let theme = cx.theme().clone();
    if let LoadState::Failed(error) = &this.state {
        let folder = this.location.title(&crate::sidebar::boot_volume_name(cx));
        return states::error_view(error, &folder, &theme);
    }

    let row_offset = this.row_offset(cx);
    let row_count = this.order.len() + row_offset;
    let hint = match &this.state {
        LoadState::Loading { since } if since.elapsed().as_millis() >= 300 => Some("Loading…"),
        LoadState::Ready if this.order.is_empty() => Some(if this.entries.is_empty() {
            "Folder is empty"
        } else {
            "No visible items"
        }),
        _ => None,
    };

    let rows = uniform_list(
        "listing-rows",
        row_count,
        cx.processor(move |this: &mut Listing, range: Range<usize>, window, cx| {
            this.render_rows(range, window, cx)
        }),
    )
    .track_scroll(this.scroll.clone())
    .size_full();

    let body = div()
        .id("listing-body")
        .relative()
        .flex_1()
        .min_h_0()
        .w_full()
        .on_click(cx.listener(Listing::on_background_click))
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(|this, event, window, cx| {
                this.on_secondary_mouse_down(None, event, window, cx)
            }),
        )
        .child(rows)
        .children(hint.map(|text| states::hint(text, &theme)))
        .children(super::scrollbar::render(this, window, cx));
    // File drags and drops, the rename pill (drag_drop.rs, rename.rs).
    let body = this
        .file_drop_body(body, cx)
        .children(this.rename_pill(cx));

    div()
        .size_full()
        .flex()
        .flex_col()
        .bg(theme.background)
        .child(render_header(this, &theme, cx))
        .child(body)
        .into_any_element()
}

/// A cell box with the column's width rules; Name fills the rest.
fn cell(column: Column) -> Div {
    match column.widths() {
        None => div().flex_1().min_w(px(NAME_MIN_WIDTH)),
        Some((preferred, min)) => {
            let d = div()
                .w(px(preferred))
                .min_w(px(min))
                .flex_shrink()
                .pl(px(8.));
            if column.right_aligned() {
                d.flex().justify_end()
            } else {
                d
            }
        }
    }
}

fn render_header(this: &Listing, theme: &Colors, cx: &mut Context<Listing>) -> impl IntoElement {
    let sort = this.sort;
    div()
        .flex()
        .flex_row()
        .flex_none()
        .w_full()
        .px(ROW_PADDING)
        .py(px(4.))
        .border_b_1()
        .border_color(theme.border)
        .text_size(px(12.))
        .text_color(theme.header_text)
        .children(LIST_COLUMNS.iter().enumerate().map(|(i, &column)| {
            let active = sort.key == column.sort_key();
            let label: SharedString = if active {
                format!("{} {}", column.label(), sort.direction.arrow()).into()
            } else {
                column.label().into()
            };
            let hover_color = theme.header_text_active;
            let content = div()
                .id(("listing-header", i))
                .truncate()
                .cursor_pointer()
                .when(active, |d| d.text_color(theme.header_text_active))
                .hover(move |s| s.text_color(hover_color))
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    let sort = this.sort.clicked(column.sort_key());
                    this.set_sort(sort, cx);
                }));
            let cell = cell(column);
            // Line the Name label up with the names, past the icon.
            let cell = if column == Column::Name {
                cell.pl(ICON_SLOT + NAME_GAP)
            } else {
                cell
            };
            cell.child(content)
        }))
}

impl Listing {
    fn render_rows(
        &mut self,
        range: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let theme = cx.theme().clone();
        let row_offset = self.row_offset(cx);
        let is_local = matches!(self.location, crate::pane::TabLocation::Local(_));
        let focused = self.focus_handle.contains_focused(window, cx);
        range
            .map(|row| {
                if row < row_offset {
                    self.render_parent_row(row, &theme, cx)
                } else {
                    self.render_item_row(row, row - row_offset, is_local, focused, &theme, cx)
                }
            })
            .collect()
    }

    fn row_base(&self, id: impl Into<ElementId>, theme: &Colors) -> gpui::Stateful<Div> {
        div()
            .id(id)
            .h(ROW_HEIGHT)
            .w_full()
            .px(ROW_PADDING)
            .flex()
            .flex_row()
            .items_center()
            .text_size(px(13.))
            .active(|s| s.bg(theme.pressed))
    }

    fn render_parent_row(
        &mut self,
        row: usize,
        theme: &Colors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let icon = crate::icons::folder_icon(cx);
        let row_hover = theme.row_hover;
        self.row_base(("listing-parent", row), theme)
            .hover(move |s| s.bg(row_hover))
            .child(self.file_drop_parent_cell(name_cell(icon, "..".into(), theme.folder_name), cx))
            .child(
                cell(Column::Kind)
                    .text_color(theme.text_muted)
                    .child(div().truncate().child("Directory")),
            )
            .child(cell(Column::DateModified))
            .child(cell(Column::Size).text_color(theme.text_muted).child("--"))
            .on_click(cx.listener(Listing::on_parent_row_click))
            .into_any_element()
    }

    fn render_item_row(
        &mut self,
        row: usize,
        ix: usize,
        is_local: bool,
        listing_focused: bool,
        theme: &Colors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(entry) = self.entry(ix) else {
            return div().h(ROW_HEIGHT).into_any_element();
        };
        let selected = self.selection.is_selected(ix);
        let hidden = entry.is_hidden;
        let icon = crate::icons::entry_icon(entry, is_local, cx);
        let text_override = selected.then_some(theme.row_selected_text).flatten();
        let name_color = text_override.unwrap_or(if entry.is_navigable_dir() {
            theme.folder_name
        } else {
            theme.file_name
        });
        let muted = text_override.unwrap_or(theme.text_muted);
        let name: SharedString = entry.name.clone().into();
        let texts = [Column::Kind, Column::DateModified, Column::Size].map(|c| (c, c.text(entry)));
        let row_hover = theme.row_hover;
        let selected_bg = if listing_focused {
            theme.row_selected
        } else {
            theme.row_selected.opacity(0.7)
        };
        // Inline rename replaces the name; the name cell drags and takes drops.
        let name_cell = match self.rename_field(ix, cx) {
            Some(field) => name_cell_with(icon, field),
            None => name_cell(icon, name, name_color),
        };
        let name_cell = self.file_drag_name_cell(ix, name_cell, cx);
        let menu_target = self.is_menu_target(ix);

        self.row_base(("listing-row", row), theme)
            .when(selected, |d| d.bg(selected_bg))
            .when(hidden, |d| d.opacity(0.6))
            .when(!selected, |d| d.hover(move |s| s.bg(row_hover)))
            .when(menu_target && !selected, |d| d.bg(row_hover))
            .child(name_cell)
            .children(texts.into_iter().map(|(column, text)| {
                cell(column)
                    .text_color(muted)
                    .child(div().truncate().child(text))
            }))
            .on_click(
                cx.listener(move |this, event, window, cx| {
                    this.on_row_click(ix, event, window, cx)
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event, window, cx| {
                    this.on_secondary_mouse_down(Some(ix), event, window, cx)
                }),
            )
            .into_any_element()
    }
}

fn name_cell(
    icon: Option<std::sync::Arc<gpui::RenderImage>>,
    name: SharedString,
    color: gpui::Hsla,
) -> Div {
    let text = div()
        .flex_1()
        .min_w_0()
        .truncate()
        .text_color(color)
        .font_weight(FontWeight::NORMAL)
        .child(name);
    name_cell_with(icon, text.into_any_element())
}

/// The Name cell with any content after the icon (the rename field).
fn name_cell_with(icon: Option<std::sync::Arc<gpui::RenderImage>>, content: AnyElement) -> Div {
    let icon_slot = div()
        .flex_none()
        .w(ICON_SLOT)
        .flex()
        .items_center()
        .justify_center();
    let icon_slot = match icon {
        Some(image) => icon_slot.child(img(image).size(ICON_SIZE)),
        None => icon_slot,
    };
    cell(Column::Name)
        .flex()
        .flex_row()
        .items_center()
        .gap(NAME_GAP)
        .child(icon_slot)
        .child(content)
}
