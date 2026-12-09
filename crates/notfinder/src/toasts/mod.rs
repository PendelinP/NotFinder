//! Toasts (spec 14 "Toasts"): floating cards in the main window's
//! bottom-right corner, stacked above the job progress panel. From the
//! corner upwards: the notice toast, the error toast, the update toast.
//!
//! Callers don't use this module directly: notices and errors go through
//! `crate::notices`, the update toast follows the updater's state
//! (`updater/toast.rs`). The rules (replacing, auto-hide, hover pause,
//! fading out) live in [`model`].

pub mod card;
pub mod model;

use gpui::{
    div, prelude::*, App, Context, Entity, Global, IntoElement, Render, SharedString, WeakEntity,
    Window,
};

use crate::theme::ActiveTheme;
use model::Timer;
pub use model::ToastId;

#[derive(Default)]
pub struct Toasts {
    model: model::Toasts,
}

impl Toasts {
    pub fn show_notice(
        &mut self,
        message: SharedString,
        sticky: bool,
        cx: &mut Context<Self>,
    ) -> Option<ToastId> {
        let timer = self.model.show_notice(message, sticky);
        self.start(timer, cx);
        self.model.notice().map(|n| n.id)
    }

    pub fn update_sticky(&mut self, id: ToastId, message: SharedString, cx: &mut Context<Self>) {
        let timer = self.model.update_sticky(id, message);
        self.start(timer, cx);
    }

    pub fn clear_sticky(&mut self, id: ToastId, cx: &mut Context<Self>) {
        let timer = self.model.clear_sticky(id);
        self.start(timer, cx);
    }

    pub fn show_error(&mut self, message: SharedString, cx: &mut Context<Self>) -> ToastId {
        let id = self.model.show_error(message);
        cx.notify();
        id
    }

    pub fn dismiss_error(&mut self, id: ToastId, cx: &mut Context<Self>) {
        let timer = self.model.dismiss_error(id);
        self.start(timer, cx);
    }

    pub fn close_notice(&mut self, cx: &mut Context<Self>) {
        let timer = self.model.close_notice();
        self.start(timer, cx);
    }

    pub fn close_error(&mut self, cx: &mut Context<Self>) {
        let timer = self.model.close_error();
        self.start(timer, cx);
    }

    fn set_hovered(&mut self, hovered: bool, cx: &mut Context<Self>) {
        let timer = self.model.set_hovered(hovered);
        self.start(timer, cx);
    }

    fn set_error_hovered(&mut self, hovered: bool, cx: &mut Context<Self>) {
        self.model.set_error_hovered(hovered);
        cx.notify();
    }

    /// Repaint, and run `timer` if the model asked for one. A timer that a
    /// newer change superseded fires harmlessly (the model ignores it).
    fn start(&mut self, timer: Option<Timer>, cx: &mut Context<Self>) {
        cx.notify();
        let Some(timer) = timer else {
            return;
        };
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(timer.after).await;
            this.update(cx, |this, cx| {
                let next = this.model.fire(timer.ticket);
                this.start(next, cx);
            })
            .ok();
        })
        .detach();
    }
}

impl Render for Toasts {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let update = crate::updater::toast::render(cx);
        let expanded = self.model.error_expanded();
        let error = self.model.error().cloned().map(|error| {
            let close = card::close("error-toast-close", &theme)
                .on_click(cx.listener(|this, _, _, cx| this.close_error(cx)));
            let body = card::card("error-toast", &theme)
                .border_color(theme.error)
                .on_hover(
                    cx.listener(|this, hovered: &bool, _, cx| this.set_error_hovered(*hovered, cx)),
                )
                .child(card::row(
                    "⚠",
                    theme.error,
                    error.message,
                    (!expanded).then_some(card::ERROR_LINES),
                    Some(close.into_any_element()),
                ));
            card::animate(body, "error-toast-anim", error.leaving)
        });
        let notice = self.model.notice().cloned().map(|notice| {
            let close = card::close("notice-toast-close", &theme)
                .on_click(cx.listener(|this, _, _, cx| this.close_notice(cx)));
            let body = card::card("notice-toast", &theme)
                .on_hover(cx.listener(|this, hovered: &bool, _, cx| this.set_hovered(*hovered, cx)))
                .child(card::row(
                    "↻",
                    theme.accent,
                    notice.message,
                    Some(card::NOTICE_LINES),
                    Some(close.into_any_element()),
                ));
            card::animate(body, "notice-toast-anim", notice.leaving)
        });
        div()
            .w_full()
            .flex()
            .flex_col()
            .gap(card::GAP)
            .children(update)
            .children(error)
            .children(notice)
    }
}

/// Where notices and errors go: the main window's toasts.
pub struct ToastsGlobal(pub WeakEntity<Toasts>);

impl Global for ToastsGlobal {}

/// Run `f` on the main window's toasts, if that window exists.
pub fn with_toasts<R>(
    cx: &mut App,
    f: impl FnOnce(&mut Toasts, &mut Context<Toasts>) -> R,
) -> Option<R> {
    let entity = cx.try_global::<ToastsGlobal>()?.0.upgrade()?;
    Some(entity.update(cx, f))
}

/// The bottom-right column: the toasts, then the job progress panel in the
/// corner. Render it as a child of the workspace's main row (the row above
/// the status bar, which must be `relative`), so it keeps clear of the
/// status bar and the terminal bar below it.
pub fn column(toasts: &Entity<Toasts>, cx: &mut App) -> impl IntoElement {
    div()
        .absolute()
        .right(card::INSET)
        .bottom(card::INSET)
        .w(card::WIDTH)
        .flex()
        .flex_col()
        .child(toasts.clone())
        .child(crate::ops::jobs_panel(cx))
}
