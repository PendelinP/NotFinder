//! The parts every toast is built from (spec 14 "Toasts"): the card, its
//! kind glyph, the message, the ✕, action buttons, and the fade/slide that
//! plays when a toast appears or leaves.

use gpui::{
    div, ease_out_quint, prelude::*, px, Animation, AnimationExt, AnyElement, Div, ElementId, Hsla,
    Pixels, SharedString, Stateful,
};

use super::model::FADE;
use crate::theme::Colors;

/// Toasts and the job progress panel share this width.
pub const WIDTH: Pixels = px(340.);
/// Distance the column keeps from the window's right edge and from the top
/// of the status bar.
pub const INSET: Pixels = px(12.);
/// Space between stacked toasts.
pub const GAP: Pixels = px(8.);
/// How far a toast slides up while it appears.
const SLIDE: f32 = 8.;

/// The card: surface background, strong border, rounded, shadow. Lay out
/// its content with [`row`] and, for buttons, [`actions`].
pub fn card(id: impl Into<ElementId>, theme: &Colors) -> Stateful<Div> {
    div()
        .id(id)
        .relative()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(8.))
        .p(px(12.))
        .rounded(px(8.))
        .bg(theme.surface)
        .border_1()
        .border_color(theme.border_strong)
        .shadow_lg()
        .text_size(px(12.))
        .text_color(theme.text)
}

/// Glyph, message (at most two lines) and an optional ✕.
pub fn row(
    glyph: &'static str,
    color: Hsla,
    message: SharedString,
    close: Option<AnyElement>,
) -> Div {
    div()
        .flex()
        .flex_row()
        .items_start()
        .gap(px(8.))
        .child(div().flex_none().text_color(color).child(glyph))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .line_clamp(2)
                .text_ellipsis()
                .child(message),
        )
        .children(close)
}

/// The ✕ in a toast's top-right corner.
pub fn close(id: impl Into<ElementId>, theme: &Colors) -> Stateful<Div> {
    let hover = theme.hover;
    div()
        .id(id)
        .flex_none()
        .px(px(4.))
        .rounded(px(4.))
        .cursor_pointer()
        .text_color(theme.text_muted)
        .hover(move |s| s.bg(hover))
        .child("✕")
}

/// Buttons under the message, right-aligned.
pub fn actions() -> Div {
    div().flex().flex_row().justify_end().gap(px(8.))
}

/// A small accent-filled button.
pub fn action(id: impl Into<ElementId>, label: &'static str, theme: &Colors) -> Stateful<Div> {
    let hover = theme.accent.opacity(0.85);
    div()
        .id(id)
        .px(px(10.))
        .py(px(2.))
        .rounded(px(5.))
        .bg(theme.accent)
        .text_color(theme.on_accent)
        .hover(move |s| s.bg(hover))
        .cursor_pointer()
        .child(label)
}

/// A shown card fades in and slides up, and takes the mouse; a leaving
/// card fades out and lets clicks through to the listing. Each phase has its
/// own animation id (`name`, 0 or 1): GPUI keeps an animation's state only
/// while it is drawn, so replacing the message of a shown toast doesn't
/// replay its entrance, and showing it again after it left does.
pub fn animate(card: Stateful<Div>, name: &'static str, leaving: bool) -> AnyElement {
    if leaving {
        card.with_animation((name, 1usize), Animation::new(FADE), |card, delta| {
            card.opacity(1. - delta)
        })
        .into_any_element()
    } else {
        card.occlude()
            .with_animation(
                (name, 0usize),
                Animation::new(FADE).with_easing(ease_out_quint()),
                |card, delta| card.opacity(delta).top(px(SLIDE * (1. - delta))),
            )
            .into_any_element()
    }
}
