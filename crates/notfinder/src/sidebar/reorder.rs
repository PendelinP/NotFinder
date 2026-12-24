//! Dragging a sidebar row up or down to another place in its section
//! (Favorites, spec 40 F37, and Bookmarks, spec 13), or a whole section by
//! its header (F40, `sections.rs`; there the "rows" are the sections). A chip
//! with the row's name follows the pointer and a line shows where it lands.
//!
//! GPUI's own drags start after 2 px, which would swallow the click of an
//! unsteady hand, so the press is followed here, as the List view does for
//! its column headers (`listing/header_order.rs`).
//!
//! A section keeps a [`Reorder`], implements [`Reorderable`], passes its
//! rows through [`movable`] and draws them with [`rows`].

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    anchored, canvas, deferred, div, fill, point, prelude::*, px, size, App, Bounds, Context,
    CursorStyle, DispatchPhase, Div, HitboxBehavior, IntoElement, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Point, SharedString, Stateful, Subscription, WeakEntity,
};

use crate::theme::{ActiveTheme, Colors};

/// A press on a row that moved less than this is a click (it opens it).
const CLICK_SLOP: f64 = 6.0;
/// How far outside the section a row can be let go and still move.
const REACH: f32 = 24.0;
const LINE_HEIGHT: f32 = 2.0;
/// The chip starts at most this far above the pointer.
const CHIP_RISE: f32 = 32.0;
/// The line and the chip start where the rows do (`item::render_row`).
const ROW_MARGIN: f32 = 8.0;

/// A section whose rows can be dragged into another order.
pub(super) trait Reorderable: Sized + 'static {
    /// What tells the rows apart.
    type Key: Clone + PartialEq + 'static;

    /// Space between two rows.
    const GAP: f32 = 1.0;
    /// Blank space at the top of every row; the line runs through its middle.
    const LEAD: f32 = 0.0;

    fn reorder(&mut self) -> &mut Reorder<Self::Key>;

    /// Row `key` was dropped on edge `edge` of the rows `shown`: 0 is above
    /// the first, `shown.len()` below the last. Only called when that moves
    /// it.
    fn dropped(&mut self, key: Self::Key, edge: usize, shown: &[Self::Key], cx: &mut Context<Self>);
}

/// The row being dragged, if any, and where the rows are.
pub(super) struct Reorder<K> {
    drag: Option<Drag<K>>,
    layout: Rc<RefCell<Layout<K>>>,
}

impl<K> Default for Reorder<K> {
    fn default() -> Self {
        Reorder {
            drag: None,
            layout: Rc::new(RefCell::new(Layout {
                keys: Vec::new(),
                blocks: Vec::new(),
                visible: Bounds::default(),
                lead: 0.0,
            })),
        }
    }
}

impl<K> Reorder<K> {
    /// Where the pointer is while a row is dragged.
    pub fn dragging_at(&self) -> Option<Point<Pixels>> {
        let drag = self.drag.as_ref()?;
        (drag.phase == Phase::Dragging).then_some(drag.pointer)
    }
}

/// Where things were drawn last, in window coordinates.
struct Layout<K> {
    /// The rows shown, top to bottom.
    keys: Vec<K>,
    /// One per key: the row and its expanded subfolders (F01).
    blocks: Vec<Bounds<Pixels>>,
    /// The part of the section that isn't scrolled out of sight.
    visible: Bounds<Pixels>,
    /// [`Reorderable::LEAD`].
    lead: f32,
}

/// A press on a row.
struct Drag<K> {
    key: K,
    label: SharedString,
    press: Point<Pixels>,
    pointer: Point<Pixels>,
    /// Where the row was, relative to the pointer that pressed it.
    row: Point<Pixels>,
    phase: Phase,
    /// Hears Esc, wherever the keyboard focus is.
    _esc: Subscription,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    /// Still a click.
    Pressed,
    Dragging,
    /// Esc: nothing happens until the button is let go.
    Cancelled,
}

/// Where the row at `from` goes when dropped at `y`, given the top and
/// bottom of every row: the index of the edge it lands on, `None` when it
/// stays where it is.
fn landing(blocks: &[(f32, f32)], from: usize, y: f32) -> Option<usize> {
    let edge = blocks
        .iter()
        .filter(|(top, bottom)| (top + bottom) / 2.0 < y)
        .count();
    (edge != from && edge != from + 1).then_some(edge)
}

impl<K: PartialEq> Layout<K> {
    fn index(&self, key: &K) -> Option<usize> {
        self.keys.iter().position(|k| k == key)
    }

    /// The edge row `key` lands on when let go at `pointer`.
    fn landing(&self, key: &K, pointer: Point<Pixels>) -> Option<usize> {
        if !self.visible.dilate(px(REACH)).contains(&pointer) {
            return None;
        }
        let blocks: Vec<(f32, f32)> = self
            .blocks
            .iter()
            .map(|b| (f32::from(b.top()), f32::from(b.bottom())))
            .collect();
        landing(&blocks, self.index(key)?, f32::from(pointer.y))
    }

    /// The line on `edge`: between two rows, or along the outer end of the
    /// first or last one.
    fn line(&self, edge: usize) -> Option<Bounds<Pixels>> {
        let above = edge.checked_sub(1).and_then(|i| self.blocks.get(i));
        let below = self.blocks.get(edge);
        let y = match (above, below) {
            (Some(above), Some(below)) => (above.bottom() + below.top()) / 2.0,
            (Some(above), None) => above.bottom(),
            (None, Some(below)) => below.top(),
            (None, None) => return None,
        } + px(self.lead / 2.0);
        let row = above.or(below)?;
        Some(Bounds::new(
            point(row.left() + px(ROW_MARGIN), y - px(LINE_HEIGHT / 2.0)),
            size(row.size.width - px(2.0 * ROW_MARGIN), px(LINE_HEIGHT)),
        ))
    }
}

/// Lets the row it is applied to be dragged as `key`.
pub(super) fn movable<T: Reorderable>(
    key: T::Key,
    label: SharedString,
    cx: &Context<T>,
) -> impl FnOnce(Stateful<Div>) -> Stateful<Div> + 'static {
    movable_in(cx.weak_entity(), key, label)
}

/// [`movable`] for a row that another view than `section` draws.
pub(super) fn movable_in<T: Reorderable>(
    section: WeakEntity<T>,
    key: T::Key,
    label: SharedString,
) -> impl FnOnce(Stateful<Div>) -> Stateful<Div> + 'static {
    move |row| {
        row.on_mouse_down(MouseButton::Left, move |event, _, cx| {
            section
                .update(cx, |section, cx| {
                    on_press(section, key.clone(), label.clone(), event, cx)
                })
                .ok();
        })
    }
}

fn on_press<T: Reorderable>(
    section: &mut T,
    key: T::Key,
    label: SharedString,
    event: &MouseDownEvent,
    cx: &mut Context<T>,
) {
    let this = cx.weak_entity();
    let esc = cx.intercept_keystrokes(move |event, _, cx| {
        let key = &event.keystroke;
        if key.key == "escape" && !key.modifiers.modified() {
            let cancelled = this.update(cx, |section, cx| cancel(section, cx));
            if cancelled.unwrap_or(false) {
                cx.stop_propagation();
            }
        }
    });
    let reorder = section.reorder();
    let row = {
        let layout = reorder.layout.borrow();
        let block = layout.index(&key).and_then(|i| layout.blocks.get(i));
        block.map_or(event.position, |b| {
            // Groups can be pressed far below its top, on the last one.
            let top = (b.top() + px(T::LEAD)).max(event.position.y - px(CHIP_RISE));
            point(b.left() + px(ROW_MARGIN), top)
        })
    };
    reorder.drag = Some(Drag {
        key,
        label,
        press: event.position,
        pointer: event.position,
        row: row - event.position,
        phase: Phase::Pressed,
        _esc: esc,
    });
    cx.notify();
}

fn on_move<T: Reorderable>(section: &mut T, event: &MouseMoveEvent, cx: &mut Context<T>) {
    let reorder = section.reorder();
    let Some(drag) = reorder.drag.as_mut() else {
        return;
    };
    if event.pressed_button != Some(MouseButton::Left) {
        // The button went up somewhere we didn't hear about.
        reorder.drag = None;
        cx.notify();
        return;
    }
    drag.pointer = event.position;
    let far = (event.position - drag.press).magnitude() > CLICK_SLOP;
    if drag.phase == Phase::Pressed && far {
        drag.phase = Phase::Dragging;
    }
    if drag.phase == Phase::Dragging {
        cx.notify();
    }
}

/// The end of a press on a row, heard once: a drag drops its row.
fn on_release<T: Reorderable>(section: &mut T, event: &MouseUpEvent, cx: &mut Context<T>) {
    let reorder = section.reorder();
    let Some(drag) = reorder.drag.take() else {
        return;
    };
    cx.notify();
    if drag.phase != Phase::Dragging {
        return;
    }
    let (edge, shown) = {
        let layout = reorder.layout.borrow();
        (
            layout.landing(&drag.key, event.position),
            layout.keys.clone(),
        )
    };
    if let Some(edge) = edge {
        section.dropped(drag.key, edge, &shown, cx);
    }
}

/// Esc: a dragged row stays where it was. Returns whether there was
/// anything to cancel.
fn cancel<T: Reorderable>(section: &mut T, cx: &mut Context<T>) -> bool {
    match section.reorder().drag.as_mut() {
        Some(drag) if drag.phase == Phase::Dragging => {
            drag.phase = Phase::Cancelled;
            cx.notify();
            true
        }
        _ => false,
    }
}

/// The section's rows, each with its expanded subfolders, and what a drag
/// draws over them.
pub(super) fn rows<T: Reorderable>(
    section: &mut T,
    rows: Vec<(T::Key, Div)>,
    cx: &mut Context<T>,
) -> Div {
    let theme = cx.theme().clone();
    let reorder = section.reorder();
    let dragged = reorder
        .drag
        .as_ref()
        .filter(|d| d.phase == Phase::Dragging)
        .map(|d| &d.key);
    let (keys, blocks): (Vec<T::Key>, Vec<Div>) = rows
        .into_iter()
        .map(|(key, block)| {
            let faded = dragged == Some(&key);
            (key, block.when(faded, |b| b.opacity(0.4)))
        })
        .unzip();
    let layout = reorder.layout.clone();
    let column = div()
        .flex()
        .flex_col()
        .gap(px(T::GAP))
        .children(blocks)
        .on_children_prepainted(move |blocks, _, _| {
            let mut layout = layout.borrow_mut();
            layout.lead = T::LEAD;
            layout.keys.clone_from(&keys);
            layout.blocks = blocks;
        });
    let section = div().relative().child(column);
    let Some(drag) = &reorder.drag else {
        return section;
    };
    section
        .child(landing_line(drag, reorder.layout.clone(), &theme))
        .child(tracker(drag, &theme, cx))
}

/// The line where the dragged row lands. It is placed while painting, when
/// the rows' own places are known.
fn landing_line<K: Clone + PartialEq + 'static>(
    drag: &Drag<K>,
    layout: Rc<RefCell<Layout<K>>>,
    theme: &Colors,
) -> impl IntoElement {
    let dragging = drag.phase == Phase::Dragging;
    let (key, pointer, color) = (drag.key.clone(), drag.pointer, theme.accent);
    canvas(
        move |bounds, window, _| {
            let mut layout = layout.borrow_mut();
            layout.visible = bounds.intersect(&window.content_mask().bounds);
            let edge = layout.landing(&key, pointer).filter(|_| dragging)?;
            layout.line(edge)
        },
        move |_, line, window, _| {
            if let Some(line) = line {
                window.paint_quad(fill(line, color));
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// While a row is pressed: follow the pointer anywhere in the window. A
/// drag covers everything, so nothing under it lights up and letting go
/// clicks nothing; the wheel still scrolls.
fn tracker<T: Reorderable>(
    drag: &Drag<T::Key>,
    theme: &Colors,
    cx: &Context<T>,
) -> impl IntoElement {
    let covering = drag.phase != Phase::Pressed;
    let dragging = drag.phase == Phase::Dragging;
    let section = cx.weak_entity();
    let tracker = canvas(
        move |_, window, _| {
            if covering {
                let all = Bounds::new(Point::default(), window.viewport_size());
                window.insert_hitbox(all, HitboxBehavior::BlockMouseExceptScroll);
            }
        },
        move |_, _, window, _| {
            if dragging {
                window.set_window_cursor_style(CursorStyle::ClosedHand);
            }
            let moved = section.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx: &mut App| {
                if phase == DispatchPhase::Bubble {
                    moved
                        .update(cx, |section, cx| on_move(section, event, cx))
                        .ok();
                }
            });
            let released = section.clone();
            window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx: &mut App| {
                if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                    released
                        .update(cx, |section, cx| on_release(section, event, cx))
                        .ok();
                }
            });
        },
    );
    let chip = dragging.then(|| {
        anchored()
            .position(drag.pointer + drag.row)
            .snap_to_window()
            .child(chip(drag.label.clone(), theme))
    });
    let over = div().absolute().child(tracker).children(chip);
    // Above the other sections and the resize grip.
    deferred(over).with_priority(1)
}

/// The floating chip with the dragged row's name.
fn chip(label: SharedString, theme: &Colors) -> Div {
    div()
        .px(px(8.))
        .py(px(3.))
        .rounded(px(6.))
        .bg(theme.surface)
        .border_1()
        .border_color(theme.border_strong)
        .shadow_md()
        .text_size(px(12.))
        .text_color(theme.text)
        .child(label)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_lands_past_the_middle_of_another() {
        // Rows of 24, 1 apart; the third has subfolders open below it.
        let blocks = [(0.0, 24.0), (25.0, 49.0), (50.0, 150.0), (151.0, 175.0)];
        assert_eq!(landing(&blocks, 1, 30.0), None);
        // Over the near half of its neighbours it would stay in place.
        assert_eq!(landing(&blocks, 1, 13.0), None);
        assert_eq!(landing(&blocks, 1, 99.0), None);
        assert_eq!(landing(&blocks, 1, 11.0), Some(0));
        assert_eq!(landing(&blocks, 1, 101.0), Some(3));
        // Above the first and below the last row.
        assert_eq!(landing(&blocks, 1, -20.0), Some(0));
        assert_eq!(landing(&blocks, 1, 190.0), Some(4));
        assert_eq!(landing(&blocks, 0, -20.0), None);
        assert_eq!(landing(&blocks, 3, 190.0), None);
    }

    fn layout() -> Layout<&'static str> {
        let row = |y: f32| Bounds::new(point(px(0.), px(y)), size(px(220.), px(24.)));
        Layout {
            keys: vec!["a", "b", "c"],
            blocks: vec![row(100.), row(125.), row(150.)],
            visible: Bounds::new(point(px(0.), px(100.)), size(px(220.), px(74.))),
            lead: 0.0,
        }
    }

    #[test]
    fn letting_go_away_from_the_section_moves_nothing() {
        let layout = layout();
        assert_eq!(layout.landing(&"c", point(px(100.), px(90.))), Some(0));
        assert_eq!(layout.landing(&"c", point(px(100.), px(60.))), None);
        assert_eq!(layout.landing(&"a", point(px(100.), px(190.))), Some(3));
        assert_eq!(layout.landing(&"a", point(px(100.), px(220.))), None);
        assert_eq!(layout.landing(&"a", point(px(400.), px(170.))), None);
        // A row that has gone meanwhile has nowhere to go.
        assert_eq!(layout.landing(&"d", point(px(100.), px(90.))), None);
    }

    #[test]
    fn the_line_runs_between_the_rows() {
        let mut layout = layout();
        let top = |l: &Layout<_>, edge| l.line(edge).map(|l| f32::from(l.top()));
        assert_eq!(top(&layout, 0), Some(99.0));
        assert_eq!(top(&layout, 1), Some(123.5));
        assert_eq!(top(&layout, 3), Some(173.0));
        // Sections: in the space above their titles.
        layout.lead = 16.0;
        assert_eq!(top(&layout, 0), Some(107.0));
        assert_eq!(top(&layout, 1), Some(131.5));
        assert_eq!(top(&layout, 3), Some(181.0));
        layout.blocks.clear();
        assert_eq!(top(&layout, 0), None);
    }
}
