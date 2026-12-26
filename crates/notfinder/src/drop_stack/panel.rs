//! The Drop Stack at the bottom of the sidebar: its header, the groups
//! (`rows.rs`), and "Move here" / "Copy here" for the current folder. It
//! takes file drops, and groups are dragged out of it (`drag_out.rs`).
//! Collapsed to the rail it is a button (`popover.rs`), which opens the
//! same panel beside it.

use std::path::PathBuf;
use std::time::Instant;

use gpui::{
    canvas, div, prelude::*, px, Action, App, Context, DispatchPhase, Div, DragMoveEvent,
    ExternalPaths, FileDropEvent, FontWeight, MouseButton, Pixels, Point, ScrollHandle, Stateful,
    Window,
};
use nf_core::drop_stack::Which;
use nf_core::entry::display_name;
use nf_core::ops::journal::items;
use nf_macos::drag::{set_drop_badge, DropBadge};

use super::{add, store};
use crate::actions::drop_stack as act;
use crate::listing::fit_text;
use crate::remote::drag::RemoteDrag;
use crate::sidebar::triangle;
use crate::theme::ActiveTheme;
use crate::workspace::Workspace;

/// The key its folded state is stored under (`collapsed_sections`).
const FOLD_KEY: &str = "drop-stack";
/// Below this width the panel leaves out what it can.
const NARROW: f32 = 190.;
/// The groups take at most this part of the window's height, then scroll.
const MAX_LIST: f32 = 0.4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// At the bottom of the sidebar.
    Sidebar,
    /// The button at the bottom of the icon rail.
    Rail,
    /// Beside the rail.
    Popover,
}

pub struct Panel {
    pub(super) place: Place,
    /// The panel's width, to cut texts off in it.
    pub(super) width: f32,
    scroll: ScrollHandle,
    /// Where the left button went down on a group or file.
    pub(super) press: Option<(Which, Point<Pixels>)>,
    pub(super) drag_ended: Option<Instant>,
    /// How many files a drag over the panel would add.
    over: Option<usize>,
}

/// Where the active tab would take a delivery: a folder on this Mac.
pub fn destination(window: &Window, cx: &App) -> Option<PathBuf> {
    let workspace = window.root::<Workspace>().flatten()?;
    workspace.read(cx).delivery_folder(cx)
}

impl Default for Panel {
    fn default() -> Self {
        Panel::new(Place::Sidebar)
    }
}

impl Panel {
    pub fn new(place: Place) -> Self {
        Panel {
            place,
            width: super::popover::WIDTH,
            scroll: ScrollHandle::new(),
            press: None,
            drag_ended: None,
            over: None,
        }
    }

    /// The sidebar is `width` wide, and collapsed to the `rail` or not.
    pub fn set_shape(&mut self, rail: bool, width: f32) {
        self.place = if rail { Place::Rail } else { Place::Sidebar };
        self.width = width;
    }

    /// Too narrow for the count in the header and the buttons' long names.
    fn is_narrow(&self) -> bool {
        self.width < NARROW
    }

    /// Dispatch a command; a popover closes first.
    pub(super) fn run(action: Box<dyn Action>, place: Place, window: &mut Window, cx: &mut App) {
        if place == Place::Popover {
            if let Some(ws) = window.root::<Workspace>().flatten() {
                ws.update(cx, |ws, cx| ws.dismiss_overlay(window, cx));
            }
        }
        window.dispatch_action(action, cx);
    }

    fn drag_move(&mut self, event: &DragMoveEvent<ExternalPaths>, cx: &mut Context<Self>) {
        let inside = event.bounds.contains(&event.event.position);
        // What is dragged out of the stack is on it already.
        let over = (inside && store::drag(cx).is_none()).then(|| event.drag(cx).paths().len());
        if inside {
            // Nothing is copied or moved, so no badge.
            set_drop_badge(DropBadge::None);
        }
        if self.over != over {
            self.over = over;
            cx.notify();
        }
    }

    fn drop_files(&mut self, paths: &ExternalPaths, cx: &mut Context<Self>) {
        self.over = None;
        cx.notify();
        if store::drag(cx).is_none() {
            add(paths.paths().to_vec(), cx);
        }
    }

    /// How many files a drop would add now.
    pub(super) fn dropping(&self, cx: &App) -> Option<usize> {
        self.over.filter(|_| cx.has_active_drag())
    }

    /// Takes file drops on `element`.
    pub(super) fn drop_target(
        &self,
        element: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        element
            .on_drag_move::<ExternalPaths>(cx.listener(|this, event, _, cx| {
                this.drag_move(event, cx);
            }))
            .on_drop::<ExternalPaths>(cx.listener(|this, paths, _, cx| {
                this.drop_files(paths, cx);
            }))
            .on_drop::<RemoteDrag>(|_, _, cx| crate::notices::show(cx, super::REMOTE))
            .child(Self::leave_watcher(cx))
    }

    /// Takes the highlight down when a drag leaves the window, which GPUI
    /// doesn't tell the elements.
    fn leave_watcher(cx: &mut Context<Self>) -> impl IntoElement {
        let panel = cx.weak_entity();
        canvas(
            |_, _, _| {},
            move |_, _, window, _| {
                window.on_mouse_event(move |event: &FileDropEvent, phase, _, cx| {
                    if phase == DispatchPhase::Bubble && matches!(event, FileDropEvent::Exited) {
                        panel
                            .update(cx, |this, cx| {
                                if this.over.take().is_some() {
                                    cx.notify();
                                }
                            })
                            .ok();
                    }
                });
            },
        )
        .absolute()
        .size_0()
    }

    fn folded(&self, cx: &App) -> bool {
        self.place == Place::Sidebar && crate::prefs::prefs(cx).sidebar.is_collapsed(FOLD_KEY)
    }

    fn header(&self, count: usize, cx: &mut Context<Self>) -> Stateful<Div> {
        let theme = cx.theme().clone();
        let place = self.place;
        let clear = (count > 0).then(|| {
            let hover = theme.text;
            div()
                .id("drop-stack-clear")
                .flex_none()
                .text_size(px(11.5))
                .font_weight(FontWeight::NORMAL)
                .text_color(theme.text_muted)
                .cursor_pointer()
                .hover(move |s| s.text_color(hover))
                .child("Clear")
                .tooltip(crate::ui::tooltip(
                    "Take everything off the Drop Stack. The files stay where they are.",
                ))
                .on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    Self::run(Box::new(act::ClearDropStack), place, window, cx);
                })
        });
        let foldable = place == Place::Sidebar;
        let folded = self.folded(cx);
        let turned = if folded { 0. } else { 1. };
        // Unfolded, the line above the buttons has the count too.
        let counted = count > 0 && (folded || !self.is_narrow());
        let id = "drop-stack-header";
        div()
            .id(id)
            .group(id)
            .flex()
            .items_center()
            .gap(px(4.))
            .px(px(12.))
            .pt(px(10.))
            .pb(px(4.))
            .text_size(px(11.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(theme.sidebar_heading)
            .when(foldable, |d| {
                d.cursor_pointer()
                    .hover(|s| s.text_color(theme.text))
                    .child(div().flex_none().w(px(10.)).child(triangle(
                        turned,
                        theme.sidebar_heading,
                        id.into(),
                        theme.text,
                    )))
                    .on_click(|_, _, cx| {
                        crate::prefs::update(cx, |p| p.sidebar.toggle_collapsed(FOLD_KEY));
                    })
            })
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .child("Drop Stack".to_uppercase()),
            )
            .when(counted, |d| d.child(badge(count, cx).ml(px(3.))))
            .child(div().flex_1())
            .children(clear)
    }

    /// What fills an empty stack, or what a drop would do.
    fn hint(&self, cx: &App) -> Div {
        let theme = cx.theme();
        let dropping = self.dropping(cx);
        let key = crate::keymap::display_binding("stack.add", cx);
        let lines = match (dropping, key) {
            (Some(n), _) => vec![format!("Add {}", items(n))],
            (None, Some(key)) => vec!["Drop files here".into(), format!("or press {key}")],
            (None, None) => vec!["Drop files here".into()],
        };
        div()
            .mt(px(4.))
            .mx(px(12.))
            .mb(px(2.))
            .px(px(8.))
            .py(px(11.))
            .flex()
            .flex_col()
            .items_center()
            .text_size(px(12.))
            .line_height(px(17.))
            .border_1()
            .border_dashed()
            .rounded(px(7.))
            .map(|d| match dropping {
                Some(_) => d.border_color(theme.accent).text_color(theme.text),
                None => d
                    .border_color(theme.border_strong)
                    .text_color(theme.text_dim),
            })
            .children(lines.into_iter().map(|line| div().truncate().child(line)))
    }

    /// "9 items → Taxes 2026" and the two buttons.
    fn deliver(&self, count: usize, window: &Window, cx: &mut Context<Self>) -> Div {
        let theme = cx.theme().clone();
        let dest = destination(window, cx);
        let ready = dest.is_some() && !store::ready(cx, &Which::All).is_empty();
        let line = div()
            .mt(px(8.))
            .mx(px(13.))
            .mb(px(6.))
            .flex()
            .gap(px(4.))
            .text_size(px(11.5))
            .line_height(px(15.))
            .text_color(theme.text_muted);
        let counted = format!("{} →", items(count));
        // About 6.2 px a character, and the margins.
        let room = self.width - 32. - 6.2 * counted.chars().count() as f32;
        let line = match (self.dropping(cx), &dest) {
            (Some(n), _) => line
                .text_color(theme.text)
                .child(format!("Add {}", items(n))),
            (None, Some(dest)) => line.child(div().flex_none().child(counted)).child(
                div()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.text)
                    .child(fit_text(display_name(dest), room, 11.5, cx)),
            ),
            (None, None) => line.child(div().truncate().child("Open a folder to deliver to")),
        };
        let place = self.place;
        let (move_here, copy_here) = match self.is_narrow() {
            true => ("Move", "Copy"),
            false => ("Move here", "Copy here"),
        };
        let button =
            |id: &'static str, label: &'static str, primary, action: fn() -> Box<dyn Action>| {
                div()
                    .id(id)
                    .flex_1()
                    .min_w_0()
                    .h(px(26.))
                    .px(px(4.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(6.))
                    .border_1()
                    .text_size(px(12.))
                    .text_color(theme.text)
                    .map(|d| match primary {
                        true => d
                            .border_color(theme.accent.opacity(0.5))
                            .bg(theme.accent.opacity(0.2)),
                        false => d.border_color(theme.border_strong).bg(theme.surface),
                    })
                    .child(div().truncate().child(label))
                    .map(|d| {
                        if !ready {
                            return d.opacity(0.45);
                        }
                        let hover = match primary {
                            true => theme.accent.opacity(0.35),
                            false => theme.hover,
                        };
                        d.cursor_pointer()
                            .hover(move |s| s.bg(hover))
                            .on_click(move |_, window, cx| Self::run(action(), place, window, cx))
                    })
            };
        div().flex_none().flex().flex_col().child(line).child(
            div()
                .mx(px(12.))
                .flex()
                .gap(px(6.))
                .child(button("drop-stack-move", move_here, true, || {
                    Box::new(act::MoveDropStackHere)
                }))
                .child(button("drop-stack-copy", copy_here, false, || {
                    Box::new(act::CopyDropStackHere)
                })),
        )
    }
}

/// A count in a rounded box.
pub(super) fn badge(count: usize, cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .flex_none()
        .px(px(6.))
        .rounded(px(9.))
        .bg(theme.hover)
        .text_color(theme.text)
        .text_size(px(11.))
        .line_height(px(16.))
        .font_weight(FontWeight::MEDIUM)
        .child(count.to_string())
}

impl Render for Panel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.place == Place::Rail {
            return self.rail_button(cx);
        }
        let theme = cx.theme().clone();
        let count = store::stack_of(cx).count();
        let folded = self.folded(cx);
        let dropping = self.dropping(cx).is_some();
        let max = window.viewport_size().height * MAX_LIST;
        let panel = div()
            .id("drop-stack")
            .relative()
            .flex_none()
            .flex()
            .flex_col()
            .pb(px(10.))
            .when(dropping, |d| {
                d.bg(theme.accent.opacity(0.15)).border_color(theme.accent)
            })
            .when(folded, |d| d.pb(px(6.)))
            .child(self.header(count, cx))
            .on_mouse_move(cx.listener(Self::mouse_move))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.press = None),
            );
        let panel = self.drop_target(panel, cx);
        if folded {
            return panel;
        }
        if count == 0 {
            return panel.child(self.hint(cx));
        }
        let groups = store::stack_of(cx).groups().to_vec();
        let rows: Vec<_> = groups
            .iter()
            .map(|group| self.group_rows(group, window, cx))
            .collect();
        panel
            .child(
                div()
                    .id("drop-stack-groups")
                    .max_h(max)
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .child(div().flex().flex_col().gap(px(1.)).children(rows)),
            )
            .child(self.deliver(count, window, cx))
    }
}
