//! Small shared widgets. Keep them dumb: they take colors from the theme and
//! callbacks from the caller.

#[allow(dead_code)] // read by the shared menu view (context menus, spec 21)
pub mod menu_model;
pub mod text_input;

#[allow(unused_imports)]
pub use menu_model::{MenuEntry, MenuItem};
pub use text_input::{TextInput, TextInputEvent};

use gpui::{
    div, prelude::*, px, AnyView, App, Context, ElementId, IntoElement, ParentElement, Render,
    SharedString, Stateful, Styled, Window,
};

use crate::theme::ActiveTheme;

/// A 22 × 22 rounded glyph button (path bar arrows, toolbar).
pub fn icon_button(
    id: impl Into<ElementId>,
    glyph: impl Into<SharedString>,
    enabled: bool,
    cx: &App,
) -> Stateful<gpui::Div> {
    let theme = cx.theme();
    let hover = theme.hover;
    let pressed = theme.pressed;
    div()
        .id(id)
        .flex_none()
        .size(px(22.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(5.))
        .text_size(px(13.))
        .text_color(if enabled { theme.text } else { theme.text_dim })
        .when(enabled, |d| {
            d.cursor_pointer()
                .hover(move |s| s.bg(hover))
                .active(move |s| s.bg(pressed))
        })
        .child(glyph.into())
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
