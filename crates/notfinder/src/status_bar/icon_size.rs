//! The slider for the icon size at the right end of the status bar, while
//! the active tab is in Icon view (spec 14 "Icon size slider"). Drag it or
//! click somewhere on it; a double-click goes back to the default size.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    canvas, div, prelude::*, px, App, Bounds, Context, DispatchPhase, IntoElement, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Window,
};

use super::StatusBar;
use crate::listing::ViewMode;
use crate::prefs::ListingPrefs;
use crate::theme::ActiveTheme;

const WIDTH: f32 = 96.0;
const TRACK: f32 = 3.0;
const KNOB: f32 = 11.0;
/// How far the knob's middle moves.
const TRAVEL: f32 = WIDTH - KNOB;

#[derive(Default)]
pub(super) struct Slider {
    /// Where it was drawn in the last frame.
    bounds: Rc<Cell<Bounds<Pixels>>>,
    /// While dragging: how far from the knob's middle it was grabbed.
    grabbed: Option<f32>,
}

/// Where the middle of the knob is for `size`, from the slider's left edge.
fn knob_at(size: u16) -> f32 {
    let (min, max) = (ListingPrefs::ICON_SIZE_MIN, ListingPrefs::ICON_SIZE_MAX);
    let size = size.clamp(min, max);
    KNOB / 2.0 + TRAVEL * (size - min) as f32 / (max - min) as f32
}

/// The icon size for a knob whose middle is at `x`, in whole steps.
fn size_at(x: f32) -> u16 {
    let (min, max) = (ListingPrefs::ICON_SIZE_MIN, ListingPrefs::ICON_SIZE_MAX);
    let step = ListingPrefs::ICON_SIZE_STEP;
    let share = ((x - KNOB / 2.0) / TRAVEL).clamp(0.0, 1.0);
    let steps = (share * ((max - min) / step) as f32).round() as u16;
    min + steps * step
}

/// How far from the knob's middle a press at `x` grabs it. A press beside
/// it brings the knob there.
fn grab(x: f32, size: u16) -> f32 {
    let from_middle = x - knob_at(size);
    if from_middle.abs() <= KNOB / 2.0 {
        from_middle
    } else {
        0.0
    }
}

impl StatusBar {
    /// The active tab's icon size, if it is in Icon view.
    fn icon_size(&self, cx: &App) -> Option<u16> {
        let listing = self.listing.as_ref()?.read(cx);
        (listing.view_mode() == ViewMode::Icons).then(|| listing.icon_size())
    }

    fn set_icon_size(&mut self, size: u16, cx: &mut Context<Self>) {
        if let Some(listing) = &self.listing {
            listing.update(cx, |l, cx| l.set_icon_size(size, cx));
        }
    }

    fn press_slider(&mut self, event: &MouseDownEvent, cx: &mut Context<Self>) {
        let Some(size) = self.icon_size(cx) else {
            return;
        };
        if event.click_count == 2 {
            self.slider.grabbed = None;
            self.set_icon_size(ListingPrefs::ICON_SIZE_DEFAULT, cx);
            crate::prefs::save(cx);
            return;
        }
        let x = f32::from(event.position.x - self.slider.bounds.get().left());
        self.slider.grabbed = Some(grab(x, size));
        self.drag_slider(event.position.x, cx);
        cx.notify();
    }

    fn drag_slider(&mut self, x: Pixels, cx: &mut Context<Self>) {
        let Some(grabbed) = self.slider.grabbed else {
            return;
        };
        let x = f32::from(x - self.slider.bounds.get().left());
        self.set_icon_size(size_at(x - grabbed), cx);
    }

    fn release_slider(&mut self, cx: &mut Context<Self>) {
        if self.slider.grabbed.take().is_some() {
            crate::prefs::save(cx);
            cx.notify();
        }
    }

    pub(super) fn render_slider(&mut self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let Some(size) = self.icon_size(cx) else {
            // Another view or tab, by a shortcut in the middle of a drag.
            self.release_slider(cx);
            return None;
        };
        let theme = cx.theme();
        let (track, knob, active) = (theme.border_strong, theme.text_muted, theme.text);
        let dragging = self.slider.grabbed.is_some();
        let keys = ["preview.zoom_out", "preview.zoom_in"]
            .map(|id| crate::keymap::display_binding(id, cx).unwrap_or_default());
        let tip = nf_i18n::tf!("Icon size  {}", keys.join(" "));
        Some(
            div()
                .id("icon-size")
                .group("icon-size")
                .flex_none()
                .relative()
                .w(px(WIDTH))
                .h_full()
                .child(self.track_slider(cx))
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .top(px((f32::from(super::HEIGHT) - 1.0 - TRACK) / 2.0))
                        .h(px(TRACK))
                        .rounded_full()
                        .bg(track),
                )
                .child(
                    div()
                        .absolute()
                        .left(px(knob_at(size) - KNOB / 2.0))
                        .top(px((f32::from(super::HEIGHT) - 1.0 - KNOB) / 2.0))
                        .size(px(KNOB))
                        .rounded_full()
                        .bg(if dragging { active } else { knob })
                        .group_hover("icon-size", move |s| s.bg(active)),
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, event, _, cx| this.press_slider(event, cx)),
                )
                .tooltip(crate::ui::tooltip(tip)),
        )
    }

    /// Notes where the slider is, and follows the pointer through the whole
    /// window while the knob is held.
    fn track_slider(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let bounds = self.slider.bounds.clone();
        let dragging = self.slider.grabbed.is_some();
        let bar = cx.entity().downgrade();
        canvas(
            move |now, _, _| bounds.set(now),
            move |_, _, window: &mut Window, _| {
                if !dragging {
                    return;
                }
                let on_move = bar.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase != DispatchPhase::Capture {
                        return;
                    }
                    on_move
                        .update(cx, |this, cx| {
                            // The button came up where we couldn't see it.
                            if event.pressed_button != Some(MouseButton::Left) {
                                this.release_slider(cx);
                            } else {
                                this.drag_slider(event.position.x, cx);
                            }
                        })
                        .ok();
                });
                window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture {
                        bar.update(cx, |this, cx| this.release_slider(cx)).ok();
                    }
                });
            },
        )
        .absolute()
        .size_full()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_knob_is_where_its_size_is() {
        let sizes = (ListingPrefs::ICON_SIZE_MIN..=ListingPrefs::ICON_SIZE_MAX)
            .step_by(ListingPrefs::ICON_SIZE_STEP as usize);
        for size in sizes {
            assert_eq!(size_at(knob_at(size)), size);
        }
    }

    #[test]
    fn the_knob_stays_on_the_track() {
        assert_eq!(knob_at(32), KNOB / 2.0);
        assert_eq!(knob_at(128), WIDTH - KNOB / 2.0);
        // Dragged past the ends, even out of the window.
        assert_eq!(size_at(-400.0), 32);
        assert_eq!(size_at(9000.0), 128);
    }

    #[test]
    fn sizes_are_whole_steps() {
        for x in 0..=WIDTH as i32 {
            let size = size_at(x as f32);
            assert_eq!(size % ListingPrefs::ICON_SIZE_STEP, 0, "{size} at {x}");
        }
    }

    #[test]
    fn grabbing_the_knob_off_centre_does_not_move_it() {
        for off in [-5.0, 0.0, 4.0] {
            let press = knob_at(52) + off;
            assert_eq!(size_at(press - grab(press, 52)), 52);
        }
        // Beside it, the knob comes to the pointer.
        let press = knob_at(100);
        assert_eq!(size_at(press - grab(press, 52)), 100);
    }
}
