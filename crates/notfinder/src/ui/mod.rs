//! Small shared widgets. Keep them dumb: they take colors from the theme and
//! callbacks from the caller.

pub mod glyphs;
pub mod menu;
pub mod menu_model;
pub mod text_input;

pub use menu_model::{MenuEntry, MenuItem};
pub use text_input::{TextInput, TextInputEvent};

use gpui::{
    canvas, div, prelude::*, px, AnyView, App, Context, DispatchPhase, ElementId, FileDropEvent,
    IntoElement, ParentElement, Render, SharedString, Stateful, Styled, Window,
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

/// An invisible child that runs `left` when dragged files leave the window
/// (or were dropped). GPUI ends the drag then, but neither tells the
/// elements nor redraws them, so a highlight would stay.
pub fn on_files_left(left: impl Fn(&mut App) + 'static) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            window.on_mouse_event(move |event: &FileDropEvent, phase, _, cx| {
                if phase == DispatchPhase::Bubble && matches!(event, FileDropEvent::Exited) {
                    left(cx);
                }
            });
        },
    )
    .absolute()
    .size_0()
}

/// A plain text tooltip: `.tooltip(ui::tooltip("Back"))`.
pub fn tooltip(
    text: impl Into<SharedString>,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text = text.into();
    move |_, cx| {
        let text = text.clone();
        cx.new(|_| Tooltip { text, width: None }).into()
    }
}

/// A tooltip of several paragraphs, wrapped to a readable width if one of
/// them is long.
pub fn wrapped_tooltip(
    paragraphs: Vec<String>,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let paragraphs: Vec<SharedString> = paragraphs.into_iter().map(Into::into).collect();
    move |_, cx| {
        let paragraphs = paragraphs.clone();
        cx.new(|_| WrappedTooltip { paragraphs }).into()
    }
}

/// Wider paths are wrapped in their tooltip. It has to fit into the smallest
/// window (640 px).
const PATH_TOOLTIP_WIDTH: f32 = 480.0;
const TOOLTIP_TEXT_SIZE: f32 = 12.0;

/// A tooltip with a whole path: on one line, or on several if it is very
/// long.
pub fn path_tooltip(
    path: impl Into<SharedString>,
) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let path = path.into();
    move |window, cx| {
        let long =
            crate::listing::text_width(&path, TOOLTIP_TEXT_SIZE, window) > PATH_TOOLTIP_WIDTH;
        let (text, width) = (path.clone(), long.then_some(PATH_TOOLTIP_WIDTH));
        cx.new(|_| Tooltip { text, width }).into()
    }
}

struct WrappedTooltip {
    paragraphs: Vec<SharedString>,
}

impl Render for WrappedTooltip {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        // Not `max_w`: the lines would be measured before they are wrapped
        // and drawn over each other.
        let long = self.paragraphs.iter().any(|p| p.chars().count() > 48);
        div()
            .when(long, |d| d.w(px(320.)))
            .px(px(10.))
            .py(px(7.))
            .flex()
            .flex_col()
            .gap(px(6.))
            .rounded(px(5.))
            .bg(theme.surface)
            .border_1()
            .border_color(theme.border_strong)
            .shadow_md()
            .text_size(px(TOOLTIP_TEXT_SIZE))
            .text_color(theme.text)
            .children(self.paragraphs.iter().map(|text| div().child(text.clone())))
    }
}

struct Tooltip {
    text: SharedString,
    /// The width to wrap the text to; one line without.
    width: Option<f32>,
}

impl Render for Tooltip {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .when_some(self.width, |d, width| d.w(px(width)))
            .px(px(8.))
            .py(px(4.))
            .rounded(px(5.))
            .bg(theme.surface)
            .border_1()
            .border_color(theme.border_strong)
            .shadow_md()
            .text_size(px(TOOLTIP_TEXT_SIZE))
            .text_color(theme.text)
            .child(self.text.clone())
    }
}
