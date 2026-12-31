//! Dragging a group, or one file of it, out of the panel: a native file
//! drag like the listing's (spec 15), so it can be dropped anywhere. While
//! it runs, [`store::drag`] says which files of the stack it carries, and a
//! drop inside NotFinder becomes a delivery (`workspace/drop_stack.rs`).

use std::time::{Duration, Instant};

use gpui::{App, Context, MouseButton, MouseMoveEvent, Window};
use nf_core::drop_stack::Which;

use super::panel::{Panel, Place};
use super::store;
use crate::workspace::Workspace;

/// A press becomes a drag after this many pixels on either axis.
const DRAG_THRESHOLD: f32 = 6.;
/// Clicks right after a drag ended are not clicks.
const CLICK_GUARD: Duration = Duration::from_millis(400);

impl Panel {
    pub(super) fn mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((which, start)) = self.press.clone() else {
            return;
        };
        if event.pressed_button != Some(MouseButton::Left) {
            self.press = None;
            return;
        }
        let delta = event.position - start;
        if f32::from(delta.x).abs() < DRAG_THRESHOLD && f32::from(delta.y).abs() < DRAG_THRESHOLD {
            return;
        }
        self.press = None;
        self.start_drag(which, window, cx);
    }

    /// Drag the files of `which` that are there.
    fn start_drag(&mut self, which: Which, window: &mut Window, cx: &mut Context<Self>) {
        let paths = store::ready(cx, &which);
        let Some(view) = crate::ops::ns_view(window).filter(|_| !paths.is_empty()) else {
            return;
        };
        let (tx, rx) = futures::channel::oneshot::channel::<()>();
        // SAFETY: the window's own content view, on the main thread, while
        // a left-mouse-dragged event is being handled.
        let started = unsafe {
            nf_macos::drag::begin_file_drag(
                view,
                &paths,
                Box::new(move || {
                    let _ = tx.send(());
                }),
            )
        };
        if !started {
            return;
        }
        store::set_drag(cx, Some(store::Drag { which, paths }));
        if self.place == Place::Popover {
            // Out of the way of the panes.
            window.defer(cx, |window, cx| {
                if let Some(ws) = window.root::<Workspace>().flatten() {
                    ws.update(cx, |ws, cx| ws.dismiss_overlay(window, cx));
                }
            });
        }
        cx.spawn(async move |this, cx| {
            let _ = rx.await;
            // The popover may be gone by now, the drag state must go too.
            cx.update(|cx: &mut App| store::set_drag(cx, None)).ok();
            this.update(cx, |this, _| this.drag_ended = Some(Instant::now()))
                .ok();
        })
        .detach();
    }

    /// Whether a click should be ignored because a drag just ended.
    pub(super) fn just_dragged(&self) -> bool {
        self.drag_ended
            .is_some_and(|ended| ended.elapsed() < CLICK_GUARD)
    }
}
