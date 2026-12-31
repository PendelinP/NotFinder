//! The 30 px tab strip (spec 11 "Tab strip"): chips up to 180 px wide that
//! shrink to 80 px and then scroll, each with a close button, and a +
//! button. Chips can be dragged to reorder them, onto the other pane's
//! strip, or to the split zone; right-click opens the tab menu.

use gpui::{
    div, prelude::*, px, App, Context, IntoElement, MouseButton, MouseDownEvent, ParentElement,
    Pixels, Styled, Window,
};
use nf_i18n::tr;

use super::split::{TabDrag, TabDragChip};
use super::{Pane, PaneEvent};
use crate::theme::ActiveTheme;

/// Height of the strip, which follows the text size.
pub(super) fn height(cx: &App) -> Pixels {
    px(crate::prefs::prefs(cx).listing.row_height() + 6.)
}

pub(super) fn render(
    pane: &Pane,
    _window: &mut Window,
    cx: &mut Context<Pane>,
) -> impl IntoElement {
    let theme = cx.theme().clone();
    let listing = &crate::prefs::prefs(cx).listing;
    let (chip_height, chip_text) = (listing.row_height(), listing.tab_text_size());
    let pane_id = cx.entity_id();
    let chips = pane.tabs().enumerate().map(|(index, tab)| {
        let title = tab.read(cx).location().title_in(cx);
        let active = index == pane.active;
        let highlighted = active && pane.is_active_pane;
        let (bg, fg) = if highlighted {
            (Some(theme.tab_active), theme.tab_text_active)
        } else if active {
            (Some(theme.tab_active.opacity(0.5)), theme.tab_text_active)
        } else {
            (None, theme.tab_text)
        };
        let (hover, pressed, dim) = (theme.tab_hover, theme.pressed, theme.text_dim);
        let drop_tint = theme.accent.opacity(0.2);
        let close_hover = theme.text;
        let drag = TabDrag {
            pane: pane_id,
            index,
            title: title.clone().into(),
        };
        div()
            .id(("tab-chip", index))
            .flex_shrink()
            .min_w(px(80.))
            .max_w(px(180.))
            .w(px(180.))
            .h(px(chip_height))
            .px(px(8.))
            .gap(px(4.))
            .flex()
            .flex_row()
            .items_center()
            .rounded(px(6.))
            .text_size(px(chip_text))
            .text_color(fg)
            .cursor_pointer()
            .when_some(bg, |d, bg| d.bg(bg))
            .when(!highlighted, |d| {
                d.hover(move |s| s.bg(hover)).active(move |s| s.bg(pressed))
            })
            .child(div().flex_1().min_w_0().truncate().child(title))
            .child(
                div()
                    .id(("tab-close", index))
                    .flex_none()
                    .size(px(16.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(4.))
                    .text_color(dim)
                    .hover(move |s| s.bg(hover).text_color(close_hover))
                    .child("×")
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.stop_propagation();
                        cx.emit(PaneEvent::CloseTabRequested { index });
                    })),
            )
            .on_click(cx.listener(move |pane, _, window, cx| pane.activate(index, window, cx)))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |_, event: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    cx.emit(PaneEvent::TabMenu {
                        position: event.position,
                        index,
                    });
                }),
            )
            .on_drag(drag, |drag: &TabDrag, _offset, _window, cx| {
                cx.new(|_| TabDragChip {
                    title: drag.title.clone(),
                })
            })
            .drag_over::<TabDrag>(move |style, _, _, _| style.bg(drop_tint))
            .on_drop(cx.listener(move |_, drag: &TabDrag, _, cx| {
                cx.emit(PaneEvent::TabDropped {
                    drag: drag.clone(),
                    index: Some(index),
                });
            }))
    });

    let plus_hover = theme.tab_hover;
    let strip_drop = theme.tab_hover;
    // The tab strip and the path bar under it read as one header band: the
    // same background and no line between them (only under the path bar).
    let band_continues = pane
        .tabs()
        .nth(pane.active)
        .is_some_and(|tab| tab.read(cx).shows_path_bar());
    div()
        .id("tab-strip")
        .flex_none()
        .h(height(cx))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(4.))
        .px(px(4.))
        .bg(theme.tab_bar)
        .when(!band_continues, |d| {
            d.border_b_1().border_color(theme.border)
        })
        .overflow_x_scroll()
        .drag_over::<TabDrag>(move |style, _, _, _| style.bg(strip_drop))
        .on_drop(cx.listener(|_, drag: &TabDrag, _, cx| {
            cx.emit(PaneEvent::TabDropped {
                drag: drag.clone(),
                index: None,
            });
        }))
        .children(chips)
        .child(
            div()
                .id("new-tab")
                .flex_none()
                .size(px(22.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(5.))
                .text_color(theme.text_muted)
                .cursor_pointer()
                .hover(move |s| s.bg(plus_hover))
                .child("+")
                .tooltip(crate::ui::tooltip(tr("New Tab")))
                .on_click(cx.listener(|pane, _, window, cx| pane.new_tab(window, cx))),
        )
}
