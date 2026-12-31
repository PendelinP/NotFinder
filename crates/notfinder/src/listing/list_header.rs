//! The List view's column header (spec 12 "Column header"): labels that sort
//! when clicked (▲/▼ on the active one) and move their column when dragged
//! (spec 40 F36, `header_order.rs`), and a resize handle on each label's
//! right edge. A right-click offers the optional columns (F30). The header
//! scrolls sideways with the rows.

use gpui::{
    canvas, div, prelude::*, px, Context, CursorStyle, IntoElement, MouseButton, MouseMoveEvent,
    MouseUpEvent, Pixels, SharedString, Window,
};

use super::columns::{self, Column, Fitted, ROW_PADDING};
use super::list_view::{cell, name_inset, row_frame, ICON_SLOT, NAME_GAP};
use super::{header_order, Listing};
use crate::theme::Colors;

/// Width of the grab zone centred on a column edge.
const HANDLE_WIDTH: f32 = 11.0;

/// A column edge being dragged. Widths start from what is on screen.
#[derive(Clone, Debug)]
pub(super) struct ResizeDrag {
    column: Column,
    start_x: Pixels,
    start: Fitted,
}

pub(super) fn render(
    this: &mut Listing,
    fitted: &Fitted,
    theme: &Colors,
    _window: &mut Window,
    cx: &mut Context<Listing>,
) -> impl IntoElement {
    let sort = this.sort;
    let offset_x = this.scroll.0.borrow().base_handle.offset().x;
    let hover_color = theme.header_text_active;
    let dragged = this.dragged_column();
    let columns = fitted.columns();

    let labels = row_frame(fitted)
        .relative()
        .left(offset_x)
        .py(px(4.))
        .text_size(px(12.))
        .text_color(theme.header_text)
        .children(columns.iter().map(|&column| {
            let active = sort.key == column.sort_key();
            let label: SharedString = if active {
                format!("{} {}", column.label(), sort.direction.arrow()).into()
            } else {
                column.label().into()
            };
            let content = div()
                .id(("listing-header", column as usize))
                .truncate()
                .cursor_pointer()
                .when(active, |d| d.text_color(theme.header_text_active))
                .when(dragged == Some(column), |d| d.opacity(0.4))
                .hover(move |s| s.text_color(hover_color))
                .child(label)
                .on_click(cx.listener(move |this, _, _, cx| {
                    if this.reorder_swallows_click() {
                        return;
                    }
                    let sort = this.sort.clicked(column.sort_key());
                    this.set_sort(sort, cx);
                }));
            // The release is also heard by `header_order::tracker`, but a
            // quick tap ends before that is drawn.
            let cell = cell(column, fitted)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, event, _, cx| {
                        this.on_header_mouse_down(column, event, cx)
                    }),
                )
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(|this, event, _, cx| this.on_header_mouse_up(event, cx)),
                );
            // Line the Name label up with the names, past the icon.
            let cell = if column == Column::Name {
                cell.pl(name_inset(fitted) + ICON_SLOT + NAME_GAP)
            } else {
                cell
            };
            cell.child(content)
        }));

    // Drawn after the labels so a press on an edge never sorts.
    let last_index = columns.len().saturating_sub(1);
    let handles = columns.iter().enumerate().filter_map(|(i, &column)| {
        // The last column's edge is the end of the row: its handle sits in
        // the row's right padding, without a separator line, so it never
        // covers a right-aligned label such as "Size".
        let last = i == last_index;
        if last && column == Column::Name {
            // Name fills the row up to its end: nothing to resize.
            return None;
        }
        let edge = fitted.edge(i + 1);
        let left = if last {
            edge + (ROW_PADDING - HANDLE_WIDTH) / 2.0
        } else {
            edge - HANDLE_WIDTH / 2.0
        };
        let x = offset_x + px(left);
        let hover = theme.row_selected;
        let line = if last {
            gpui::transparent_black()
        } else {
            theme.border_strong
        };
        let start = fitted.clone();
        let handle = div()
            .id(("listing-resize", column as usize))
            .absolute()
            .top_0()
            .bottom_0()
            .left(x)
            .w(px(HANDLE_WIDTH))
            .flex()
            .justify_center()
            .cursor(CursorStyle::ResizeLeftRight)
            .occlude()
            .hover(move |s| s.bg(hover))
            .child(div().w(px(1.)).h_full().bg(line))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &gpui::MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    this.views.resize = Some(ResizeDrag {
                        column,
                        start_x: event.position.x,
                        start: start.clone(),
                    });
                    cx.notify();
                }),
            );
        Some(handle)
    });

    div()
        .relative()
        .flex_none()
        .w_full()
        // Level with Swap Sides between the lists.
        .when(this.is_compared(), |d| {
            d.h(px(crate::compare::HEADER_HEIGHT))
        })
        .overflow_hidden()
        .border_b_1()
        .border_color(theme.border)
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(|this, event: &gpui::MouseDownEvent, window, cx| {
                cx.stop_propagation();
                // Compared folders have the columns they are compared by.
                if this.is_compared() {
                    return;
                }
                window.dispatch_action(
                    Box::new(crate::actions::listing::ShowColumnsMenu {
                        position: event.position,
                    }),
                    cx,
                );
            }),
        )
        .child(labels)
        .children(handles)
        .children(header_order::label(this, fitted, theme))
        .children(this.views.resize.is_some().then(|| tracker(cx)))
}

/// While an edge is dragged: follow the pointer anywhere in the window.
fn tracker(cx: &mut Context<Listing>) -> impl IntoElement {
    let listing = cx.entity().downgrade();
    canvas(
        |_, _, _| (),
        move |_, _, window, _| {
            window.set_window_cursor_style(CursorStyle::ResizeLeftRight);
            let on_move = listing.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, _, _, cx| {
                on_move
                    .update(cx, |this, cx| {
                        let Some(drag) = &this.views.resize else {
                            return;
                        };
                        let dx = f32::from(event.position.x - drag.start_x);
                        this.views.widths = columns::resize(&drag.start, drag.column, dx);
                        super::views::remember_widths(this.views.widths);
                        cx.notify();
                    })
                    .ok();
            });
            let on_up = listing.clone();
            window.on_mouse_event(move |_: &MouseUpEvent, _, _, cx| {
                on_up
                    .update(cx, |this, cx| {
                        if this.views.resize.take().is_some() {
                            cx.notify();
                        }
                    })
                    .ok();
            });
        },
    )
    .absolute()
    .size_full()
}
