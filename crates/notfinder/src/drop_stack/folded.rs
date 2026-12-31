//! The folded Drop Stack: one line with the number of files on it, which
//! takes drops. While the pointer is over it, the panel with the groups is
//! open beside it (spec 43, "Folded"). The rules for that are in `hover.rs`;
//! here are what they need to know, the timer, and how it is drawn.
//!
//! The panel isn't an overlay of the workspace: it takes no focus, and a
//! click elsewhere goes where it is aimed.

use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use gpui::{
    anchored, canvas, deferred, div, point, prelude::*, px, AnyElement, App, Bounds, Context,
    Corner, DispatchPhase, Div, Entity, EventEmitter, FontWeight, MouseDownEvent, MouseExitEvent,
    MouseMoveEvent, Pixels, Point, Stateful, Subscription, Task, Window,
};
use nf_core::ops::journal::items;
use nf_i18n::{tf, tr};

use super::hover::{Around, Hover, Layout};
use super::panel::{Panel, Place, FOLD_KEY};
use super::{popover, store};
use crate::sidebar::triangle;
use crate::theme::ActiveTheme;
use crate::ui::menu::text_width;
use crate::workspace::overlays;

/// Space between the sidebar's border and the panel.
const GAP: f32 = 9.;
/// The panel's lower edge is this far above the section's.
const RISE: f32 = 6.;
/// Kept free around the panel in a window that is too small for it.
const MARGIN: f32 = 8.;

/// What the line's border, margins, triangle and gaps take of its width.
const LINE_REST: f32 = 47.;

/// One of the panel's own menus was opened.
pub(super) struct MenuOpened;

impl EventEmitter<MenuOpened> for Panel {}

/// The part of the sidebar's [`Panel`] that is about the folded section.
#[derive(Default)]
pub(super) struct Folded {
    hover: Hover,
    layout: Rc<Cell<Layout>>,
    beside: Option<Beside>,
    timer: Option<(Instant, Task<()>)>,
}

/// The panel while it is open.
struct Beside {
    panel: Entity<Panel>,
    _menus: Subscription,
    _esc: Subscription,
}

impl Panel {
    fn around(&self, window: &Window, cx: &App) -> Around {
        Around {
            something_to_show: self.folded(cx) && !store::stack_of(cx).is_empty(),
            active: window.is_window_active(),
            dragging: cx.has_active_drag() || store::drag(cx).is_some(),
            overlay: overlays::overlay_open_in(window, cx),
        }
    }

    /// Whether the panel is open beside the folded section.
    pub fn is_open_beside(&self) -> bool {
        self.folded.hover.is_open()
    }

    /// Close the panel beside the folded section, if it is open.
    pub fn close_beside(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.folded.hover.close(self.folded.layout.get());
        self.follow_hover(window, cx);
    }

    /// Every frame: the stack, the window or a drag may have changed.
    pub(super) fn look_around(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let around = self.around(window, cx);
        let layout = self.folded.layout.get();
        self.folded.hover.look(around, layout, Instant::now());
        self.follow_hover(window, cx);
    }

    fn pointer_moved(
        &mut self,
        at: Option<Point<Pixels>>,
        pressed: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let around = self.around(window, cx);
        let layout = self.folded.layout.get();
        let now = Instant::now();
        self.folded.hover.moved(at, pressed, around, layout, now);
        self.follow_hover(window, cx);
    }

    /// Bring the panel and the timer in line with what `hover` says.
    fn follow_hover(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let open = self.folded.hover.is_open();
        if open != self.folded.beside.is_some() {
            self.folded.beside = open.then(|| Beside::new(window, cx));
            if !open {
                let layout = self.folded.layout.get();
                self.folded.layout.set(Layout {
                    panel: None,
                    ..layout
                });
                overlays::note_floating(window, None, cx);
            }
            cx.notify();
        }
        let due = self.folded.hover.due();
        if due == self.folded.timer.as_ref().map(|(at, _)| *at) {
            return;
        }
        self.folded.timer = due.map(|due| {
            let wait = due.saturating_duration_since(Instant::now());
            let task = cx.spawn_in(window, async move |this, cx| {
                cx.background_executor().timer(wait).await;
                this.update_in(cx, |this, window, cx| {
                    this.folded.timer = None;
                    this.folded.hover.pass(Instant::now().max(due));
                    this.follow_hover(window, cx);
                })
                .ok();
            });
            (due, task)
        });
    }

    /// The line: "▸ DROP STACK   9 items".
    pub(super) fn folded_line(
        &self,
        count: usize,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let theme = cx.theme().clone();
        let open = self.is_open_beside();
        let dropping = self.dropping(cx);
        let title = tr("Drop Stack").to_uppercase();
        // The title is a bit wider than measured, as it is bold.
        let room = self.width - LINE_REST - 1.1 * text_width(&title, 11., window);
        let (titled, text) = line_text(dropping, count, |text| {
            text_width(text, 11.5, window) <= room
        });
        let color = if dropping.is_none() && count == 0 {
            theme.text_muted
        } else {
            theme.text
        };
        let id = "drop-stack-header";
        let line = div()
            .id(id)
            .group(id)
            .flex()
            .items_center()
            .gap(px(4.))
            .mx(px(6.))
            .mt(px(4.))
            .p(px(6.))
            .rounded(px(6.))
            .text_size(px(11.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme.sidebar_heading)
            .cursor_pointer()
            .hover(|s| s.bg(theme.sidebar_hover))
            .when(open, |d| d.bg(theme.sidebar_hover).text_color(theme.text))
            .child(div().flex_none().w(px(10.)).child(triangle(
                0.,
                if open {
                    theme.text
                } else {
                    theme.sidebar_heading
                },
                id.into(),
                theme.text,
            )))
            .when(titled, |d| d.child(Self::title()))
            // Not `ml_auto` on the count: the gaps would be gone.
            .child(div().flex_1())
            .child(
                div()
                    .flex_none()
                    .text_size(px(11.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(color)
                    .child(text),
            )
            .on_click(cx.listener(|this, _, window, cx| {
                this.close_beside(window, cx);
                crate::prefs::update(cx, |p| p.sidebar.toggle_collapsed(FOLD_KEY));
            }));
        // With files on it, the panel says more.
        if count > 0 {
            return line;
        }
        let mut hint = tr("Drop files here").to_string();
        if let Some(key) = crate::keymap::display_binding("stack.add", cx) {
            hint = format!("{hint}\n{}", tf!("or press {key}"));
        }
        line.tooltip(crate::ui::tooltip(hint))
    }

    /// Invisible: measures the folded section it is in, and follows the
    /// pointer everywhere in the window, also where something covers it.
    pub(super) fn pointer_watch(&self, cx: &Context<Self>) -> impl IntoElement {
        let layout = self.folded.layout.clone();
        let panel = cx.weak_entity();
        canvas(
            move |line, _, _| {
                layout.set(Layout {
                    line,
                    ..layout.get()
                })
            },
            move |_, _, window, _| {
                let this = panel.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture {
                        let (at, pressed) = (event.position, event.pressed_button.is_some());
                        this.update(cx, |this, cx| {
                            this.pointer_moved(Some(at), pressed, window, cx)
                        })
                        .ok();
                    }
                });
                let this = panel.clone();
                window.on_mouse_event(move |_: &MouseExitEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture {
                        this.update(cx, |this, cx| this.pointer_moved(None, false, window, cx))
                            .ok();
                    }
                });
                window.on_mouse_event(move |_: &MouseDownEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture {
                        panel
                            .update(cx, |this, cx| {
                                this.folded.hover.pressed(this.folded.layout.get());
                                this.follow_hover(window, cx);
                            })
                            .ok();
                    }
                });
            },
        )
        .absolute()
        .inset_0()
    }

    /// The panel beside the section, while it is open.
    pub(super) fn beside(&self, cx: &App) -> Option<AnyElement> {
        let beside = self.folded.beside.as_ref()?;
        let layout = self.folded.layout.clone();
        let measure = canvas(
            move |bounds: Bounds<Pixels>, window, cx| {
                layout.set(Layout {
                    panel: Some(bounds),
                    ..layout.get()
                });
                overlays::note_floating(window, Some(bounds), cx);
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0();
        let panel = anchored()
            .anchor(Corner::BottomLeft)
            .offset(point(px(GAP), px(-RISE)))
            .snap_to_window_with_margin(px(MARGIN))
            .child(popover::frame(beside.panel.clone(), cx).child(measure));
        // At the lower right corner of the section.
        let corner = div().absolute().right_0().bottom_0().size_0();
        Some(corner.child(deferred(panel)).into_any_element())
    }
}

/// Whether the line has its title, and what it says after it. When both
/// don't fit, what a drop would do comes before the title, and a number is
/// enough of a count.
fn line_text(dropping: Option<usize>, count: usize, fits: impl Fn(&str) -> bool) -> (bool, String) {
    let text = match dropping {
        Some(n) => tf!("Add {}", items(n)),
        None if count == 0 => tr("Empty").to_string(),
        None => items(count),
    };
    match dropping {
        _ if fits(&text) => (true, text),
        Some(_) => (false, text),
        None if count == 0 => (true, text),
        None => (true, count.to_string()),
    }
}

impl Beside {
    fn new(window: &Window, cx: &mut Context<Panel>) -> Self {
        let panel = cx.new(|_| Panel::new(Place::Beside));
        let menus = cx.subscribe(&panel, |this, _, _: &MenuOpened, _| {
            this.folded.hover.menu_opened();
        });
        let (this, own_window) = (cx.weak_entity(), window.window_handle());
        // Before anything else, as the focus is elsewhere: this Esc is for
        // the panel, not for the selection in the list. A menu goes first.
        let esc = cx.intercept_keystrokes(move |event, window, cx| {
            let key = &event.keystroke;
            if key.key != "escape"
                || key.modifiers.modified()
                || window.window_handle() != own_window
                || overlays::overlay_open_in(window, cx)
            {
                return;
            }
            // Later: this subscription ends with the panel.
            let this = this.clone();
            window.defer(cx, move |window, cx| {
                this.update(cx, |this, cx| this.close_beside(window, cx))
                    .ok();
            });
            cx.stop_propagation();
        });
        Beside {
            panel,
            _menus: menus,
            _esc: esc,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_says_what_fits() {
        let line = |dropping, count, chars| {
            line_text(dropping, count, |text| text.chars().count() <= chars)
        };
        assert_eq!(line(None, 9, 20), (true, "9 items".into()));
        assert_eq!(line(None, 1, 20), (true, "1 item".into()));
        assert_eq!(line(None, 0, 20), (true, "Empty".into()));
        assert_eq!(line(Some(4), 9, 20), (true, "Add 4 items".into()));
        // In a narrow sidebar.
        assert_eq!(line(None, 1234, 7), (true, "1234".into()));
        assert_eq!(line(None, 0, 4), (true, "Empty".into()));
        assert_eq!(line(Some(4), 9, 7), (false, "Add 4 items".into()));
    }
}
