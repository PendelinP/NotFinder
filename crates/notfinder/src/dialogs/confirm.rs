//! A yes/no confirmation (Delete Immediately, spec 20): Return confirms,
//! Esc or a click outside cancels.

use gpui::{
    div, prelude::*, App, Context, DismissEvent, EventEmitter, FocusHandle, Focusable, IntoElement,
    KeyDownEvent, Render, SharedString, Window,
};
use nf_i18n::tr;

use super::common::{button, button_row, card, note, title, ButtonKind};
use crate::ui::text_input;

type OnConfirm = Box<dyn FnOnce(&mut Window, &mut App)>;

pub struct ConfirmDialog {
    title: SharedString,
    message: SharedString,
    confirm_label: SharedString,
    destructive: bool,
    focus_handle: FocusHandle,
    on_confirm: Option<OnConfirm>,
}

impl EventEmitter<DismissEvent> for ConfirmDialog {}

impl Focusable for ConfirmDialog {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl ConfirmDialog {
    pub fn new(
        title: impl Into<SharedString>,
        message: impl Into<SharedString>,
        confirm_label: impl Into<SharedString>,
        destructive: bool,
        on_confirm: impl FnOnce(&mut Window, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) -> Self {
        ConfirmDialog {
            title: title.into(),
            message: message.into(),
            confirm_label: confirm_label.into(),
            destructive,
            focus_handle: cx.focus_handle(),
            on_confirm: Some(Box::new(on_confirm)),
        }
    }

    fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        cx.emit(DismissEvent);
        if let Some(on_confirm) = self.on_confirm.take() {
            on_confirm(window, cx);
        }
    }
}

impl Render for ConfirmDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let kind = if self.destructive {
            ButtonKind::Destructive
        } else {
            ButtonKind::Primary
        };
        div()
            .id("confirm-dialog")
            .key_context("TextInput ConfirmDialog")
            .track_focus(&self.focus_handle)
            .on_action(
                cx.listener(|this, _: &text_input::Submit, window, cx| this.confirm(window, cx)),
            )
            .on_action(cx.listener(|_, _: &text_input::Cancel, _, cx| cx.emit(DismissEvent)))
            .on_key_down(cx.listener(|_, _: &KeyDownEvent, _, cx| cx.stop_propagation()))
            .child(
                card(400., cx)
                    .child(title(self.title.clone()))
                    .child(note(self.message.clone(), cx))
                    .child(
                        button_row()
                            .child(
                                button(
                                    "confirm-cancel",
                                    tr("Cancel"),
                                    ButtonKind::Normal,
                                    true,
                                    cx,
                                )
                                .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent))),
                            )
                            .child(
                                button("confirm-ok", self.confirm_label.clone(), kind, true, cx)
                                    .on_click(
                                        cx.listener(|this, _, window, cx| this.confirm(window, cx)),
                                    ),
                            ),
                    ),
            )
    }
}
