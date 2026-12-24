//! "New Tag" (spec 40 F38): a name and a colour. Return adds the tag to
//! the items, Esc cancels. A name that is a tag already means that tag,
//! with its own colour.

use gpui::{
    div, prelude::*, px, App, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable,
    IntoElement, Render, SharedString, Subscription, Window,
};
use nf_core::tags::{Choices, Tag, COLOR_ORDER};

use super::common::{button, button_row, card, note, title, ButtonKind};
use crate::theme::ActiveTheme;
use crate::ui::{TextInput, TextInputEvent};

type OnAdd = Box<dyn FnOnce(Tag, &mut App)>;

pub struct NewTagDialog {
    /// What gets the tag: "“a.txt”" or "3 items".
    targets: SharedString,
    choices: Choices,
    input: Entity<TextInput>,
    color: u8,
    on_add: Option<OnAdd>,
    _subscription: Subscription,
}

impl EventEmitter<DismissEvent> for NewTagDialog {}

impl Focusable for NewTagDialog {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

/// The tag for what was typed: the known one of that name, else a new one.
fn tag_for(text: &str, color: u8, choices: &Choices) -> Option<Tag> {
    let typed = Tag::typed(text, color)?;
    Some(choices.find(&typed.name).cloned().unwrap_or(typed))
}

impl NewTagDialog {
    pub fn new(
        targets: impl Into<SharedString>,
        choices: Choices,
        on_add: impl FnOnce(Tag, &mut App) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| TextInput::new(cx).with_placeholder("Name"));
        let subscription = cx.subscribe_in(
            &input,
            window,
            |this, _, event: &TextInputEvent, _, cx| match event {
                TextInputEvent::Changed => cx.notify(),
                TextInputEvent::Submit => this.add(cx),
                TextInputEvent::Cancel => cx.emit(DismissEvent),
            },
        );
        NewTagDialog {
            targets: targets.into(),
            choices,
            input,
            color: 0,
            on_add: Some(Box::new(on_add)),
            _subscription: subscription,
        }
    }

    fn tag(&self, cx: &App) -> Option<Tag> {
        tag_for(self.input.read(cx).text(), self.color, &self.choices)
    }

    fn add(&mut self, cx: &mut Context<Self>) {
        let Some(tag) = self.tag(cx) else {
            return;
        };
        cx.emit(DismissEvent);
        if let Some(on_add) = self.on_add.take() {
            on_add(tag, cx);
        }
    }

    /// One circle per colour, no colour first. A known tag shows its own
    /// and can't be given another here.
    fn swatches(&self, selected: u8, fixed: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        div()
            .flex()
            .flex_row()
            .gap(px(6.))
            .when(fixed, |d| d.opacity(0.6))
            .children(std::iter::once(0).chain(COLOR_ORDER).map(|color| {
                let circle = div().size(px(16.)).rounded_full();
                let circle = match crate::tags::rgb(color) {
                    Some(rgb) => circle.bg(gpui::rgb(rgb)),
                    None => circle.border_1().border_color(theme.text_muted),
                };
                div()
                    .id(("tag-color", usize::from(color)))
                    .p(px(3.))
                    .rounded_full()
                    .border_2()
                    .border_color(if color == selected {
                        theme.accent
                    } else {
                        gpui::transparent_black()
                    })
                    .child(circle)
                    .when(!fixed, |d| {
                        d.cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.color = color;
                                cx.notify();
                            }))
                    })
            }))
    }
}

impl Render for NewTagDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let tag = self.tag(cx);
        let known = tag
            .as_ref()
            .filter(|t| self.choices.find(&t.name).is_some());
        let hint = match known {
            Some(tag) => format!(
                "“{}” exists already. Return adds it to {}.",
                tag.name, self.targets
            ),
            None => format!("Return adds the tag to {}, Esc cancels.", self.targets),
        };
        let (color, fixed) = known.map_or((self.color, false), |t| (t.color, true));
        div().id("new-tag").key_context("NewTag").child(
            card(380., cx)
                .child(title("New Tag"))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .px(px(6.))
                        .rounded(px(5.))
                        .bg(theme.background)
                        .border_1()
                        .border_color(theme.border_strong)
                        .child(self.input.clone()),
                )
                .child(self.swatches(color, fixed, cx))
                .child(note(hint, cx))
                .child(
                    button_row()
                        .child(
                            button("new-tag-cancel", "Cancel", ButtonKind::Normal, true, cx)
                                .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent))),
                        )
                        .child(
                            button(
                                "new-tag-add",
                                "Add Tag",
                                ButtonKind::Primary,
                                tag.is_some(),
                                cx,
                            )
                            .on_click(cx.listener(|this, _, _, cx| this.add(cx))),
                        ),
                ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nf_core::tags::ColorNames;

    #[test]
    fn a_known_name_means_that_tag() {
        let in_use = [Tag::new("Client A", 4)];
        let choices = Choices::new(&ColorNames::default(), &[], &in_use, &[]);
        let tag = |text, color| tag_for(text, color, &choices);
        assert_eq!(tag(" client a ", 2), Some(Tag::new("Client A", 4)));
        assert_eq!(tag("red", 0), Some(Tag::new("Red", 6)));
        assert_eq!(tag("Taxes", 2), Some(Tag::new("Taxes", 2)));
        assert_eq!(tag("  ", 2), None);
    }
}
