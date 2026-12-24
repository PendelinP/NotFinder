//! Resizing Column view columns (spec 40 F35): an 11 px grab zone centred
//! on every column's right edge. Dragging it sets that column's width, ⌥
//! every column's; a double-click fits the column to its longest name, ⌥
//! every column. Also works out the widths each frame lays the columns out
//! with (`column_widths.rs` holds the rules).

use std::cell::Cell;

use gpui::{
    canvas, div, prelude::*, px, AnyElement, App, Context, CursorStyle, DispatchPhase, IntoElement,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Window,
};

use super::column_widths::{self, FitCache, CHEVRON, FIT_MAX, MAX_WIDTH, MIN_WIDTH, ROW_CHROME};
use super::list_view::text_size;
use super::{name_fit, Listing, LoadState};
use crate::theme::Colors;

/// Width of the grab zone centred on a column edge.
const HANDLE_WIDTH: f32 = 11.0;

thread_local! {
    /// The default width most recently set by ⌥-dragging, so new tabs (and
    /// the second pane of a split) start from it. Not persisted.
    static LAST_DEFAULT: Cell<f32> = const { Cell::new(column_widths::DEFAULT_WIDTH) };
}

/// The default column width for a new listing.
pub(super) fn last_default_width() -> f32 {
    LAST_DEFAULT.with(Cell::get)
}

/// A column edge being dragged. The width starts from what is on screen.
#[derive(Clone, Copy, Debug)]
pub(super) struct ColumnDrag {
    col: usize,
    start_x: Pixels,
    start_width: f32,
    /// ⌥ was held: every column follows.
    all: bool,
}

/// Whether "Resize columns to fit filenames" is on.
fn fitting(cx: &App) -> bool {
    crate::prefs::prefs(cx).listing.fit_column_widths
}

impl Listing {
    /// The widths of the `count` columns for this frame, first column
    /// first. Kept for the rows, the preview column and the edges.
    pub(super) fn lay_out_columns(&mut self, count: usize, window: &Window, cx: &App) -> Vec<f32> {
        let fitting = fitting(cx);
        self.views.columns.widths.sync(fitting);
        let widths: Vec<f32> = (0..count)
            .map(|col| {
                let fitted = fitting.then(|| self.fitted_column_width(col, window, cx));
                let folder = self.column_folder(col);
                let widths = &self.views.columns.widths;
                widths.width(col, folder.as_deref(), fitting, || {
                    fitted.unwrap_or(widths.default_width())
                })
            })
            .collect();
        self.views.columns.on_screen = widths.clone();
        widths
    }

    /// The width column `col` was laid out with in this frame.
    pub(super) fn column_width(&self, col: usize) -> f32 {
        let columns = &self.views.columns;
        columns
            .on_screen
            .get(col)
            .copied()
            .unwrap_or(columns.widths.default_width())
    }

    /// The width that shows column `col`'s longest name in full, within
    /// the fitting bounds; measured once per listing of the folder. A
    /// column still being read keeps the default width meanwhile.
    fn fitted_column_width(&mut self, col: usize, window: &Window, cx: &App) -> f32 {
        let default = self.views.columns.widths.default_width();
        let (order, loading) = match col {
            0 => (
                self.order.clone(),
                matches!(self.state, LoadState::Loading { .. }) && self.order.is_empty(),
            ),
            _ => match self.views.columns.list.get(col - 1) {
                Some(column) => (column.order().clone(), column.is_loading_empty()),
                None => return default,
            },
        };
        if loading {
            return default;
        }
        let text_size = text_size(cx);
        let cache = match col {
            0 => &self.views.columns.first_fit,
            _ => &self.views.columns.list[col - 1].fit,
        };
        if let Some(width) = FitCache::get(cache, &order, text_size) {
            return width;
        }
        let names = (0..order.len())
            .filter_map(|ix| self.column_entry(col, ix))
            .map(|e| {
                let chevron = if e.is_navigable_dir() { CHEVRON } else { 0.0 };
                (e.name.as_str(), chevron + super::tag_dots::room(e))
            });
        let widest = name_fit::widest(names, FIT_MAX - ROW_CHROME, text_size, window);
        let width = column_widths::fitted(widest);
        let cache = Some(FitCache::new(order, text_size, width));
        match col {
            0 => self.views.columns.first_fit = cache,
            _ => self.views.columns.list[col - 1].fit = cache,
        }
        width
    }

    /// Double-click on an edge: fit column `col` to its longest name, or
    /// with ⌥ (`all`) every column.
    fn fit_columns(&mut self, col: usize, all: bool, window: &Window, cx: &mut Context<Self>) {
        let targets = if all {
            0..1 + self.views.columns.list.len()
        } else {
            col..col + 1
        };
        for target in targets {
            let width = self.fitted_column_width(target, window, cx);
            let folder = self.column_folder(target);
            self.views.columns.widths.set(target, width, folder);
        }
        cx.notify();
    }

    /// Set column `col` to `width`, or with ⌥ (`all`) every column.
    fn resize_columns(&mut self, col: usize, width: f32, all: bool, cx: &mut Context<Self>) {
        let fitting = fitting(cx);
        if all {
            let folders = (0..1 + self.views.columns.list.len())
                .map(|c| self.column_folder(c))
                .collect();
            let widths = &mut self.views.columns.widths;
            widths.set_all(width, folders, fitting);
            if !fitting {
                let default = widths.default_width();
                LAST_DEFAULT.with(|last| last.set(default));
            }
        } else {
            let folder = self.column_folder(col);
            self.views.columns.widths.set(col, width, folder);
        }
        cx.notify();
    }

    fn on_column_drag(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
        let Some(mut drag) = self.views.columns.drag else {
            return;
        };
        if event.pressed_button != Some(MouseButton::Left) {
            // The button went up somewhere we didn't hear about.
            self.views.columns.drag = None;
            cx.notify();
            return;
        }
        drag.all |= event.modifiers.alt;
        self.views.columns.drag = Some(drag);
        let dx = f32::from(event.position.x - drag.start_x);
        let width = (drag.start_width + dx).clamp(MIN_WIDTH, MAX_WIDTH).round();
        self.resize_columns(drag.col, width, drag.all, cx);
    }

    fn end_column_drag(&mut self, cx: &mut Context<Self>) {
        if self.views.columns.drag.take().is_some() {
            cx.notify();
        }
    }
}

/// The grab zones on the column edges that are on screen, drawn above the
/// columns (and the tracker while one is dragged).
pub(super) fn edges(this: &Listing, theme: &Colors, cx: &mut Context<Listing>) -> Vec<AnyElement> {
    let offset = this.views.columns.hscroll.offset().x;
    let pane = this.measured_width();
    let drag = this.views.columns.drag;
    let accent = theme.accent;
    let mut edges = Vec::new();
    let mut right = px(0.);
    for (col, &width) in this.views.columns.on_screen.iter().enumerate() {
        right += px(width);
        let left = right + offset - px(HANDLE_WIDTH / 2.0);
        if left + px(HANDLE_WIDTH) < px(0.) || left > pane {
            continue;
        }
        let active = drag.is_some_and(|d| d.all || d.col == col);
        let line = div()
            .w(px(3.))
            .h_full()
            .when(active, |d| d.bg(accent))
            .group_hover("column-edge", move |s| s.bg(accent));
        edges.push(
            div()
                .id(("column-edge", col))
                .group("column-edge")
                .absolute()
                .top_0()
                .bottom_0()
                .left(left)
                .w(px(HANDLE_WIDTH))
                .flex()
                .justify_center()
                .cursor(CursorStyle::ResizeLeftRight)
                .occlude()
                .child(line)
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        let all = event.modifiers.alt;
                        if event.click_count >= 2 {
                            this.views.columns.drag = None;
                            this.fit_columns(col, all, window, cx);
                        } else {
                            this.views.columns.drag = Some(ColumnDrag {
                                col,
                                start_x: event.position.x,
                                start_width: width,
                                all,
                            });
                            cx.notify();
                        }
                    }),
                )
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseUpEvent, _, cx| this.end_column_drag(cx)),
                )
                .into_any_element(),
        );
    }
    if drag.is_some() {
        edges.push(tracker(cx).into_any_element());
    }
    edges
}

/// While an edge is dragged: follow the pointer anywhere in the window.
fn tracker(cx: &mut Context<Listing>) -> impl IntoElement {
    let listing = cx.entity().downgrade();
    canvas(
        |_, _, _| (),
        move |_, _, window, _| {
            window.set_window_cursor_style(CursorStyle::ResizeLeftRight);
            let on_move = listing.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                if phase == DispatchPhase::Bubble {
                    on_move
                        .update(cx, |this, cx| this.on_column_drag(event, cx))
                        .ok();
                }
            });
            let on_up = listing.clone();
            window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                if phase == DispatchPhase::Bubble {
                    on_up.update(cx, |this, cx| this.end_column_drag(cx)).ok();
                }
            });
        },
    )
    .absolute()
    .size_full()
}
