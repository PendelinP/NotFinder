//! Small shared widgets. Keep them dumb: they take colors from the theme and
//! callbacks from the caller.

pub mod glyphs;
pub mod menu;
pub mod menu_model;
pub mod text_input;

pub use menu_model::{MenuEntry, MenuItem};
pub use text_input::{TextInput, TextInputEvent};

use gpui::{
    div, prelude::*, px, AnyView, App, Context, ElementId, IntoElement, ParentElement, Render,
    SharedString, Stateful, Styled, Window,
};

use crate::theme::ActiveTheme;

/// A 22 × 22 rounded icon button (the path bar's back and forward), with
/// a monochrome icon from `glyphs`.
pub fn icon_button(
    id: impl Into<ElementId>,
    icon: glyphs::Glyph,
    enabled: bool,
    cx: &App,
) -> Stateful<gpui::Div> {
    let theme = cx.theme();
    let hover = theme.hover;
    let pressed = theme.pressed;
    let color = if enabled { theme.text } else { theme.text_dim };
    div()
        .id(id)
        .flex_none()
        .size(px(22.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(5.))
        .when(enabled, |d| {
            d.cursor_pointer()
                .hover(move |s| s.bg(hover))
                .active(move |s| s.bg(pressed))
        })
        .child(glyphs::glyph(icon, 14., color))
}

/// A plain text tooltip: `.tooltip(ui::tooltip("Back"))`.
pub fn tooltip(
    text: impl Into<SharedString>,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text = text.into();
    move |_, cx| cx.new(|_| Tooltip { text: text.clone() }).into()
}

struct Tooltip {
    text: SharedString,
}

impl Render for Tooltip {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .px(px(8.))
            .py(px(4.))
            .rounded(px(5.))
            .bg(theme.surface)
            .border_1()
            .border_color(theme.border_strong)
            .shadow_md()
            .text_size(px(12.))
            .text_color(theme.text)
            .child(self.text.clone())
    }
}
