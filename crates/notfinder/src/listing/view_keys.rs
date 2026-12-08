//! Keys of the Icon and Column views (spec 12 "Keyboard navigation", spec
//! 35 §4): in Icon view ← / → move by one cell and ↑ / ↓ by one grid row; in
//! Column view ↑ / ↓ move within the focused column (a folder opens its
//! column), → enters the selected folder's column and ← goes back; in
//! Gallery view ← / → move along the filmstrip.

use gpui::{prelude::*, Context, Div, ScrollStrategy, Stateful};

use super::icon_view::CELL_HEIGHT;
use super::keyboard::Step;
use super::{Listing, ViewMode};
use crate::actions::listing::{ExtendLeft, ExtendRight, SelectLeft, SelectRight};

pub(super) fn register(element: Stateful<Div>, cx: &mut Context<Listing>) -> Stateful<Div> {
    element
        .on_action(cx.listener(|this, _: &SelectLeft, _, cx| this.horizontal_key(-1, false, cx)))
        .on_action(cx.listener(|this, _: &SelectRight, _, cx| this.horizontal_key(1, false, cx)))
        .on_action(cx.listener(|this, _: &ExtendLeft, _, cx| this.horizontal_key(-1, true, cx)))
        .on_action(cx.listener(|this, _: &ExtendRight, _, cx| this.horizontal_key(1, true, cx)))
}

/// The focus after a grid move in Icon view. Rows: ↑ / ↓ stay put when
/// there is no row in that direction; ↓ into a shorter last row lands on
/// the last item.
pub fn grid_target(
    focus: usize,
    len: usize,
    columns: usize,
    step: Step,
    page_rows: usize,
) -> isize {
    let (focus, columns) = (focus as isize, columns.max(1) as isize);
    let last = len as isize - 1;
    let row_of = |ix: isize| ix / columns;
    let vertical = |rows: isize| {
        let target = focus + rows * columns;
        if target < 0 {
            if row_of(focus) == 0 {
                focus
            } else {
                focus % columns
            }
        } else if target > last {
            if row_of(focus) == row_of(last) {
                focus
            } else {
                last
            }
        } else {
            target
        }
    };
    match step {
        Step::By(rows) => vertical(rows),
        Step::First => 0,
        Step::Last => last,
        Step::PageUp => vertical(-(page_rows as isize)),
        Step::PageDown => vertical(page_rows as isize),
    }
}

impl Listing {
    /// Arrow, Home/End and page keys in Icon and Column view. Returns
    /// `false` for the views that use the List view's movement.
    pub(super) fn view_step(&mut self, step: Step, extend: bool, cx: &mut Context<Self>) -> bool {
        self.forget_hover();
        match self.view_mode {
            ViewMode::Icons => {
                let columns = self.icon_columns();
                let page_rows = self.icon_page_rows();
                let len = self.order.len();
                self.selection.move_focus(len, extend, |focus| {
                    grid_target(focus, len, columns, step, page_rows)
                });
                self.after_key_move(cx);
                true
            }
            ViewMode::Columns => {
                // Home/End/Page keys and ⇧-extension don't apply here.
                if let (Step::By(delta), false) = (step, extend) {
                    self.column_move(delta, cx);
                }
                true
            }
            ViewMode::List | ViewMode::Gallery => false,
        }
    }

    fn horizontal_key(&mut self, delta: isize, extend: bool, cx: &mut Context<Self>) {
        self.forget_hover();
        match self.view_mode {
            // One cell in the grid; one item along the Gallery filmstrip.
            ViewMode::Icons | ViewMode::Gallery => {
                let len = self.order.len();
                self.selection
                    .move_focus(len, extend, |focus| focus as isize + delta);
                self.after_key_move(cx);
            }
            ViewMode::Columns if !extend => {
                if delta < 0 {
                    self.column_back(cx);
                } else {
                    self.column_forward(cx);
                }
            }
            _ => {}
        }
    }

    fn after_key_move(&mut self, cx: &mut Context<Self>) {
        if let Some(focus) = self.selection.focused() {
            self.scroll_to(focus, cx);
        }
        self.selection_changed(cx);
    }

    /// Grid rows that fit in the viewport minus one (at least 1).
    fn icon_page_rows(&self) -> usize {
        let viewport = f32::from(self.scroll.0.borrow().base_handle.bounds().size.height);
        ((viewport / CELL_HEIGHT).floor() as usize)
            .saturating_sub(1)
            .max(1)
    }

    /// ↑ / ↓ in the focused column; a folder opens its column.
    fn column_move(&mut self, delta: isize, cx: &mut Context<Self>) {
        let col = self.views.columns.focus;
        let len = self.column_len(col);
        if let Some(selection) = self.column_selection_mut(col) {
            selection.move_focus(len, false, |focus| focus as isize + delta);
        }
        self.open_column_for_focus(col, cx);
        self.reveal_in_column(col, cx);
        self.selection_changed(cx);
    }

    /// ←: the focus goes back to the previous column (selection unchanged).
    fn column_back(&mut self, cx: &mut Context<Self>) {
        let columns = &mut self.views.columns;
        if columns.focus > 0 {
            columns.focus -= 1;
            self.selection_changed(cx);
        }
    }

    /// →: into the selected folder's column, selecting its first item.
    fn column_forward(&mut self, cx: &mut Context<Self>) {
        let next = self.views.columns.focus + 1;
        if next > self.views.columns.list.len() || self.column_len(next) == 0 {
            return;
        }
        self.views.columns.focus = next;
        if let Some(selection) = self.column_selection_mut(next) {
            if selection.focused().is_none() {
                selection.click(0);
            }
        }
        self.open_column_for_focus(next, cx);
        self.reveal_in_column(next, cx);
        self.selection_changed(cx);
    }

    /// Scroll column `col` to its focused item.
    pub(super) fn reveal_in_column(&mut self, col: usize, cx: &mut Context<Self>) {
        let Some(focus) = self.column_selection(col).and_then(|s| s.focused()) else {
            return;
        };
        match col {
            0 => self.scroll_to(focus, cx),
            _ => {
                if let Some(column) = self.views.columns.list.get(col - 1) {
                    column.scroll.scroll_to_item(focus, ScrollStrategy::Center);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_moves() {
        // 4 columns, 10 items: rows [0..4) [4..8) [8, 9].
        assert_eq!(grid_target(1, 10, 4, Step::By(1), 1), 5);
        assert_eq!(grid_target(5, 10, 4, Step::By(-1), 1), 1);
        // No row above: stay.
        assert_eq!(grid_target(2, 10, 4, Step::By(-1), 1), 2);
        // Into the shorter last row: the last item.
        assert_eq!(grid_target(7, 10, 4, Step::By(1), 1), 9);
        // In the last row: stay.
        assert_eq!(grid_target(9, 10, 4, Step::By(1), 1), 9);
        assert_eq!(grid_target(5, 10, 4, Step::Last, 1), 9);
        assert_eq!(grid_target(5, 10, 4, Step::First, 1), 0);
        // A page up from the middle goes to the top row, same column.
        assert_eq!(grid_target(9, 10, 4, Step::PageUp, 5), 1);
    }
}
