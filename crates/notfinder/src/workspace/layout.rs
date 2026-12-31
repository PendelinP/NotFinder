//! Rendering the workspace (spec 10 "Region layout"): title strip, main row
//! (sidebar | canvas | right panel, with the toast column — toasts above
//! the job progress panel — in its bottom-right corner), status bar,
//! terminal bar, overlay layer. The canvas
//! holds one or two panes with a divider and, while a tab is dragged, the
//! split zone (spec 11).

use std::time::Instant;

use gpui::{
    div, prelude::*, px, relative, AnyElement, ClickEvent, Context, DragMoveEvent, Entity,
    IntoElement, KeyContext, MouseDownEvent, Pixels, Render, Window,
};

use super::panes::Closes;
use super::Workspace;
use crate::actions::tabs;
use crate::compare::{self, Comparison};
use crate::pane::split::{self, DividerDrag, NoDragView, TabDrag, DIVIDER_WIDTH};
use crate::pane::Pane;
use crate::theme::ActiveTheme;

/// How wide the draggable edges of the comparison's results are. The marks
/// start further in.
const EDGE_WIDTH: Pixels = px(5.);

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let comparison = self.comparison(cx);
        if let Some(comparison) = &comparison {
            comparison.update(cx, |c, cx| c.scroll_together(cx));
        }
        let button = self.compare_button(cx);
        for pane in self.panes.clone() {
            let tab = pane.read(cx).active_tab().clone();
            tab.update(cx, |tab, _| tab.compare_button = button);
        }
        let toasts_above = comparison
            .as_ref()
            .map_or(px(0.), |c| c.read(cx).bar_height());
        let canvas = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .child(self.render_canvas(comparison.as_ref(), window, cx))
            .children(comparison.map(|c| compare::bar::render(&c, cx)));

        let right_panel = self.right_panel.clone().map(|panel| {
            div()
                .flex_none()
                .h_full()
                .bg(theme.sidebar)
                .border_l_1()
                .border_color(theme.border)
                .child(panel)
        });

        // The toast column floats in the main row's corner, so it stays above
        // the status bar and the terminal bar.
        let main_row = div()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_row()
            .child(self.sidebar.clone())
            .child(canvas)
            .children(right_panel)
            .children(crate::toasts::column(toasts_above, window, cx));

        let location = self.active_tab(cx).read(cx).location().clone();
        let terminal = crate::terminal_bar::is_enabled(cx).then(|| self.chrome.terminal.clone());
        let fps = super::fps::render(&mut self.chrome.fps, window, cx);

        let closes = self.active_tab_closes(cx);
        let mut key_context = KeyContext::default();
        key_context.add("Workspace");
        if closes == Closes::Window {
            key_context.add(tabs::ONLY_TAB);
        }

        let root = div()
            .id("workspace")
            .key_context(key_context)
            .track_focus(&self.focus_handle)
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.background)
            .text_color(theme.text)
            .text_size(px(13.))
            // Outside the panes (sidebar, title strip, status bar), a mouse's
            // back and forward buttons act on the active pane (spec 11).
            .on_any_mouse_down(cx.listener(|ws, event: &MouseDownEvent, window, cx| {
                ws.active_pane()
                    .clone()
                    .update(cx, |pane, cx| pane.on_history_button(event, window, cx));
            }))
            // Only then, so that the menu item is grey without other tabs.
            .when(closes == Closes::Tab, |root| {
                root.on_action(cx.listener(|ws, _: &tabs::CloseOtherTabs, window, cx| {
                    ws.close_other_tabs(window, cx)
                }))
            })
            .child(crate::title_strip::render(&location, window, cx))
            .child(main_row)
            .child(self.status_bar.clone())
            .children(terminal)
            .children(fps)
            .children(self.render_overlay(cx));
        super::actions::register(root, cx)
    }
}

impl Workspace {
    /// `comparison`: the results between the panes, which are the divider
    /// then (spec 44).
    fn render_canvas(
        &mut self,
        comparison: Option<&Entity<Comparison>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        if !cx.has_active_drag() {
            self.chrome.split.tab_drag = false;
            self.chrome.split.divider_grab = None;
        }
        let now = Instant::now();
        let split = self.panes.len() > 1;
        let column = |ws: &Workspace, index: usize, pane: &Entity<Pane>| {
            let active = index == ws.active_pane;
            div()
                .h_full()
                .min_w_0()
                .flex()
                .flex_col()
                .when(split, |d| {
                    // The active pane's 2 px accent rule; transparent on the
                    // other pane so nothing shifts.
                    d.child(
                        div()
                            .flex_none()
                            .h(split::ACTIVE_LINE)
                            .w_full()
                            .when(active, |d| d.bg(theme.accent)),
                    )
                })
                .child(div().flex_1().min_h_0().w_full().child(pane.clone()))
        };

        let results_width =
            comparison.map(|comparison| comparison.update(cx, |c, cx| c.update_width(cx)));
        let mut canvas = div()
            .id("canvas")
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_row()
            .overflow_hidden()
            .on_drag_move::<TabDrag>(cx.listener(|ws, _: &DragMoveEvent<TabDrag>, _, cx| {
                if !ws.chrome.split.tab_drag {
                    ws.chrome.split.tab_drag = true;
                    cx.notify();
                }
            }))
            .on_drag_move::<DividerDrag>(cx.listener(
                move |ws, event: &DragMoveEvent<DividerDrag>, _, cx| {
                    let grab = ws.chrome.split.divider_grab.unwrap_or(DIVIDER_WIDTH / 2.);
                    let left = event.event.position.x - grab;
                    ws.chrome.split.ratio = split::ratio_for_divider(
                        f32::from(left),
                        f32::from(event.bounds.left()),
                        f32::from(event.bounds.size.width) - results_width.unwrap_or(0.),
                    );
                    cx.notify();
                },
            ));

        if let (true, Some(comparison), Some(width)) = (split, comparison, results_width) {
            let share = self.chrome.split.left_share(now);
            // Both panes share what the results leave.
            let sized = |index: usize, share: f32| {
                let mut pane = column(self, index, &self.panes[index]).flex_basis(px(0.));
                pane.style().flex_grow = Some(share);
                pane
            };
            canvas = canvas
                .child(sized(0, share))
                .child(self.render_results(comparison, width, cx))
                .child(sized(1, 1. - share))
                .child(compare::scroll_watch(comparison));
        } else if split {
            let share = self.chrome.split.left_share(now);
            canvas = canvas
                .child(
                    column(self, 0, &self.panes[0])
                        .flex_none()
                        .w(relative(share)),
                )
                .child(self.render_divider(cx))
                .child(column(self, 1, &self.panes[1]).flex_1());
        } else if let Some((share, anchored_right)) = self.chrome.split.survivor_share(now) {
            canvas = canvas.when(anchored_right, |d| d.justify_end()).child(
                column(self, 0, &self.panes[0])
                    .flex_none()
                    .w(relative(share)),
            );
        } else if let Some(pane) = self.panes.first() {
            canvas = canvas.child(column(self, 0, pane).flex_1());
        }
        if self.chrome.split.is_animating() {
            window.request_animation_frame();
        }

        if self.chrome.split.tab_drag && cx.has_active_drag() {
            let tint = theme.accent.opacity(0.2);
            let accent = theme.accent;
            canvas = canvas.child(
                div()
                    .id("split-zone")
                    .absolute()
                    .top(px(30.))
                    .right_0()
                    .bottom_0()
                    .w(relative(split::SPLIT_ZONE))
                    .border_l_2()
                    .border_color(theme.border)
                    .drag_over::<TabDrag>(move |s, _, _, _| s.bg(tint).border_color(accent))
                    .on_drop(cx.listener(|ws, drag: &TabDrag, window, cx| {
                        ws.chrome.split.tab_drag = false;
                        ws.split_with(drag, window, cx);
                    })),
            );
        }
        canvas.into_any_element()
    }

    /// The results of a comparison between the panes. Both of its edges can
    /// be dragged like the divider.
    fn render_results(
        &self,
        comparison: &Entity<Comparison>,
        width: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let edge = |id: &'static str, from_left: f32, cx: &mut Context<Self>| {
            let workspace = cx.weak_entity();
            let tint = cx.theme().accent.opacity(0.13);
            div()
                .id(id)
                .absolute()
                .top_0()
                .bottom_0()
                .left(px(from_left))
                .w(EDGE_WIDTH)
                .cursor_col_resize()
                .hover(move |s| s.bg(tint))
                .on_drag(DividerDrag, move |_, offset, _, cx| {
                    workspace
                        .update(cx, |ws, cx| {
                            ws.chrome.split.divider_grab = Some(offset.x + px(from_left));
                            cx.notify();
                        })
                        .ok();
                    cx.new(|_| NoDragView)
                })
                .on_click(cx.listener(Self::on_divider_click))
        };
        div()
            .relative()
            .flex_none()
            .w(px(width))
            .h_full()
            .child(comparison.clone())
            .child(edge("compare-edge-left", 0., cx))
            .child(edge(
                "compare-edge-right",
                width - f32::from(EDGE_WIDTH),
                cx,
            ))
    }

    fn on_divider_click(&mut self, event: &ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        if event.click_count() == 2 {
            self.chrome.split.ratio = split::DEFAULT_RATIO;
            self.save_session_soon(cx);
            cx.notify();
        }
    }

    /// The 6 px divider: drag to resize (0.2–0.8), double-click to reset.
    fn render_divider(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let dragging = self.chrome.split.divider_grab.is_some() && cx.has_active_drag();
        let workspace = cx.weak_entity();
        let hover = theme.hover;
        div()
            .id("split-divider")
            .flex_none()
            .w(DIVIDER_WIDTH)
            .h_full()
            .flex()
            .justify_center()
            .cursor_col_resize()
            .when(dragging, |d| d.bg(theme.accent.opacity(0.13)))
            .when(!dragging, |d| d.hover(move |s| s.bg(hover)))
            .child(
                div()
                    .h_full()
                    .w(px(if dragging { 2. } else { 1. }))
                    .bg(if dragging {
                        theme.accent
                    } else {
                        theme.border_strong
                    }),
            )
            .on_drag(DividerDrag, move |_, offset, _, cx| {
                workspace
                    .update(cx, |ws, cx| {
                        ws.chrome.split.divider_grab = Some(offset.x);
                        cx.notify();
                    })
                    .ok();
                cx.new(|_| NoDragView)
            })
            .on_click(cx.listener(Self::on_divider_click))
    }
}
