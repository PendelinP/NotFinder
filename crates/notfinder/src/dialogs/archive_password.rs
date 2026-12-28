//! The password of an encrypted zip (spec 20 "Compress and Extract").
//! Return extracts, Esc or a click outside cancels. The password is used
//! once and never stored.

use gpui::{
    div, prelude::*, px, App, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable,
    IntoElement, Render, SharedString, Subscription, Window,
};
use nf_i18n::{tf, tr};

use super::common::{button, button_row, card, note, title, ButtonKind};
use crate::theme::ActiveTheme;
use crate::ui::{TextInput, TextInputEvent};

type OnPassword = Box<dyn FnOnce(String, &mut App)>;

pub struct ArchivePasswordDialog {
    title: SharedString,
    /// The last password didn't open the archive.
    wrong: bool,
    input: Entity<TextInput>,
    on_password: Option<OnPassword>,
    _subscription: Subscription,
}

impl EventEmitter<DismissEvent> for ArchivePasswordDialog {}

impl Focusable for ArchivePasswordDialog {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

impl ArchivePasswordDialog {
    /// Ask for the password of the archive called `name`, again when the
    /// last one was `wrong`.
    pub fn new(
        name: &str,
        wrong: bool,
        on_password: impl FnOnce(String, &mut App) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| TextInput::new(cx).with_placeholder(tr("Password")).masked());
        let subscription = cx.subscribe_in(
            &input,
            window,
            |this, _, event: &TextInputEvent, _, cx| match event {
                TextInputEvent::Changed => {
                    this.wrong = false;
                    cx.notify();
                }
                TextInputEvent::Submit => this.submit(cx),
                TextInputEvent::Cancel => cx.emit(DismissEvent),
            },
        );
        ArchivePasswordDialog {
            title: tf!("“{name}” needs a password").into(),
            wrong,
            input,
            on_password: Some(Box::new(on_password)),
            _subscription: subscription,
        }
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        let password = self.input.read(cx).text().to_string();
        if password.is_empty() {
            return;
        }
        cx.emit(DismissEvent);
        if let Some(on_password) = self.on_password.take() {
            on_password(password, cx);
        }
    }
}

impl Render for ArchivePasswordDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let ready = !self.input.read(cx).text().is_empty();
        let hint = if self.wrong {
            note(tr("That password didn't work. Try again."), cx).text_color(theme.error)
        } else {
            note(tr("Return extracts the archive, Esc cancels."), cx)
        };
        let border = if self.wrong {
            theme.error
        } else {
            theme.border_strong
        };
        div()
            .id("archive-password")
            .key_context("ArchivePassword")
            .child(
                card(380., cx)
                    .child(title(self.title.clone()))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .px(px(6.))
                            .rounded(px(5.))
                            .bg(theme.background)
                            .border_1()
                            .border_color(border)
                            .child(self.input.clone()),
                    )
                    .child(hint)
                    .child(
                        button_row()
                            .child(
                                button(
                                    "archive-password-cancel",
                                    tr("Cancel"),
                                    ButtonKind::Normal,
                                    true,
                                    cx,
                                )
                                .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent))),
                            )
                            .child(
                                button(
                                    "archive-password-ok",
                                    tr("Extract"),
                                    ButtonKind::Primary,
                                    ready,
                                    cx,
                                )
                                .on_click(cx.listener(|this, _, _, cx| this.submit(cx))),
                            ),
                    ),
            )
    }
}
