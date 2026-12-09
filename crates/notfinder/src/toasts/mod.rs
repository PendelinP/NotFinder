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

#[derive(Default)]
pub struct Toasts {
    model: model::Toasts,
}

impl Toasts {
    pub fn show_notice(&mut self, message: SharedString, sticky: bool, cx: &mut Context<Self>) {
        let timer = self.model.show_notice(message, sticky);
        self.start(timer, cx);
    }

    pub fn show_error(&mut self, message: SharedString, cx: &mut Context<Self>) {
        self.model.show_error(message);
        cx.notify();
    }

    pub fn close_notice(&mut self, cx: &mut Context<Self>) {
        let timer = self.model.close_notice();
        self.start(timer, cx);
    }

    pub fn close_error(&mut self, cx: &mut Context<Self>) {
        let timer = self.model.close_error();
        self.start(timer, cx);
    }

    pub fn clear_notice(&mut self, cx: &mut Context<Self>) {
        self.model.clear_notice();
        cx.notify();
    }

    fn set_hovered(&mut self, hovered: bool, cx: &mut Context<Self>) {
        let timer = self.model.set_hovered(hovered);
        self.start(timer, cx);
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
        let error = self.model.error().cloned().map(|error| {
            let close = card::close("error-toast-close", &theme)
                .on_click(cx.listener(|this, _, _, cx| this.close_error(cx)));
            let body = card::card("error-toast", &theme)
                .border_color(theme.error)
                .child(card::row(
                    "⚠",
                    theme.error,
                    error.message,
                    Some(close.into_any_element()),
                ));
            if error.leaving {
                card::leave(body, "error-toast-leave")
            } else {
                card::appear(body, "error-toast-appear")
            }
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
                    Some(close.into_any_element()),
                ));
            if notice.leaving {
                card::leave(body, "notice-toast-leave")
            } else {
                card::appear(body, "notice-toast-appear")
            }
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
pub fn with(cx: &mut App, f: impl FnOnce(&mut Toasts, &mut Context<Toasts>)) {
    let Some(entity) = cx.try_global::<ToastsGlobal>().and_then(|g| g.0.upgrade()) else {
        return;
    };
    entity.update(cx, f);
}

/// The bottom-right column: the toasts, then the job progress panel in the
/// corner. Render it as a child of the workspace root.
pub fn column(toasts: &Entity<Toasts>, cx: &mut App) -> impl IntoElement {
    div()
        .absolute()
        .right(card::INSET)
        .bottom(crate::status_bar::HEIGHT + card::INSET)
        .w(card::WIDTH)
        .flex()
        .flex_col()
        .child(toasts.clone())
        .child(crate::ops::jobs_panel(cx))
}
