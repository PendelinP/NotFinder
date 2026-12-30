//! Pieces shared by the modal dialogs: the card and its buttons.

use gpui::{div, prelude::*, px, App, Div, ElementId, Entity, FontWeight, SharedString, Stateful};

use crate::theme::{ActiveTheme, Colors};
use crate::ui::TextInput;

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

/// The frame of a text field; the one being typed in has the accent colour.
pub fn text_field(input: &Entity<TextInput>, focused: bool, cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .flex()
        .items_center()
        .px(px(8.))
        .rounded(px(6.))
        .bg(theme.background)
        .border_1()
        .border_color(match focused {
            true => theme.accent,
            false => theme.border_strong,
        })
        .child(input.clone())
}

/// One of several choices below each other, of which one is taken; add
/// `.on_click(…)`.
pub fn choice(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    chosen: bool,
    cx: &App,
) -> Stateful<Div> {
    let theme = cx.theme();
    let circle = div().flex_none().size(px(14.)).rounded_full();
    let circle = if chosen {
        circle
            .border_4()
            .border_color(theme.accent)
            .bg(theme.on_accent)
    } else {
        circle.border_1().border_color(theme.text_dim)
    };
    div()
        .id(id)
        .h(px(24.))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.))
        .cursor_pointer()
        .text_color(if chosen { theme.text } else { theme.text_muted })
        .child(circle)
        .child(div().min_w_0().truncate().child(label.into()))
}

/// The choice an arrow key moves to from `current`; it stops at both ends.
/// `None` for other keys.
pub fn moved<T: Copy + PartialEq>(key: &str, choices: &[T], current: T) -> Option<T> {
    let at = choices.iter().position(|c| *c == current).unwrap_or(0);
    let to = match key {
        "up" => at.saturating_sub(1),
        "down" => at + 1,
        _ => return None,
    };
    choices
        .get(to.min(choices.len().saturating_sub(1)))
        .copied()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_stop_at_the_first_and_last_choice() {
        let all = [1, 2, 3];
        assert_eq!(moved("down", &all, 1), Some(2));
        assert_eq!(moved("up", &all, 1), Some(1));
        assert_eq!(moved("down", &all, 3), Some(3));
        assert_eq!(moved("up", &all, 3), Some(2));
        assert_eq!(moved("down", &[3], 3), Some(3));
        assert_eq!(moved("left", &all, 1), None);
    }
}
