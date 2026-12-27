//! Icon view: a virtualized grid of 108 px cells, each a 52 px icon above
//! the name (spec 12 "Icon view"). One `uniform_list` row holds one grid
//! row, so only visible rows are built. Clicks behave as in List view;
//! pressing empty space starts a marquee, right-clicking it opens the
//! background menu.

use std::ops::Range;

use gpui::{
    div, img, prelude::*, px, uniform_list, AnyElement, Context, MouseButton, SharedString, Window,
};
use nf_i18n::tr;

use super::{states, Listing, LoadState};
use crate::theme::{ActiveTheme, Colors};

pub const CELL_WIDTH: f32 = 108.0;
/// Side padding of each grid row.
pub const GRID_PADDING: f32 = 8.0;
const CELL_PADDING: f32 = 8.0;
const ICON_AREA: f32 = 56.0;
pub const ICON_SIZE: u32 = 52;
const LABEL_GAP: f32 = 4.0;
const LABEL_HEIGHT: f32 = 16.0;
pub const CELL_HEIGHT: f32 = CELL_PADDING + ICON_AREA + LABEL_GAP + LABEL_HEIGHT + CELL_PADDING;

/// Cells per grid row for a list `width` px wide (treated as at least
/// 240 px), at least one.
pub fn columns_for(width: f32) -> usize {
    let usable = width.max(240.0) - 2.0 * GRID_PADDING;
    ((usable / CELL_WIDTH).floor() as usize).max(1)
}

/// Grid rows needed for `len` items.
pub fn rows_for(len: usize, columns: usize) -> usize {
    len.div_ceil(columns.max(1))
}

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
    let columns = this.icon_columns();
    let rows = rows_for(this.order.len(), columns);
    let hint = match &this.state {
        LoadState::Loading { since } if since.elapsed().as_millis() >= 300 => Some(tr("Loading…")),
        LoadState::Ready if this.order.is_empty() => Some(if this.entries.is_empty() {
            this.empty_hint()
        } else {
            tr("No visible items")
        }),
        _ => None,
    };

    let mut grid = uniform_list(
        "icon-rows",
        super::toast_room::row_count(rows, px(CELL_HEIGHT), cx),
        cx.processor(move |this: &mut Listing, range: Range<usize>, window, cx| {
            super::toast_room::rows(range, rows, px(CELL_HEIGHT), |range| {
                this.render_icon_rows(range, columns, window, cx)
            })
        }),
    )
    .track_scroll(this.scroll.clone())
    .size_full();
    // Sideways swipes (back / forward gestures) don't scroll the grid.
    grid.style().restrict_scroll_to_axis = Some(true);

    let body = div()
        .id("icon-body")
        .relative()
        .flex_1()
        .min_h_0()
        .w_full()
        .overflow_hidden()
        .on_click(cx.listener(Listing::on_background_click))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(Listing::on_marquee_mouse_down),
        )
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(|this, event, window, cx| {
                this.on_secondary_mouse_down(None, event, window, cx)
            }),
        )
        .child(grid)
        .children(hint.map(|text| states::hint(text, &theme)))
        .children(super::marquee::render(this, window, cx))
        .children(super::scrollbar::render(this, window, cx));
    // File drags and drops, the rename pill (drag_drop.rs, rename.rs).
    let body = this.file_drop_body(body, cx).children(this.rename_pill(cx));

    div()
        .size_full()
        .flex()
        .flex_col()
        .bg(theme.background)
        .child(body)
        .into_any_element()
}

impl Listing {
    fn render_icon_rows(
        &mut self,
        range: Range<usize>,
        columns: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let theme = cx.theme().clone();
        let is_local = self.shows_local_items();
        let focused = self.focus_handle.contains_focused(window, cx);
        let len = self.order.len();
        range
            .map(|row| {
                let start = row * columns;
                let end = (start + columns).min(len);
                div()
                    .h(px(CELL_HEIGHT))
                    .w_full()
                    .px(px(GRID_PADDING))
                    .flex()
                    .flex_row()
                    .children(
                        (start..end).map(|ix| {
                            self.render_icon_cell(ix, is_local, focused, &theme, window, cx)
                        }),
                    )
                    .into_any_element()
            })
            .collect()
    }

    fn render_icon_cell(
        &mut self,
        ix: usize,
        is_local: bool,
        listing_focused: bool,
        theme: &Colors,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(entry) = self.entry(ix) else {
            return div().into_any_element();
        };
        let selected = self.selection.is_selected(ix);
        let hidden = entry.is_hidden;
        let icon = crate::icons::entry_icon_at(entry, is_local, ICON_SIZE, cx);
        let badge = super::views::cloud_badge(entry, is_local, 16.0, theme, cx);
        let Some(entry) = self.entry(ix) else {
            return div().into_any_element();
        };
        let name_color = super::views::name_color(entry, selected, theme);
        let name: SharedString = super::name_fit::fit_name(
            entry.name.clone(),
            CELL_WIDTH - 2.0 * CELL_PADDING - super::tag_dots::room(entry),
            12.0,
            window,
        );
        // Before the name, as in Finder: it is centred.
        let dots = super::tag_dots::render(entry, selected, theme.background, theme);
        let hover = theme.row_hover;
        let pressed = theme.pressed;
        let selected_bg = if listing_focused {
            theme.row_selected
        } else {
            theme.row_selected.opacity(0.7)
        };
        let icon_slot = div()
            .flex_none()
            .h(px(ICON_AREA))
            .w_full()
            .flex()
            .items_center()
            .justify_center();
        let icon_slot = match icon {
            Some(image) => icon_slot.child(
                div()
                    .relative()
                    .size(px(ICON_SIZE as f32))
                    .child(img(image).size(px(ICON_SIZE as f32)))
                    .children(badge),
            ),
            None => icon_slot,
        };
        // Inline rename replaces the label (spec 12 "Inline rename").
        let label = match self.rename_field(ix, cx) {
            Some(field) => div()
                .w_full()
                .h(px(LABEL_HEIGHT))
                .flex()
                .items_center()
                .text_size(px(12.))
                .child(field),
            None => div()
                .w_full()
                .h(px(LABEL_HEIGHT))
                .flex()
                .flex_row()
                .items_center()
                .justify_center()
                .gap(px(super::tag_dots::GAP))
                .text_size(px(12.))
                .text_color(name_color)
                .children(dots)
                .child(div().min_w_0().truncate().child(name)),
        };
        let menu_target = self.is_menu_target(ix);
        let cell = div()
            .flex_none()
            .w(px(CELL_WIDTH))
            .h_full()
            .p(px(CELL_PADDING))
            .rounded(px(6.))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(LABEL_GAP))
            .when(selected, |d| d.bg(selected_bg))
            .when(!selected, |d| d.hover(move |s| s.bg(hover)))
            .when(menu_target && !selected, |d| d.bg(hover))
            .when(hidden, |d| d.opacity(0.6))
            .child(icon_slot)
            .child(label);
        // The cell drags and, for folders, takes drops (drag_drop.rs).
        self.file_drag_name_cell(ix, cell, cx)
            .id(("icon-cell", ix))
            .active(move |s| s.bg(pressed))
            .on_click(
                cx.listener(move |this, event, window, cx| {
                    this.on_row_click(ix, event, window, cx)
                }),
            )
            .on_hover(cx.listener(move |this, hovered: &bool, _, _| this.set_hovered(ix, *hovered)))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event, window, cx| {
                    this.on_secondary_mouse_down(Some(ix), event, window, cx)
                }),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_columns() {
        assert_eq!(columns_for(0.0), 2);
        assert_eq!(columns_for(240.0), 2);
        assert_eq!(columns_for(1000.0), 9);
        assert_eq!(columns_for(50.0), 2);
        assert_eq!(rows_for(10, 3), 4);
        assert_eq!(rows_for(0, 3), 0);
        assert_eq!(rows_for(9, 9), 1);
    }
}
