//! Sideways scrolling of the List view when its columns are wider than the
//! pane (spec 12 "Horizontal scrolling"): a mostly horizontal gesture
//! (|dx| > 1.5 × |dy|) or ⇧ + wheel moves header and rows together, any
//! other gesture scrolls vertically only. A 12 px track with an 8 px thumb
//! runs along the bottom; drag the thumb, or press the track to jump.

use gpui::{
    canvas, div, prelude::*, px, AnyElement, Context, DispatchPhase, HitboxBehavior, IntoElement,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, ScrollWheelEvent,
};

use super::columns::Fitted;
use super::Listing;
use crate::theme::Colors;

const TRACK_HEIGHT: f32 = 12.0;
const THUMB_HEIGHT: f32 = 8.0;
const MIN_THUMB: f32 = 28.0;
/// How much more horizontal than vertical a gesture must be to go sideways.
const HORIZONTAL_BIAS: f32 = 1.5;

#[derive(Clone, Copy, Debug)]
pub(super) struct ThumbDrag {
    start_mouse: Pixels,
    /// Scrolled distance (positive) when the drag started.
    start_scrolled: f32,
}

/// How far the columns overflow the list, in px (0 when they fit).
pub(super) fn overflow(this: &Listing, fitted: &Fitted) -> f32 {
    let width = f32::from(this.measured_width());
    if width <= 0.0 {
        return 0.0;
    }
    (fitted.row_width() - width).max(0.0)
}

/// Whether a wheel delta scrolls sideways.
pub(super) fn is_horizontal(dx: f32, dy: f32, shift: bool) -> bool {
    shift || dx.abs() > dy.abs() * HORIZONTAL_BIAS
}

/// Routes wheel gestures over the list while the columns overflow: sideways
/// ones move the columns, the others only scroll vertically.
pub(super) fn wheel_router(
    this: &Listing,
    overflow: f32,
    cx: &mut Context<Listing>,
) -> impl IntoElement {
    let listing = cx.entity().downgrade();
    let scroll = this.scroll.clone();
    canvas(
        |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
        move |_, hitbox, window, _| {
            if overflow <= 0.0 {
                return;
            }
            window.on_mouse_event(move |event: &ScrollWheelEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture || !hitbox.should_handle_scroll(window) {
                    return;
                }
                let delta = event.delta.pixel_delta(window.line_height());
                let (dx, dy) = (f32::from(delta.x), f32::from(delta.y));
                let handle = scroll.0.borrow().base_handle.clone();
                let mut offset = handle.offset();
                if is_horizontal(dx, dy, event.modifiers.shift) {
                    let step = if dx == 0.0 { dy } else { dx };
                    offset.x = px((f32::from(offset.x) + step).clamp(-overflow, 0.0));
                } else {
                    let max_y = f32::from(handle.max_offset().height);
                    offset.y = px((f32::from(offset.y) + dy).clamp(-max_y, 0.0));
                }
                handle.set_offset(offset);
                cx.stop_propagation();
                listing.update(cx, |_, cx| cx.notify()).ok();
            });
        },
    )
    .absolute()
    .size_full()
}

/// The horizontal scrollbar under the list, while the columns overflow.
pub(super) fn render_bar(
    this: &mut Listing,
    overflow: f32,
    theme: &Colors,
    cx: &mut Context<Listing>,
) -> Option<AnyElement> {
    // Compared lists are equally high, so that they scroll together.
    if overflow <= 0.0 || this.is_compared() {
        this.views.hscroll_drag = None;
        return None;
    }
    let width = f32::from(this.measured_width());
    let thumb = (width * width / (width + overflow)).clamp(MIN_THUMB.min(width), width);
    let track = (width - thumb).max(1.0);
    let (scrolled, list_left) = {
        let state = this.scroll.0.borrow();
        let handle = &state.base_handle;
        (-f32::from(handle.offset().x), handle.bounds().origin.x)
    };
    let left = (scrolled / overflow).clamp(0.0, 1.0) * track;
    let dragging = this.views.hscroll_drag.is_some();
    let color = if dragging {
        theme.scrollbar_thumb_active
    } else {
        theme.scrollbar_thumb
    };
    let hover = theme.scrollbar_thumb_hover;
    let ratio = overflow / track;

    let thumb_el = div()
        .id("listing-hscroll-thumb")
        .absolute()
        .left(px(left))
        .bottom(px(2.))
        .w(px(thumb))
        .h(px(THUMB_HEIGHT))
        .rounded_full()
        .bg(color)
        .when(!dragging, |d| d.hover(move |s| s.bg(hover)))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                cx.stop_propagation();
                this.views.hscroll_drag = Some(ThumbDrag {
                    start_mouse: event.position.x,
                    start_scrolled: scrolled,
                });
                cx.notify();
            }),
        );

    let tracker = dragging.then(|| {
        let listing = cx.entity().downgrade();
        canvas(
            |_, _, _| (),
            move |_, _, window, _| {
                let on_move = listing.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, _, _, cx| {
                    on_move
                        .update(cx, |this, cx| {
                            let Some(drag) = this.views.hscroll_drag else {
                                return;
                            };
                            let dx = f32::from(event.position.x - drag.start_mouse) * ratio;
                            let x = (drag.start_scrolled + dx).clamp(0.0, overflow);
                            let handle = &this.scroll.0.borrow().base_handle;
                            handle.set_offset(gpui::point(px(-x), handle.offset().y));
                            cx.notify();
                        })
                        .ok();
                });
                let on_up = listing.clone();
                window.on_mouse_event(move |_: &MouseUpEvent, _, _, cx| {
                    on_up
                        .update(cx, |this, cx| {
                            if this.views.hscroll_drag.take().is_some() {
                                cx.notify();
                            }
                        })
                        .ok();
                });
            },
        )
        .absolute()
        .size_full()
    });

    Some(
        div()
            .id("listing-hscroll")
            .relative()
            .flex_none()
            .w_full()
            .h(px(TRACK_HEIGHT))
            .bg(theme.background)
            // Pressing the track jumps the thumb's centre to the pointer and
            // keeps dragging.
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                    let pointer = f32::from(event.position.x - list_left);
                    let x = ((pointer - thumb / 2.0) / track * overflow).clamp(0.0, overflow);
                    {
                        let handle = &this.scroll.0.borrow().base_handle;
                        handle.set_offset(gpui::point(px(-x), handle.offset().y));
                    }
                    this.views.hscroll_drag = Some(ThumbDrag {
                        start_mouse: event.position.x,
                        start_scrolled: x,
                    });
                    cx.notify();
                }),
            )
            .child(thumb_el)
            .children(tracker)
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mostly_horizontal_gestures_go_sideways() {
        assert!(is_horizontal(10.0, 2.0, false));
        assert!(!is_horizontal(10.0, 8.0, false));
        assert!(!is_horizontal(0.0, 5.0, false));
        assert!(is_horizontal(0.0, 5.0, true));
    }
}
