//! Icon view: a virtualized grid of cells, each an icon above the name, in
//! the size the user chose (spec 12 "Icon view", `icon_grid.rs`). One
//! `uniform_list` row holds one grid row, so only visible rows are built.
//! Clicks behave as in List view; pressing empty space starts a marquee,
//! right-clicking it opens the background menu.

use std::ops::Range;

use gpui::{
    div, img, prelude::*, px, uniform_list, AnyElement, Context, MouseButton, SharedString, Window,
};
use nf_i18n::tr;

use super::icon_grid::{self, rows_for, CELL_PADDING, LABEL_GAP, LABEL_HEIGHT};
use super::{states, Listing, LoadState};
use crate::theme::{ActiveTheme, Colors};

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
    let row_height = px(this.icon_grid().cell_height());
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
        super::toast_room::row_count(rows, row_height, cx),
        cx.processor(move |this: &mut Listing, range: Range<usize>, window, cx| {
            super::toast_room::rows(range, rows, row_height, |range| {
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
        let height = self.icon_grid().cell_height();
        range
            .map(|row| {
                let cells = icon_grid::cells_of_row(row, columns, len);
                div()
                    .h(px(height))
                    .w_full()
                    .px(px(icon_grid::PADDING))
                    .flex()
                    .flex_row()
                    .children(
                        cells.map(|ix| {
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
        let grid = self.icon_grid();
        let icon_size = px(grid.icon);
        let Some(entry) = self.entry(ix) else {
            return div().into_any_element();
        };
        let selected = self.selection.is_selected(ix);
        let hidden = entry.is_hidden;
        let icon = crate::icons::grid_icon(entry, is_local, self.icon_size(), cx);
        let badge = super::views::cloud_badge(entry, is_local, grid.badge(), theme, cx);
        let Some(entry) = self.entry(ix) else {
            return div().into_any_element();
        };
        let name_color = super::views::name_color(entry, selected, theme);
        let name: SharedString = super::name_fit::fit_name(
            entry.name.clone(),
            grid.label_width() - super::tag_dots::room(entry),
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
            .h(px(grid.icon_area()))
            .w_full()
            .flex()
            .items_center()
            .justify_center();
        let icon_slot = match icon {
            Some(image) => icon_slot.child(
                div()
                    .relative()
                    .size(icon_size)
                    .child(img(image).size(icon_size))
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
            .w(px(grid.cell_width()))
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
