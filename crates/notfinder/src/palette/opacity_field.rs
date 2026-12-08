//! The "Search window opacity" control of Settings › General › Command
//! Palette (spec 34 §4.3): "−" / "+" step by 1 within 20–100; clicking the
//! value turns it into a text field that starts empty, takes up to three
//! digits and applies every keystroke live (clamped); Enter, Esc or Tab
//! leave it keeping what was typed (empty keeps the previous value).
//!
//! The settings page embeds [`control`]; the field's state lives in one
//! app-wide entity created by [`init`].

use gpui::{
    div, prelude::*, px, AnyElement, App, AppContext, Context, Entity, FocusHandle, Focusable,
    Global, IntoElement, KeyDownEvent, Render, Subscription, Window,
};

use crate::theme::ActiveTheme;
use crate::ui::{TextInput, TextInputEvent};

pub const MIN: u8 = 20;
pub const MAX: u8 = 100;
/// Digits the field accepts.
const MAX_DIGITS: usize = 3;

/// Keep only digits, at most three.
pub fn clean_digits(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_ascii_digit())
        .take(MAX_DIGITS)
        .collect()
}

/// The opacity for typed digits (clamped), or `None` when empty.
pub fn typed_value(digits: &str) -> Option<u8> {
    let value: u32 = digits.parse().ok()?;
    Some(value.clamp(MIN as u32, MAX as u32) as u8)
}

/// One step of the "−" / "+" buttons.
pub fn stepped(value: u8, delta: i32) -> u8 {
    (value as i32 + delta).clamp(MIN as i32, MAX as i32) as u8
}

pub struct OpacityField {
    /// The text field while the value is being typed.
    input: Option<Entity<TextInput>>,
    _subscriptions: Vec<Subscription>,
}

struct OpacityFieldGlobal(Entity<OpacityField>);

impl Global for OpacityFieldGlobal {}

pub fn init(cx: &mut App) {
    if !cx.has_global::<OpacityFieldGlobal>() {
        let field = cx.new(|_| OpacityField {
            input: None,
            _subscriptions: Vec::new(),
        });
        cx.set_global(OpacityFieldGlobal(field));
    }
}

/// The control for a settings row.
pub fn control(cx: &App) -> AnyElement {
    match cx.try_global::<OpacityFieldGlobal>() {
        Some(field) => field.0.clone().into_any_element(),
        None => div().into_any_element(),
    }
}

fn set_opacity(value: u8, cx: &mut App) {
    crate::prefs::update(cx, |p| p.palette.opacity = value);
}

impl OpacityField {
    fn start_editing(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = cx.new(|cx| TextInput::new(cx));
        let events = cx.subscribe_in(&input, window, |this, input, event, _, cx| match event {
            TextInputEvent::Changed => {
                let text = input.read(cx).text().to_string();
                let digits = clean_digits(&text);
                if digits != text {
                    input.update(cx, |i, cx| i.set_text(digits, cx));
                    return;
                }
                if let Some(value) = typed_value(&digits) {
                    set_opacity(value, cx);
                }
            }
            TextInputEvent::Submit | TextInputEvent::Cancel => this.stop_editing(cx),
        });
        let focus: FocusHandle = input.focus_handle(cx);
        let blur = cx.on_blur(&focus, window, |this, _, cx| this.stop_editing(cx));
        window.focus(&focus);
        self.input = Some(input);
        self._subscriptions = vec![events, blur];
        cx.notify();
    }

    fn stop_editing(&mut self, cx: &mut Context<Self>) {
        if self.input.take().is_some() {
            self._subscriptions.clear();
            cx.notify();
        }
    }

    fn step(&mut self, delta: i32, cx: &mut Context<Self>) {
        self.stop_editing(cx);
        let value = stepped(crate::prefs::prefs(cx).palette.opacity, delta);
        set_opacity(value, cx);
    }
}

impl Render for OpacityField {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let value = crate::prefs::prefs(cx).palette.opacity;
        let step_button = |id: &'static str, glyph: &'static str| {
            let hover = theme.hover;
            div()
                .id(id)
                .size(px(24.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(6.))
                .bg(theme.surface)
                .border_1()
                .border_color(theme.border)
                .text_color(theme.text)
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .child(glyph)
        };
        let middle = match &self.input {
            Some(input) => div()
                .id("palette-opacity-field")
                .w(px(56.))
                .h(px(24.))
                .px(px(6.))
                .flex()
                .flex_row()
                .items_center()
                .rounded(px(6.))
                .bg(theme.background)
                .border_1()
                .border_color(theme.accent)
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                    if event.keystroke.key == "tab" {
                        this.stop_editing(cx);
                        cx.stop_propagation();
                    }
                }))
                .child(div().flex_1().min_w_0().child(input.clone()))
                .child(div().text_color(theme.text_muted).child("%")),
            None => div()
                .id("palette-opacity-value")
                .w(px(56.))
                .text_center()
                .text_color(theme.text)
                .cursor_text()
                .child(format!("{value} %"))
                .on_click(cx.listener(|this, _, window, cx| this.start_editing(window, cx))),
        };
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(4.))
            .child(
                step_button("palette-opacity-minus", "−")
                    .on_click(cx.listener(|this, _, _, cx| this.step(-1, cx))),
            )
            .child(middle)
            .child(
                step_button("palette-opacity-plus", "+")
                    .on_click(cx.listener(|this, _, _, cx| this.step(1, cx))),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_rules() {
        assert_eq!(clean_digits("1a2b34"), "123");
        assert_eq!(typed_value(""), None);
        assert_eq!(typed_value("5"), Some(20));
        assert_eq!(typed_value("75"), Some(75));
        assert_eq!(typed_value("999"), Some(100));
    }

    #[test]
    fn steps_are_clamped() {
        assert_eq!(stepped(20, -1), 20);
        assert_eq!(stepped(92, 1), 93);
        assert_eq!(stepped(100, 1), 100);
    }
}
