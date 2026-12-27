//! Column view: cascading (Miller) columns (spec 12 "Column view"), 230 px
//! each until resized (spec 40 F35, `column_resize.rs`). Column 0 is the
//! tab's folder; each further column lists the folder selected in the one
//! before it. Clicking a folder opens its column, double-clicking it makes
//! it the tab's folder; double-clicking a file opens it. The row of columns
//! scrolls sideways when wider than the pane.

use std::ops::Range;

use gpui::{
    div, img, prelude::*, px, uniform_list, AnyElement, ClickEvent, Context, MouseButton,
    SharedString, UniformListScrollHandle, Window,
};

use super::column_state::ColumnLoad;
use super::column_widths::name_room;
use super::drag_drop::ItemRef;
use super::list_view::{row_height, text_size};
use super::{states, Listing, ListingEvent, LoadState};
use crate::theme::{ActiveTheme, Colors};

const ICON_SIZE: f32 = 16.0;

pub(super) fn render(
    this: &mut Listing,
    window: &mut Window,
    cx: &mut Context<Listing>,
) -> AnyElement {
    let theme = cx.theme().clone();
    if let LoadState::Failed(error) = &this.state {
        let folder = this.location.title(&crate::sidebar::boot_volume_name(cx));
        return states::error_view(error, &folder, this.protected_folder().as_deref(), &theme);
    }
    this.validate_columns(cx);
    let count = 1 + this.views.columns.list.len();
    let widths = this.lay_out_columns(count, window, cx);
    let columns: Vec<AnyElement> = widths
        .iter()
        .enumerate()
        .map(|(col, &width)| render_column(this, col, width, &theme, window, cx))
        .collect();
    // The preview column (column_preview.rs).
    let preview = this.render_column_preview(cx);

    let mut strip = div()
        .id("column-strip")
        .size_full()
        .flex()
        .flex_row()
        .overflow_x_scroll()
        .track_scroll(&this.views.columns.hscroll)
        .bg(theme.background)
        .children(columns)
        .children(preview);
    // A vertical gesture scrolls a column, never the row of columns.
    strip.style().restrict_scroll_to_axis = Some(true);
    // The column edges' grab zones sit above the columns (column_resize.rs);
    // clipped so none reaches into the other pane of a split.
    let edges = super::column_resize::edges(this, &theme, cx);
    let body = div()
        .id("column-body")
        .relative()
        .size_full()
        .overflow_hidden()
        .child(strip)
        .children(edges);
    // File drags and drops, the rename pill (drag_drop.rs, rename.rs).
    this.file_drop_body(body, cx)
        .children(this.rename_pill(cx))
        .into_any_element()
}

fn render_column(
    this: &mut Listing,
    col: usize,
    width: f32,
    theme: &Colors,
    window: &Window,
    cx: &mut Context<Listing>,
) -> AnyElement {
    let len = this.column_len(col);
    let (scroll, message) = match col {
        0 => (this.scroll.clone(), None),
        _ => {
            let column = &this.views.columns.list[col - 1];
            let message = match &column.state {
                ColumnLoad::Failed(error) => Some(error.title()),
                _ => None,
            };
            (column.scroll.clone(), message)
        }
    };
    let mut rows = uniform_list(
        ("column", col),
        super::toast_room::row_count(len, row_height(cx), window, cx),
        cx.processor(move |this: &mut Listing, range: Range<usize>, window, cx| {
            let height = row_height(cx);
            super::toast_room::rows(range, len, height, |range| {
                this.render_column_rows(col, range, window, cx)
            })
        }),
    )
    .track_scroll(scroll.clone())
    .size_full();
    // Sideways gestures scroll the row of columns, not this column.
    rows.style().restrict_scroll_to_axis = Some(true);

    let column = div()
        .id(("column-box", col))
        .relative()
        .flex_none()
        .w(px(width))
        .h_full()
        .py(px(4.))
        .border_r_1()
        .border_color(theme.border)
        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
            // Empty space: the column takes the keyboard focus.
            window.focus(&this.focus_handle);
            if this.views.columns.focus != col {
                this.views.columns.focus = col;
                cx.notify();
            }
        }))
        // Right-click on empty space: the background menu of this column's
        // folder (new items and pastes go there).
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                this.views.columns.focus = col;
                this.on_secondary_mouse_down(None, event, window, cx);
            }),
        )
        .child(rows)
        .children(message.map(|text| {
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(12.))
                .text_color(theme.text_dim)
                .child(text)
        }))
        .children(scroll_indicator(&scroll, theme));
    // Drops on a column's empty space land in its folder.
    this.file_drop_column(col, column, cx).into_any_element()
}

/// A slim, non-interactive scroll indicator.
fn scroll_indicator(scroll: &UniformListScrollHandle, theme: &Colors) -> Option<AnyElement> {
    let (offset, max, viewport) = {
        let state = scroll.0.borrow();
        let handle = &state.base_handle;
        (
            f32::from(-handle.offset().y),
            f32::from(handle.max_offset().height),
            f32::from(handle.bounds().size.height),
        )
    };
    if max <= 0.0 || viewport <= 0.0 {
        return None;
    }
    let thumb = (viewport * viewport / (viewport + max)).clamp(20.0_f32.min(viewport), viewport);
    let top = 4.0 + (offset / max).clamp(0.0, 1.0) * (viewport - thumb);
    Some(
        div()
            .absolute()
            .right(px(2.))
            .top(px(top))
            .w(px(3.))
            .h(px(thumb))
            .rounded_full()
            .bg(theme.scrollbar_thumb)
            .into_any_element(),
    )
}

impl Listing {
    fn render_column_rows(
        &mut self,
        col: usize,
        range: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let theme = cx.theme().clone();
        let is_local = self.shows_local_items();
        let listing_focused = self.focus_handle.contains_focused(window, cx);
        let column_focused = listing_focused && self.views.columns.focus == col;
        range
            .map(|ix| self.render_column_row(col, ix, is_local, column_focused, &theme, window, cx))
            .collect()
    }

    #[allow(clippy::too_many_arguments)]
    fn render_column_row(
        &mut self,
        col: usize,
        ix: usize,
        is_local: bool,
        column_focused: bool,
        theme: &Colors,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let selected = self
            .column_selection(col)
            .is_some_and(|s| s.is_selected(ix));
        let Some(entry) = self.column_entry(col, ix) else {
            return div().h(row_height(cx)).into_any_element();
        };
        let icon = crate::icons::entry_icon(entry, is_local, cx);
        let badge = super::views::cloud_badge(entry, is_local, 11.0, theme, cx);
        let Some(entry) = self.column_entry(col, ix) else {
            return div().h(row_height(cx)).into_any_element();
        };
        let is_folder = entry.is_navigable_dir();
        let text_override = selected.then_some(theme.row_selected_text).flatten();
        let name_color = super::views::name_color(entry, selected, theme);
        // Padding, icon, gaps and the folder chevron; long names lose their
        // middle (spec 40 F35).
        let room = name_room(self.column_width(col), is_folder) - super::tag_dots::room(entry);
        let text = text_size(cx);
        let name: SharedString = super::name_fit::fit_name(entry.name.clone(), room, text, window);
        let dots = super::tag_dots::render(entry, selected, theme.background, theme);
        let hidden = entry.is_hidden;
        // The selected path in columns without the focus is dimmer.
        let selected_bg = if column_focused {
            theme.row_selected
        } else {
            theme.row_selected.opacity(0.55)
        };
        let hover = theme.row_hover;
        let icon_slot = div()
            .flex_none()
            .size(px(ICON_SIZE))
            .flex()
            .items_center()
            .justify_center();
        let icon_slot = match icon {
            Some(image) => icon_slot.child(
                div()
                    .relative()
                    .size(px(ICON_SIZE))
                    .child(img(image).size(px(ICON_SIZE)))
                    .children(badge),
            ),
            None => icon_slot,
        };
        let item = ItemRef { col, ix };
        // Inline rename replaces the name (spec 12 "Inline rename").
        let label = match self.rename_field_at(item, cx) {
            Some(field) => field,
            None => div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(super::tag_dots::GAP))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_color(name_color)
                        .child(name),
                )
                .children(dots)
                .into_any_element(),
        };
        let row = div()
            .h(row_height(cx))
            .w_full()
            .px(px(8.))
            .flex()
            .flex_row()
            .items_center()
            .gap(px(8.))
            .text_size(px(text))
            .when(selected, |d| d.bg(selected_bg))
            .when(!selected, |d| d.hover(move |s| s.bg(hover)))
            .when(hidden, |d| d.opacity(0.6))
            .child(icon_slot)
            .child(label);
        // The row drags and, for folders, takes drops (drag_drop.rs).
        self.file_drag_column_cell(item, row, cx)
            .id(("column-row", ix))
            .active(|s| s.bg(theme.pressed))
            .when(is_folder, |d| {
                d.child(
                    div()
                        .flex_none()
                        .text_color(text_override.unwrap_or(theme.text_dim))
                        .child("›"),
                )
            })
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                this.on_column_click(col, ix, event, window, cx)
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    window.focus(&this.focus_handle);
                    this.views.columns.focus = col;
                    if let Some(selection) = this.column_selection_mut(col) {
                        if !selection.is_selected(ix) {
                            selection.click(ix);
                        }
                    }
                    cx.emit(ListingEvent::ContextMenu {
                        position: event.position,
                        item: Some(ix),
                    });
                    this.selection_changed(cx);
                }),
            )
            .into_any_element()
    }

    /// A click on the item `ix` of column `col` (spec 12 "Column view").
    fn on_column_click(
        &mut self,
        col: usize,
        ix: usize,
        event: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.stop_propagation();
        window.focus(&self.focus_handle);
        if self.suppress_click_after_drag() {
            return;
        }
        let Some(entry) = self.column_entry(col, ix).cloned() else {
            return;
        };
        let mods = event.modifiers();
        self.views.columns.focus = col;
        if event.click_count() >= 2 && !mods.platform && !mods.shift {
            // A folder becomes the tab's folder; a file opens.
            if entry.is_navigable_dir() {
                if let Some(location) = self.location_of(&entry) {
                    cx.emit(ListingEvent::Navigate {
                        location,
                        reveal: None,
                    });
                }
            } else {
                self.open_entry(entry, cx);
            }
            return;
        }
        let Some(selection) = self.column_selection_mut(col) else {
            return;
        };
        if mods.platform {
            // Toggle without opening or closing columns.
            selection.toggle(ix);
        } else if mods.shift {
            selection.extend_to(ix);
            self.close_columns_after(col);
        } else {
            selection.click(ix);
            self.open_column_for_focus(col, cx);
        }
        self.selection_changed(cx);
    }
}
