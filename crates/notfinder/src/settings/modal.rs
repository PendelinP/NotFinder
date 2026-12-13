//! A dialog over the Settings window (the folder picker of Customization,
//! spec 33 §5–6). The window has no workspace and so no overlays of its
//! own: this holds one dialog, centred on a dimmed backdrop. It closes on
//! the dialog's `DismissEvent` or a click on the backdrop, and the focus
//! returns to Settings.

use gpui::{
    div, prelude::*, AnyElement, AnyView, Context, DismissEvent, Entity, Focusable, ManagedView,
    MouseButton, Subscription, Window,
};

use super::SettingsView;
use crate::theme::ActiveTheme;

pub struct Modal {
    view: AnyView,
    _dismiss: Subscription,
}

impl SettingsView {
    /// Show `view` over the Settings window, replacing any dialog there.
    pub fn show_modal<V: ManagedView>(
        &mut self,
        view: Entity<V>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let dismiss = cx.subscribe_in(&view, window, |this, _, _: &DismissEvent, window, cx| {
            this.close_modal(window, cx)
        });
        window.focus(&view.focus_handle(cx));
        self.modal = Some(Modal {
            view: view.into(),
            _dismiss: dismiss,
        });
        cx.notify();
    }

    fn close_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.modal.take().is_some() {
            window.focus(&self.focus_handle);
            cx.notify();
        }
    }

    /// The open dialog on its backdrop, drawn over everything.
    pub(super) fn render_modal(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let modal = self.modal.as_ref()?;
        let backdrop = cx.theme().modal_backdrop;
        Some(
            div()
                .id("settings-modal")
                .absolute()
                .inset_0()
                .bg(backdrop)
                .flex()
                .items_center()
                .justify_center()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _, window, cx| this.close_modal(window, cx)),
                )
                .child(div().occlude().child(modal.view.clone()))
                .into_any_element(),
        )
    }
}
