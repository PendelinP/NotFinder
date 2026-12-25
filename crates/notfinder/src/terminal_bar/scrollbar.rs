//! The scrollbar of the history (spec 16 "Scrolling"): a thumb on the right
//! while there is more output than fits; drag it to scroll.

use gpui::{
    canvas, div, point, prelude::*, px, AnyElement, Context, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ScrollHandle,
};

use super::TerminalBar;
use crate::theme::ActiveTheme;

const WIDTH: f32 = 8.0;
const MIN_THUMB: f32 = 28.0;

/// Where the history is scrolled, in px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Position {
    /// The height of what is visible.
    pub viewport: f32,
    /// How far it can scroll; 0 when everything fits.
    pub max: f32,
    /// How far it is scrolled down, 0 to `max`.
    pub scrolled: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Thumb {
    top: f32,
    height: f32,
    /// How far the text moves per px the thumb is dragged.
    ratio: f32,
}

/// The thumb being dragged.
#[derive(Clone, Copy, Debug)]
pub struct ThumbDrag {
    start_mouse: f32,
    start_scrolled: f32,
}

impl Position {
    /// As of the last layout.
    pub fn of(scroll: &ScrollHandle) -> Self {
        Position {
            viewport: f32::from(scroll.bounds().size.height),
            max: f32::from(scroll.max_offset().height),
            scrolled: -f32::from(scroll.offset().y),
        }
    }

    /// Showing the last line. Exact but for rounding: a slow scroll up
    /// starts with less than a px, and must not be pulled back down.
    pub fn at_end(self) -> bool {
        self.scrolled >= self.max - 0.01
    }

    fn thumb(self) -> Option<Thumb> {
        if self.max <= 1.0 || self.viewport <= 0.0 {
            return None;
        }
        let height = (self.viewport * self.viewport / (self.viewport + self.max))
            .max(MIN_THUMB)
            .min(self.viewport);
        let track = self.viewport - height;
        Some(Thumb {
            top: (self.scrolled / self.max).clamp(0.0, 1.0) * track,
            height,
            ratio: self.max / track.max(1.0),
        })
    }

    /// How far to scroll when the thumb held by `drag` is at `mouse`.
    fn dragged(self, drag: ThumbDrag, mouse: f32) -> f32 {
        let ratio = self.thumb().map_or(0.0, |t| t.ratio);
        (drag.start_scrolled + (mouse - drag.start_mouse) * ratio).clamp(0.0, self.max)
    }
}

pub fn render(this: &TerminalBar, cx: &mut Context<TerminalBar>) -> AnyElement {
    let position = Position::of(&this.scroll);
    let dragging = this.thumb_drag.is_some();
    let theme = cx.theme();
    let hover = theme.scrollbar_thumb_hover;
    let color = if dragging {
        theme.scrollbar_thumb_active
    } else {
        theme.scrollbar_thumb
    };
    let thumb = position.thumb().map(|thumb| {
        div()
            .id("terminal-scrollbar")
            .absolute()
            .top(px(thumb.top))
            .right(px(2.))
            .w(px(WIDTH))
            .h(px(thumb.height))
            .rounded_full()
            // The text below it doesn't take the click.
            .occlude()
            .bg(color)
            .when(!dragging, |d| d.hover(move |s| s.bg(hover)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                    this.thumb_drag = Some(ThumbDrag {
                        start_mouse: f32::from(event.position.y),
                        start_scrolled: position.scrolled,
                    });
                    cx.stop_propagation();
                    cx.notify();
                }),
            )
    });

    // The size of the text is only known once it is laid out: draw the thumb
    // again when it isn't what this frame started from.
    let scroll = this.scroll.clone();
    let settle = canvas(
        move |_, window, _| {
            if Position::of(&scroll) != position {
                window.request_animation_frame();
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .size_full();

    let tracker = dragging.then(|| {
        let bar = cx.entity().downgrade();
        canvas(
            |_, _, _| (),
            move |_, _, window, _| {
                let on_move = bar.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, _, _, cx| {
                    on_move
                        .update(cx, |this, cx| {
                            let Some(drag) = this.thumb_drag else {
                                return;
                            };
                            let mouse = f32::from(event.position.y);
                            let y = Position::of(&this.scroll).dragged(drag, mouse);
                            this.scroll
                                .set_offset(point(this.scroll.offset().x, px(-y)));
                            cx.notify();
                        })
                        .ok();
                });
                let on_up = bar.clone();
                window.on_mouse_event(move |_: &MouseUpEvent, _, _, cx| {
                    on_up
                        .update(cx, |this, cx| {
                            if this.thumb_drag.take().is_some() {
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

    div()
        .absolute()
        .inset_0()
        .children(thumb)
        .child(settle)
        .children(tracker)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(viewport: f32, max: f32, scrolled: f32) -> Position {
        Position {
            viewport,
            max,
            scrolled,
        }
    }

    #[test]
    fn no_thumb_while_everything_fits() {
        assert_eq!(at(140.0, 0.0, 0.0).thumb(), None);
        assert_eq!(at(140.0, 0.4, 0.0).thumb(), None);
        // Before the first layout.
        assert_eq!(at(0.0, 0.0, 0.0).thumb(), None);
    }

    #[test]
    fn the_thumb_shows_how_much_is_visible_and_where() {
        // A quarter of the text is visible.
        let top = at(200.0, 600.0, 0.0).thumb().unwrap();
        assert_eq!((top.top, top.height), (0.0, 50.0));
        let middle = at(200.0, 600.0, 300.0).thumb().unwrap();
        assert_eq!((middle.top, middle.height), (75.0, 50.0));
        let end = at(200.0, 600.0, 600.0).thumb().unwrap();
        assert_eq!(end.top + end.height, 200.0);
    }

    #[test]
    fn the_thumb_stays_big_enough_to_grab() {
        // 400 lines in the smallest history.
        let thumb = at(60.0, 7700.0, 7700.0).thumb().unwrap();
        assert_eq!(thumb.height, 28.0);
        assert_eq!(thumb.top + thumb.height, 60.0);
        // Never taller than the history itself.
        assert_eq!(at(20.0, 500.0, 0.0).thumb().unwrap().height, 20.0);
    }

    #[test]
    fn dragging_the_thumb_scrolls_from_end_to_end() {
        let position = at(200.0, 600.0, 0.0);
        let drag = ThumbDrag {
            start_mouse: 510.0,
            start_scrolled: 0.0,
        };
        assert_eq!(position.dragged(drag, 510.0), 0.0);
        // The track is 150 px long.
        assert_eq!(position.dragged(drag, 585.0), 300.0);
        assert_eq!(position.dragged(drag, 660.0), 600.0);
        // Past the ends.
        assert_eq!(position.dragged(drag, 2000.0), 600.0);
        assert_eq!(position.dragged(drag, 0.0), 0.0);
    }

    #[test]
    fn follows_the_end_only_from_the_end() {
        assert!(at(200.0, 600.0, 600.0).at_end());
        assert!(at(200.0, 0.0, 0.0).at_end());
        assert!(!at(200.0, 600.0, 599.5).at_end());
        assert!(!at(200.0, 600.0, 0.0).at_end());
    }
}
