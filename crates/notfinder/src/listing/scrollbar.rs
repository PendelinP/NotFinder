//! The overlay scrollbar of the List view (spec 12 "Scrolling"): an 8 px
//! thumb that shows while scrolling and for 1 s after, then fades out over
//! 0.35 s; it can be dragged.

use std::time::{Duration, Instant};

use gpui::{
    canvas, div, point, prelude::*, px, AnyElement, Context, MouseButton, MouseMoveEvent,
    MouseUpEvent, Pixels, Task, Window,
};

use super::Listing;
use crate::theme::ActiveTheme;

const VISIBLE_FOR: Duration = Duration::from_millis(1000);
const FADE: Duration = Duration::from_millis(350);
const MIN_THUMB: f32 = 28.0;

#[derive(Default)]
pub(super) struct ScrollbarState {
    last_offset: Option<Pixels>,
    last_activity: Option<Instant>,
    drag: Option<Drag>,
    fade_task: Option<Task<()>>,
}

#[derive(Clone, Copy)]
struct Drag {
    start_mouse: Pixels,
    start_scroll: Pixels,
}

impl ScrollbarState {
    /// Show the scrollbar (keyboard moves, reveals).
    pub fn flash(&mut self) {
        self.last_activity = Some(Instant::now());
    }

    fn opacity(&self) -> f32 {
        if self.drag.is_some() {
            return 1.0;
        }
        let Some(at) = self.last_activity else {
            return 0.0;
        };
        let elapsed = at.elapsed();
        if elapsed < VISIBLE_FOR {
            1.0
        } else {
            1.0 - ((elapsed - VISIBLE_FOR).as_secs_f32() / FADE.as_secs_f32()).min(1.0)
        }
    }
}

pub(super) fn render(
    this: &mut Listing,
    window: &mut Window,
    cx: &mut Context<Listing>,
) -> Option<AnyElement> {
    let (offset, max, viewport) = {
        let state = this.scroll.0.borrow();
        let handle = &state.base_handle;
        (
            handle.offset().y,
            handle.max_offset().height,
            handle.bounds().size.height,
        )
    };
    let bar = &mut this.scrollbar;
    if bar.last_offset != Some(offset) {
        if bar.last_offset.is_some() {
            bar.flash();
        }
        bar.last_offset = Some(offset);
    }
    if max <= px(0.) || viewport <= px(0.) {
        return None;
    }
    let opacity = bar.opacity();
    if opacity <= 0.0 {
        return None;
    }
    // Keep frames coming while fading; otherwise wake up when the fade starts.
    if opacity < 1.0 {
        window.request_animation_frame();
    } else if bar.drag.is_none() {
        let wait = bar
            .last_activity
            .map(|t| VISIBLE_FOR.saturating_sub(t.elapsed()))
            .unwrap_or_default();
        bar.fade_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(wait + Duration::from_millis(16))
                .await;
            this.update(cx, |_, cx| cx.notify()).ok();
        }));
    }

    let viewport_f = f32::from(viewport);
    let max_f = f32::from(max);
    let thumb = (viewport_f * viewport_f / (viewport_f + max_f))
        .max(MIN_THUMB)
        .min(viewport_f);
    let track = (viewport_f - thumb).max(1.0);
    let top = (-f32::from(offset) / max_f).clamp(0.0, 1.0) * track;
    let theme = cx.theme();
    let color = if bar.drag.is_some() {
        theme.scrollbar_thumb_active
    } else {
        theme.scrollbar_thumb
    };
    let hover = theme.scrollbar_thumb_hover;
    let dragging = bar.drag.is_some();
    let ratio = max_f / track;

    let thumb_el = div()
        .id("listing-scrollbar")
        .absolute()
        .top(px(top))
        .right(px(2.))
        .w(px(8.))
        .h(px(thumb))
        .rounded_full()
        .bg(color.opacity(opacity))
        .when(!dragging, |d| d.hover(move |s| s.bg(hover)))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, event: &gpui::MouseDownEvent, _, cx| {
                cx.stop_propagation();
                let start_scroll = this.scroll.0.borrow().base_handle.offset().y;
                this.scrollbar.drag = Some(Drag {
                    start_mouse: event.position.y,
                    start_scroll,
                });
                cx.notify();
            }),
        )
        .on_click(|_, _, cx| cx.stop_propagation());

    let tracker = dragging.then(|| {
        let listing = cx.entity().downgrade();
        canvas(
            |_, _, _| (),
            move |_, _, window, _| {
                let on_move = listing.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, _, _, cx| {
                    on_move
                        .update(cx, |this, cx| {
                            let Some(drag) = this.scrollbar.drag else {
                                return;
                            };
                            let delta = f32::from(event.position.y - drag.start_mouse) * ratio;
                            let y = (f32::from(drag.start_scroll) - delta).clamp(-max_f, 0.0);
                            let handle = &this.scroll.0.borrow().base_handle;
                            handle.set_offset(point(handle.offset().x, px(y)));
                            cx.notify();
                        })
                        .ok();
                });
                let on_up = listing.clone();
                window.on_mouse_event(move |_: &MouseUpEvent, _, _, cx| {
                    on_up
                        .update(cx, |this, cx| {
                            if this.scrollbar.drag.take().is_some() {
                                this.scrollbar.flash();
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
            .absolute()
            .inset_0()
            .child(thumb_el)
            .children(tracker)
            .into_any_element(),
    )
}
