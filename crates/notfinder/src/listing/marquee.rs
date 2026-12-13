//! Marquee (rubber-band) selection in List and Icon view (spec 12
//! "Marquee"). A press on empty space, or in List view on a row outside its
//! Name cell, clears the selection and starts a rectangle anchored to the
//! content; rows (List) or cells (Icons) it covers are selected. Near the
//! top or bottom edge the list scrolls by itself.

use std::time::Duration;

use gpui::{
    canvas, div, point, prelude::*, px, AnyElement, Bounds, Context, DispatchPhase, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Task, Window,
};

use super::columns::ROW_PADDING;
use super::icon_view::{CELL_HEIGHT, CELL_WIDTH, GRID_PADDING};
use super::list_view::row_height;
use super::rows::Row;
use super::{Listing, ViewMode};
use crate::theme::ActiveTheme;

/// A marquee that moved further than this swallows the click on release.
const CLICK_SLOP: f32 = 6.0;
/// Auto-scroll starts once the pointer moved this far from the press.
const AUTOSCROLL_ARM: f32 = 8.0;
/// Height of the edge zones that auto-scroll.
const EDGE_ZONE: f32 = 28.0;
const MIN_STEP: f32 = 2.0;
const MAX_STEP: f32 = 28.0;
const TICK: Duration = Duration::from_millis(16);

#[derive(Default)]
pub(super) struct MarqueeState {
    drag: Option<Drag>,
    /// The last marquee moved: the click that ends it must not act.
    swallow_click: bool,
    autoscroll: Option<Task<()>>,
}

#[derive(Clone, Copy, Debug)]
struct Drag {
    /// Press point in content coordinates (moves with the content).
    origin: Point<Pixels>,
    /// Press point in window coordinates.
    press: Point<Pixels>,
    /// Latest pointer position in window coordinates.
    pointer: Point<Pixels>,
    moved: bool,
    armed: bool,
    /// Pointer and scroll offset of the last selection update.
    last: Option<(Point<Pixels>, Point<Pixels>)>,
}

impl MarqueeState {
    pub fn cancel(&mut self) {
        self.drag = None;
        self.autoscroll = None;
    }
}

/// Auto-scroll step for a pointer at `y` over a list from `top` to
/// `bottom`: 0 outside the edge zones, otherwise from 2 px at the zone's
/// inner boundary up to 28 px well past the edge. Negative scrolls up.
pub fn autoscroll_step(y: f32, top: f32, bottom: f32) -> f32 {
    let speed =
        |depth: f32| (MIN_STEP + depth / (2.0 * EDGE_ZONE) * (MAX_STEP - MIN_STEP)).min(MAX_STEP);
    let into_top = top + EDGE_ZONE - y;
    let into_bottom = y - (bottom - EDGE_ZONE);
    if into_top > 0.0 && into_top >= into_bottom {
        -speed(into_top)
    } else if into_bottom > 0.0 {
        speed(into_bottom)
    } else {
        0.0
    }
}

/// Icon view: the display indices of the cells a content rectangle covers.
pub fn cells_in_rect(lo: Point<f32>, hi: Point<f32>, columns: usize, len: usize) -> Vec<usize> {
    let grid_right = GRID_PADDING + columns as f32 * CELL_WIDTH;
    if hi.y < 0.0 || hi.x < GRID_PADDING || lo.x >= grid_right || len == 0 {
        return Vec::new();
    }
    let col =
        |x: f32| (((x - GRID_PADDING) / CELL_WIDTH).floor().max(0.0) as usize).min(columns - 1);
    let (c0, c1) = (col(lo.x), col(hi.x));
    let r0 = (lo.y.max(0.0) / CELL_HEIGHT).floor() as usize;
    let r1 = (hi.y / CELL_HEIGHT).floor() as usize;
    let last_row = (len - 1) / columns;
    (r0..=r1.min(last_row))
        .flat_map(|r| (c0..=c1).map(move |c| r * columns + c))
        .filter(|&ix| ix < len)
        .collect()
}

impl Listing {
    /// Whether the click ending a marquee should be ignored.
    pub(super) fn marquee_swallows_click(&self) -> bool {
        self.views.marquee.swallow_click
    }

    /// The list's bounds on screen and its scroll offset (last frame).
    fn list_geometry(&self) -> (Bounds<Pixels>, Point<Pixels>) {
        let state = self.scroll.0.borrow();
        (state.base_handle.bounds(), state.base_handle.offset())
    }

    /// A left press in the list body: maybe start a marquee.
    pub(super) fn on_marquee_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.views.marquee.swallow_click = false;
        if event.modifiers.platform || event.modifiers.shift {
            return;
        }
        let (bounds, offset) = self.list_geometry();
        if !bounds.contains(&event.position) {
            return;
        }
        let content = event.position - bounds.origin - offset;
        if self.press_hits_item(content, cx) {
            return;
        }
        self.selection.reset();
        self.views.marquee.drag = Some(Drag {
            origin: content,
            press: event.position,
            pointer: event.position,
            moved: false,
            armed: false,
            last: None,
        });
        self.selection_changed(cx);
    }

    /// Whether a press at `content` lands on something that clicks or drags
    /// instead: a Name cell in List view, a cell in Icon view.
    fn press_hits_item(&mut self, content: Point<Pixels>, cx: &mut Context<Self>) -> bool {
        let (x, y) = (f32::from(content.x), f32::from(content.y));
        match self.view_mode {
            ViewMode::List => {
                let row = (y / f32::from(row_height(cx))).floor().max(0.0) as usize;
                let name_right = ROW_PADDING + self.fitted_columns(cx).name;
                let on_row = self.with_rows(cx, |rows| {
                    row < rows.row_count() && matches!(rows.row(row), Row::Item(_) | Row::Parent)
                });
                on_row && (ROW_PADDING..name_right).contains(&x)
            }
            ViewMode::Icons => {
                let columns = self.icon_columns();
                let hit = cells_in_rect(
                    Point::new(x, y),
                    Point::new(x, y),
                    columns,
                    self.order.len(),
                );
                !hit.is_empty()
            }
            ViewMode::Columns | ViewMode::Gallery => true,
        }
    }

    fn marquee_moved(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(drag) = self.views.marquee.drag.as_mut() else {
            return;
        };
        drag.pointer = position;
        let distance = (position - drag.press).magnitude() as f32;
        drag.moved |= distance > CLICK_SLOP;
        drag.armed |= distance > AUTOSCROLL_ARM;
        let armed = drag.armed;
        self.update_marquee_selection(cx);
        if armed && self.views.marquee.autoscroll.is_none() {
            self.views.marquee.autoscroll = Some(cx.spawn(async move |this, cx| loop {
                cx.background_executor().timer(TICK).await;
                let keep = this
                    .update(cx, |this, cx| this.autoscroll_tick(cx))
                    .unwrap_or(false);
                if !keep {
                    break;
                }
            }));
        }
        cx.notify();
    }

    /// One auto-scroll step; also picks up scrolling under the marquee.
    fn autoscroll_tick(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(drag) = self.views.marquee.drag else {
            return false;
        };
        let (bounds, offset) = self.list_geometry();
        let step = autoscroll_step(
            f32::from(drag.pointer.y),
            f32::from(bounds.top()),
            f32::from(bounds.bottom()),
        );
        if step != 0.0 {
            let handle = self.scroll.0.borrow().base_handle.clone();
            let max = f32::from(handle.max_offset().height);
            let y = (f32::from(offset.y) - step).clamp(-max, 0.0);
            if y != f32::from(offset.y) {
                handle.set_offset(point(offset.x, px(y)));
                self.scrollbar.flash();
                cx.notify();
            }
        }
        self.update_marquee_selection(cx);
        true
    }

    /// Select what the rectangle covers against the live scroll position.
    fn update_marquee_selection(&mut self, cx: &mut Context<Self>) {
        let Some(drag) = self.views.marquee.drag else {
            return;
        };
        let (bounds, offset) = self.list_geometry();
        if drag.last == Some((drag.pointer, offset)) {
            return;
        }
        if let Some(d) = self.views.marquee.drag.as_mut() {
            d.last = Some((drag.pointer, offset));
        }
        let current = drag.pointer - bounds.origin - offset;
        let lo = Point::new(
            f32::from(drag.origin.x.min(current.x)),
            f32::from(drag.origin.y.min(current.y)),
        );
        let hi = Point::new(
            f32::from(drag.origin.x.max(current.x)),
            f32::from(drag.origin.y.max(current.y)),
        );
        match self.view_mode {
            ViewMode::List => {
                let row_h = f32::from(row_height(cx));
                let range = (hi.y >= 0.0)
                    .then(|| {
                        let first = (lo.y.max(0.0) / row_h).floor() as usize;
                        let last = (hi.y / row_h).floor() as usize;
                        self.with_rows(cx, |rows| rows.items_in_rows(first, last))
                    })
                    .flatten();
                match range {
                    Some((a, b)) => self.selection.set_selected(a..=b),
                    None => self.selection.set_selected(None),
                }
            }
            ViewMode::Icons => {
                let cells = cells_in_rect(lo, hi, self.icon_columns(), self.order.len());
                self.selection.set_selected(cells);
            }
            ViewMode::Columns | ViewMode::Gallery => {}
        }
        self.selection_changed(cx);
    }

    fn marquee_released(&mut self, cx: &mut Context<Self>) {
        let Some(drag) = self.views.marquee.drag.take() else {
            return;
        };
        self.views.marquee.autoscroll = None;
        self.views.marquee.swallow_click = drag.moved;
        // Give Return, the inspector and ⇧-extension a target.
        if self.selection.focused().is_none() {
            if let Some(&last) = self.selection.sorted().last() {
                self.selection.set_focused(Some(last));
            }
        }
        self.selection_changed(cx);
    }
}

/// The rectangle and the window-wide pointer tracking of an active marquee.
pub(super) fn render(
    this: &mut Listing,
    _window: &mut Window,
    cx: &mut Context<Listing>,
) -> Option<AnyElement> {
    let drag = this.views.marquee.drag?;
    let (bounds, offset) = this.list_geometry();
    let anchor = drag.origin + offset;
    let pointer = drag.pointer - bounds.origin;
    let left = anchor.x.min(pointer.x);
    let top = anchor.y.min(pointer.y);
    let width = (anchor.x - pointer.x).abs();
    let height = (anchor.y - pointer.y).abs();
    let accent = cx.theme().accent;

    let listing = cx.entity().downgrade();
    let tracker = canvas(
        |_, _, _| (),
        move |_, _, window, _| {
            let on_move = listing.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                if phase != DispatchPhase::Bubble {
                    return;
                }
                on_move
                    .update(cx, |this, cx| {
                        // The button came up where we couldn't see it.
                        if event.pressed_button != Some(MouseButton::Left) {
                            this.marquee_released(cx);
                        } else {
                            this.marquee_moved(event.position, cx);
                        }
                    })
                    .ok();
            });
            let on_up = listing.clone();
            // Capture phase: done before the click that the release fires.
            window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture {
                    on_up.update(cx, |this, cx| this.marquee_released(cx)).ok();
                }
            });
        },
    )
    .absolute()
    .size_full();

    Some(
        div()
            .absolute()
            .inset_0()
            .child(
                div()
                    .absolute()
                    .left(left)
                    .top(top)
                    .w(width)
                    .h(height)
                    .border_1()
                    .border_color(accent)
                    .bg(accent.opacity(0.13)),
            )
            .child(tracker)
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn autoscroll_speeds() {
        // Middle of a 0..500 list: nothing.
        assert_eq!(autoscroll_step(250.0, 0.0, 500.0), 0.0);
        // Just inside a zone: about 2 px.
        let near = autoscroll_step(472.1, 0.0, 500.0);
        assert!((2.0..2.2).contains(&near));
        let near = autoscroll_step(27.9, 0.0, 500.0);
        assert!((-2.2..=-2.0).contains(&near));
        // Grows toward and past the edge, capped at 28 px.
        let at_edge = autoscroll_step(500.0, 0.0, 500.0);
        assert!(at_edge > 2.0 && at_edge < 28.0);
        assert_eq!(autoscroll_step(2000.0, 0.0, 500.0), 28.0);
        assert_eq!(autoscroll_step(-500.0, 0.0, 500.0), -28.0);
    }

    #[test]
    fn icon_cells_under_a_rectangle() {
        // 3 columns, 7 items: rows [0 1 2] [3 4 5] [6].
        let cell =
            |c: f32, r: f32| Point::new(GRID_PADDING + c * CELL_WIDTH + 5.0, r * CELL_HEIGHT + 5.0);
        assert_eq!(cells_in_rect(cell(0.0, 0.0), cell(0.0, 0.0), 3, 7), vec![0]);
        assert_eq!(
            cells_in_rect(cell(1.0, 0.0), cell(2.0, 1.0), 3, 7),
            vec![1, 2, 4, 5]
        );
        assert_eq!(cells_in_rect(cell(0.0, 2.0), cell(2.0, 5.0), 3, 7), vec![6]);
        // Left of the grid, or empty listing.
        assert!(cells_in_rect(Point::new(0.0, 0.0), Point::new(4.0, 50.0), 3, 7).is_empty());
        assert!(cells_in_rect(cell(0.0, 0.0), cell(1.0, 1.0), 3, 0).is_empty());
    }
}
