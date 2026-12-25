//! Pieces shared by the modal dialogs: the card and its buttons.

use gpui::{div, prelude::*, px, App, Div, ElementId, FontWeight, SharedString, Stateful};

use crate::theme::{ActiveTheme, Colors};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ButtonKind {
    Normal,
    /// The accent-coloured default button.
    Primary,
    /// Red: an action that can't be undone.
    Destructive,
}

/// A dialog button; add `.on_click(…)`.
pub fn button(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    kind: ButtonKind,
    enabled: bool,
    cx: &App,
) -> Stateful<Div> {
    let theme = cx.theme();
    let (bg, fg) = match kind {
        ButtonKind::Normal => (theme.background, theme.text),
        ButtonKind::Primary => (theme.accent, theme.on_accent),
        ButtonKind::Destructive => (theme.error, theme.on_accent),
    };
    let hover = theme.hover;
    div()
        .id(id)
        .flex_none()
        .px(px(14.))
        .h(px(26.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.))
        .border_1()
        .border_color(theme.border_strong)
        .bg(bg)
        .text_color(fg)
        .text_size(px(13.))
        .when(!enabled, |d| d.opacity(0.45))
        .when(enabled, |d| {
            d.cursor_pointer().hover(move |s| {
                if kind == ButtonKind::Normal {
                    s.bg(hover)
                } else {
                    s.opacity(0.9)
                }
            })
        })
        .child(label.into())
}

/// The dialog card: surface, border, shadow, padding.
pub fn card(width: f32, cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .w(px(width))
        .p(px(18.))
        .flex()
        .flex_col()
        .gap(px(10.))
        .rounded(px(10.))
        .bg(theme.surface)
        .border_1()
        .border_color(theme.border_strong)
        .shadow_lg()
        .text_size(px(13.))
        .text_color(theme.text)
}

pub fn title(text: impl Into<SharedString>) -> Div {
    div().font_weight(FontWeight::SEMIBOLD).child(text.into())
}

pub fn note(text: impl Into<SharedString>, cx: &App) -> Div {
    div()
        .text_size(px(12.))
        .text_color(cx.theme().text_muted)
        .child(text.into())
}

/// The circle to choose a tag's colour with (0 is none), `diameter` wide
/// without the ring of the selected one; add `.on_click(…)`.
pub fn tag_swatch(color: u8, selected: bool, diameter: f32, theme: &Colors) -> Stateful<Div> {
    let circle = div().size(px(diameter)).rounded_full();
    let circle = match crate::tags::rgb(color) {
        Some(rgb) => circle.bg(gpui::rgb(rgb)),
        None => circle.border_1().border_color(theme.text_muted),
    };
    div()
        .id(("tag-color", usize::from(color)))
        .flex_none()
        .p(px(3.))
        .rounded_full()
        .border_2()
        .border_color(if selected {
            theme.accent
        } else {
            gpui::transparent_black()
        })
        .child(circle)
}

/// A right-aligned row of buttons.
pub fn button_row() -> Div {
    div().pt(px(6.)).flex().flex_row().justify_end().gap(px(8.))
}
