//! The Drop Stack of a collapsed sidebar: a button with the count at the
//! bottom of the rail, which takes drops and opens the panel beside it.
//! The folded section (`folded.rs`) has its panel in the same frame.

use gpui::{
    anchored, div, point, prelude::*, px, App, AppContext, Context, Corner, DismissEvent, Div,
    Entity, EventEmitter, FocusHandle, Focusable, FontWeight, KeyDownEvent, Stateful, Window,
};
use nf_core::ops::journal::items;
use nf_i18n::tr;

use super::panel::{Panel, Place};
use super::store;
use crate::sidebar::RAIL_WIDTH;
use crate::theme::ActiveTheme;
use crate::ui::glyphs::{glyph, Glyph};
use crate::ui::text_input;
use crate::workspace::overlays::Placement;
use crate::workspace::Workspace;

pub(super) const WIDTH: f32 = 290.;
/// Space between the rail and the popover.
const GAP: f32 = 8.;

/// The panel beside the rail.
pub struct Popover {
    panel: Entity<Panel>,
    focus_handle: FocusHandle,
    /// Where its bottom left corner goes.
    at: gpui::Point<gpui::Pixels>,
}

impl EventEmitter<DismissEvent> for Popover {}

impl Focusable for Popover {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for Popover {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        anchored()
            .anchor(Corner::BottomLeft)
            .position(self.at)
            .snap_to_window()
            .child(
                frame(self.panel.clone(), cx)
                    .key_context("TextInput DropStackPopover")
                    .track_focus(&self.focus_handle)
                    .on_action(
                        cx.listener(|_, _: &text_input::Cancel, _, cx| cx.emit(DismissEvent)),
                    )
                    .on_key_down(cx.listener(|_, _: &KeyDownEvent, _, cx| cx.stop_propagation())),
            )
    }
}

/// `panel` as it floats beside the sidebar.
pub(super) fn frame(panel: Entity<Panel>, cx: &App) -> Stateful<Div> {
    let theme = cx.theme();
    div()
        .id("drop-stack-popover")
        .occlude()
        .w(px(WIDTH))
        .rounded(px(10.))
        .overflow_hidden()
        .bg(theme.surface)
        .border_1()
        .border_color(theme.border_strong)
        .shadow_lg()
        .child(panel)
}

fn open(bottom: gpui::Pixels, window: &mut Window, cx: &mut App) {
    let Some(ws) = window.root::<Workspace>().flatten() else {
        return;
    };
    let at = point(px(RAIL_WIDTH + GAP), bottom);
    let popover = cx.new(|cx| Popover {
        panel: cx.new(|_| Panel::new(Place::Popover)),
        focus_handle: cx.focus_handle(),
        at,
    });
    ws.update(cx, |ws, cx| {
        ws.show_overlay(popover, Placement::At(point(px(0.), px(0.))), window, cx)
    });
}

impl Panel {
    pub(super) fn rail_button(&self, cx: &mut Context<Self>) -> Stateful<Div> {
        let theme = cx.theme().clone();
        let count = store::stack_of(cx).count();
        let dropping = self.dropping(cx).is_some();
        let color = if dropping || count > 0 {
            theme.text
        } else {
            theme.text_muted
        };
        let tooltip = match count {
            0 => format!("{}\n{}", tr("Drop Stack"), tr("Drop files here")),
            n => format!("{}\n{}", tr("Drop Stack"), items(n)),
        };
        let badge = (count > 0).then(|| {
            div()
                .absolute()
                .right(px(2.))
                .top(px(1.))
                .min_w(px(14.))
                .px(px(3.))
                .flex()
                .justify_center()
                .rounded(px(8.))
                .bg(theme.accent)
                .text_color(theme.on_accent)
                .text_size(px(10.))
                .line_height(px(14.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(short_count(count))
        });
        let hover = theme.sidebar_hover;
        let button = div()
            .id("drop-stack-button")
            .relative()
            .flex_none()
            .h(px(36.))
            .mx(px(4.))
            .my(px(8.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(6.))
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .when(dropping, |d| {
                d.bg(theme.accent.opacity(0.25))
                    .border_1()
                    .border_color(theme.accent)
            })
            .child(glyph(Glyph::Stack, 18., color))
            .children(badge)
            .tooltip(crate::ui::tooltip(tooltip))
            .on_click(|event, window, cx| {
                // Level with the button's lower edge, about.
                open(event.position().y + px(18.), window, cx)
            });
        self.drop_target(button, cx)
    }
}

/// The count as it fits on the button.
fn short_count(count: usize) -> String {
    match count {
        0..=99 => count.to_string(),
        _ => "99+".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_count_is_cut() {
        assert_eq!(short_count(9), "9");
        assert_eq!(short_count(100), "99+");
    }
}
