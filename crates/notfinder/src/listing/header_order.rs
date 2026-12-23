//! The order of the List view's columns (spec 40 F36): drag a header label
//! sideways to move its column. The label follows the pointer along the
//! header and a line down the list shows where the column lands. The order
//! applies to every List view and is remembered (`listing.column_order`).

use gpui::{
    canvas, div, prelude::*, px, App, Context, CursorStyle, DispatchPhase, HitboxBehavior,
    IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point,
};

use super::columns::{Column, Fitted, LIST_COLUMNS, OPTIONAL_COLUMNS};
use super::Listing;
use crate::theme::Colors;

/// A press on a label that moved less than this is a click (it sorts).
const CLICK_SLOP: f64 = 6.0;
/// The dragged label is never wider than this (Name can fill the pane).
const LABEL_MAX_WIDTH: f32 = 180.0;
/// How far above the rows the pointer may be: the header and a little more.
const REACH_ABOVE: f32 = 48.0;
const LINE_WIDTH: f32 = 2.0;

#[derive(Default)]
pub(super) struct ReorderState {
    drag: Option<Drag>,
    /// The last press moved its column: the click that ends it must not
    /// sort.
    swallow_click: bool,
}

/// A press on a header label.
#[derive(Clone, Copy, Debug)]
struct Drag {
    column: Column,
    press: Point<Pixels>,
    pointer: Point<Pixels>,
    /// Where in the column it was pressed, from the column's left edge.
    grab: f32,
    moved: bool,
}

/// Put `columns` into the `saved` order (column ids, left to right).
/// Columns it doesn't name follow in the order they had.
pub fn arrange(columns: &mut [Column], saved: &[String]) {
    columns.sort_by_key(|c| {
        saved
            .iter()
            .position(|id| id == c.id())
            .unwrap_or(saved.len())
    });
}

/// Every column that can be shown in a folder, in the `saved` order.
fn all_columns(saved: &[String]) -> Vec<Column> {
    let mut all = [&LIST_COLUMNS[..], &OPTIONAL_COLUMNS[..]].concat();
    arrange(&mut all, saved);
    all
}

/// Whether `saved` is the default order, never changed or moved back.
pub fn is_default(saved: &[String]) -> bool {
    all_columns(saved) == all_columns(&[])
}

/// Where `column` goes when dropped at `x` (within the row): the index of
/// the edge it lands on, `None` when it stays where it is.
pub fn landing(fitted: &Fitted, column: Column, x: f32) -> Option<usize> {
    let columns = fitted.columns();
    let from = columns.iter().position(|&c| c == column)?;
    let edge = (0..columns.len())
        .filter(|&i| (fitted.edge(i) + fitted.edge(i + 1)) / 2.0 < x)
        .count();
    (edge != from && edge != from + 1).then_some(edge)
}

/// The order to save after `column` was dropped on edge `edge` of the
/// `visible` columns. It names every column, so one that is turned on later
/// comes back where it was.
pub fn moved(saved: &[String], visible: &[Column], column: Column, edge: usize) -> Vec<String> {
    let all = all_columns(saved);
    let mut ids: Vec<String> = all.iter().map(|c| c.id().to_string()).collect();
    ids.retain(|id| id != column.id());
    // Right after the column left of the edge, or first of all.
    let at = edge
        .checked_sub(1)
        .and_then(|left| visible.get(left))
        .and_then(|left| ids.iter().position(|id| id == left.id()))
        .map_or(0, |left| left + 1);
    ids.insert(at, column.id().to_string());
    ids
}

impl Listing {
    /// Whether the click ending a column drag should be ignored.
    pub(super) fn reorder_swallows_click(&self) -> bool {
        self.views.reorder.swallow_click
    }

    /// The column whose label is being dragged (not merely pressed).
    pub(super) fn dragged_column(&self) -> Option<Column> {
        let drag = self.views.reorder.drag.filter(|d| d.moved)?;
        Some(drag.column)
    }

    /// The pointer within the row of columns, held inside the pane.
    fn row_x(&self, pointer: Point<Pixels>) -> f32 {
        let state = self.scroll.0.borrow();
        let handle = &state.base_handle;
        let in_pane = f32::from(pointer.x - handle.bounds().left());
        let width = f32::from(self.measured_width());
        in_pane.clamp(0.0, width.max(0.0)) - f32::from(handle.offset().x)
    }

    /// Whether the pointer is over the header or the rows. Letting go above
    /// or below them leaves the columns alone.
    fn reorder_in_reach(&self, pointer: Point<Pixels>) -> bool {
        let rows = self.scroll.0.borrow().base_handle.bounds();
        pointer.y >= rows.top() - px(REACH_ABOVE) && pointer.y <= rows.bottom()
    }

    /// The edge the dragged column would land on now.
    fn reorder_landing(&self, fitted: &Fitted) -> Option<usize> {
        let drag = self.views.reorder.drag.filter(|d| d.moved)?;
        if !self.reorder_in_reach(drag.pointer) {
            return None;
        }
        landing(fitted, drag.column, self.row_x(drag.pointer))
    }

    /// A left press on the label of `column`.
    pub(super) fn on_header_mouse_down(
        &mut self,
        column: Column,
        event: &MouseDownEvent,
        cx: &mut Context<Self>,
    ) {
        let fitted = self.fitted_columns(cx);
        let index = fitted.columns().iter().position(|&c| c == column);
        let left = fitted.edge(index.unwrap_or(0));
        self.views.reorder = ReorderState {
            drag: Some(Drag {
                column,
                press: event.position,
                pointer: event.position,
                grab: self.row_x(event.position) - left,
                moved: false,
            }),
            swallow_click: false,
        };
        cx.notify();
    }

    fn on_header_drag(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(drag) = self.views.reorder.drag.as_mut() else {
            return;
        };
        if event.pressed_button != Some(MouseButton::Left) {
            // The button went up somewhere we didn't hear about.
            self.views.reorder.drag = None;
            cx.notify();
            return;
        }
        drag.pointer = event.position;
        drag.moved |= (event.position - drag.press).magnitude() > CLICK_SLOP;
        if drag.moved {
            cx.notify();
        }
    }

    /// The end of a press on a label, heard once: a drag drops its column.
    pub(super) fn on_header_mouse_up(&mut self, event: &MouseUpEvent, cx: &mut Context<Self>) {
        let Some(drag) = self.views.reorder.drag.as_mut() else {
            return;
        };
        drag.pointer = event.position;
        let drag = *drag;
        let edge = self.reorder_landing(&self.fitted_columns(cx));
        self.views.reorder = ReorderState {
            drag: None,
            swallow_click: drag.moved,
        };
        if let Some(edge) = edge {
            let saved = &crate::prefs::prefs(cx).listing.column_order;
            let order = moved(saved, &self.visible_columns(cx), drag.column, edge);
            crate::prefs::update(cx, move |p| p.listing.column_order = order);
        }
        cx.notify();
    }

    /// Esc while a label is dragged: the columns stay as they are. Returns
    /// whether there was anything to cancel.
    pub(super) fn cancel_reorder(&mut self, cx: &mut Context<Self>) -> bool {
        if self.dragged_column().is_none() {
            return false;
        }
        self.views.reorder = ReorderState {
            drag: None,
            swallow_click: true,
        };
        cx.notify();
        true
    }
}

/// The dragged label, following the pointer along the header.
pub(super) fn label(this: &Listing, fitted: &Fitted, theme: &Colors) -> Option<impl IntoElement> {
    let drag = this.views.reorder.drag.filter(|d| d.moved)?;
    let width = fitted.width(drag.column).min(LABEL_MAX_WIDTH);
    let offset = f32::from(this.scroll.0.borrow().base_handle.offset().x);
    let left = this.row_x(drag.pointer) + offset - drag.grab.clamp(0.0, width - 8.0);
    Some(
        div()
            .absolute()
            .top_0()
            .bottom_0()
            .left(px(left))
            .w(px(width))
            .px(px(8.))
            .flex()
            .items_center()
            .rounded(px(4.))
            .bg(theme.surface)
            .border_1()
            .border_color(theme.accent)
            .text_size(px(12.))
            .text_color(theme.text)
            .child(div().truncate().child(drag.column.label())),
    )
}

/// The line down the header and the rows where the dragged column lands.
pub(super) fn landing_line(
    this: &Listing,
    fitted: &Fitted,
    theme: &Colors,
) -> Option<impl IntoElement> {
    let edge = this.reorder_landing(fitted)?;
    let offset = f32::from(this.scroll.0.borrow().base_handle.offset().x);
    let right = (f32::from(this.measured_width()) - LINE_WIDTH).max(0.0);
    let left = (fitted.edge(edge) + offset - LINE_WIDTH / 2.0).clamp(0.0, right);
    Some(
        div()
            .absolute()
            .top_0()
            .bottom_0()
            .left(px(left))
            .w(px(LINE_WIDTH))
            .bg(theme.accent),
    )
}

/// While a label is pressed: follow the pointer anywhere in the window. It
/// covers the list, so nothing under a dragged label lights up; the wheel
/// still scrolls.
pub(super) fn tracker(this: &Listing, cx: &mut Context<Listing>) -> Option<impl IntoElement> {
    this.views.reorder.drag?;
    let dragging = this.dragged_column().is_some();
    let listing = cx.entity().downgrade();
    let tracker = canvas(
        move |bounds, window, _| {
            if dragging {
                window.insert_hitbox(bounds, HitboxBehavior::BlockMouseExceptScroll);
            }
        },
        move |_, _, window, _| {
            if dragging {
                window.set_window_cursor_style(CursorStyle::ClosedHand);
            }
            let on_move = listing.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx: &mut App| {
                if phase == DispatchPhase::Bubble {
                    on_move
                        .update(cx, |this, cx| this.on_header_drag(event, cx))
                        .ok();
                }
            });
            let on_up = listing.clone();
            // Before the label's click, which asks whether to sort.
            window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx: &mut App| {
                if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                    on_up
                        .update(cx, |this, cx| this.on_header_mouse_up(event, cx))
                        .ok();
                }
            });
        },
    );
    Some(tracker.absolute().top_0().left_0().size_full())
}

#[cfg(test)]
mod tests {
    use super::super::columns::{fit, ColumnWidths};
    use super::*;

    fn ids(columns: &[Column]) -> Vec<String> {
        columns.iter().map(|c| c.id().to_string()).collect()
    }

    /// `columns` after dropping `column` on `edge`, saved and read back.
    fn after(columns: &[Column], column: Column, edge: usize) -> Vec<Column> {
        let mut out = columns.to_vec();
        arrange(&mut out, &moved(&ids(columns), columns, column, edge));
        out
    }

    #[test]
    fn no_saved_order_keeps_the_default() {
        let mut columns = LIST_COLUMNS;
        arrange(&mut columns, &[]);
        assert_eq!(columns, LIST_COLUMNS);
    }

    #[test]
    fn moving_a_column_back_restores_the_default() {
        assert!(is_default(&[]));
        let order = moved(&[], &LIST_COLUMNS, Column::Size, 1);
        assert!(!is_default(&order));
        let mut now = LIST_COLUMNS;
        arrange(&mut now, &order);
        assert!(is_default(&moved(&order, &now, Column::Size, 4)));
    }

    #[test]
    fn unknown_and_missing_ids_do_no_harm() {
        let mut columns = LIST_COLUMNS;
        arrange(
            &mut columns,
            &["bogus".into(), "size".into(), "size".into(), "name".into()],
        );
        assert_eq!(
            columns,
            [
                Column::Size,
                Column::Name,
                Column::Kind,
                Column::DateModified
            ]
        );
    }

    #[test]
    fn columns_move_to_the_edge_they_are_dropped_on() {
        use Column::*;
        let all = &LIST_COLUMNS;
        assert_eq!(after(all, Size, 1), [Name, Size, Kind, DateModified]);
        assert_eq!(after(all, Size, 0), [Size, Name, Kind, DateModified]);
        assert_eq!(after(all, Kind, 4), [Name, DateModified, Size, Kind]);
        assert_eq!(after(all, Name, 2), [Kind, Name, DateModified, Size]);
    }

    #[test]
    fn columns_that_stand_in_for_each_other_move_together() {
        let order = moved(&[], &LIST_COLUMNS, Column::Size, 1);
        let mut recents = super::super::columns::RECENTS_COLUMNS;
        arrange(&mut recents, &order);
        assert_eq!(
            recents,
            [
                Column::Name,
                Column::Size,
                Column::FoundIn,
                Column::DateLastOpened
            ]
        );
    }

    #[test]
    fn a_column_turned_on_later_comes_back_where_it_was() {
        let shown = [&LIST_COLUMNS[..], &[Column::Pages]].concat();
        // Pages goes behind Name, then is turned off while Size moves.
        let order = moved(&[], &shown, Column::Pages, 1);
        let mut without = LIST_COLUMNS.to_vec();
        arrange(&mut without, &order);
        assert_eq!(without, LIST_COLUMNS);
        let order = moved(&order, &without, Column::Size, 2);
        let mut with = shown.clone();
        arrange(&mut with, &order);
        assert_eq!(
            with,
            [
                Column::Name,
                Column::Pages,
                Column::Kind,
                Column::Size,
                Column::DateModified
            ]
        );
        // One never moved still follows Size, wherever Kind went.
        let order = moved(&[], &LIST_COLUMNS, Column::Kind, 4);
        let mut with = shown;
        arrange(&mut with, &order);
        assert_eq!(with[3..], [Column::Kind, Column::Pages]);
    }

    #[test]
    fn a_column_lands_past_the_middle_of_another() {
        // Name 12–548, Kind –713, Date Modified –898, Size –988.
        let f = fit(ColumnWidths::default(), LIST_COLUMNS.to_vec(), 1000.0);
        assert_eq!(landing(&f, Column::Size, 940.0), None);
        // Over the right half of its neighbour it would stay in place.
        assert_eq!(landing(&f, Column::Size, 810.0), None);
        assert_eq!(landing(&f, Column::Size, 800.0), Some(2));
        assert_eq!(landing(&f, Column::Size, 600.0), Some(1));
        assert_eq!(landing(&f, Column::Size, 0.0), Some(0));
        assert_eq!(landing(&f, Column::Name, 600.0), None);
        assert_eq!(landing(&f, Column::Name, 640.0), Some(2));
        assert_eq!(landing(&f, Column::Kind, 1000.0), Some(4));
        // A column that isn't shown has nowhere to go.
        assert_eq!(landing(&f, Column::Pages, 500.0), None);
    }
}
