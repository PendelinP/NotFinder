//! Toasts (spec 14 "Toasts"): floating cards in the main window's
//! bottom-right corner, stacked above the job progress panel. From the
//! corner upwards: the notice toast, the error toast, the update toast.
//! With several main windows they show in the front one and move along when
//! the user switches.
//!
//! Callers don't use this module directly: notices and errors go through
//! `crate::notices`, the update toast follows the updater's state
//! (`updater/toast.rs`). The rules (replacing, auto-hide, hover pause,
//! fading out) live in [`model`].

pub mod card;
pub mod model;

use gpui::{
    canvas, div, prelude::*, px, App, Bounds, Context, Entity, Global, IntoElement, Pixels, Render,
    SharedString, Window,
};

use crate::theme::ActiveTheme;
use crate::workspace::windows;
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

/// The app's toasts. They outlive the windows: what is reported while none
/// is open shows in the next one.
struct ToastsGlobal(Entity<Toasts>);

impl Global for ToastsGlobal {}

fn toasts(cx: &mut App) -> Entity<Toasts> {
    if let Some(global) = cx.try_global::<ToastsGlobal>() {
        return global.0.clone();
    }
    let entity = cx.new(|_| Toasts::default());
    cx.set_global(ToastsGlobal(entity.clone()));
    entity
}

/// Run `f` on the app's toasts.
pub fn with_toasts<R>(cx: &mut App, f: impl FnOnce(&mut Toasts, &mut Context<Toasts>) -> R) -> R {
    toasts(cx).update(cx, f)
}

/// The toasts show in another window now, where the pointer isn't on them.
pub fn moved(cx: &mut App) {
    with_toasts(cx, |toasts, cx| {
        toasts.set_hovered(false, cx);
        toasts.set_error_hovered(false, cx);
    });
}

/// How tall the toast column was when last drawn (0 when it shows nothing).
#[derive(Default)]
struct ColumnHeight(Pixels);

impl Global for ColumnHeight {}

fn column_height(cx: &App) -> Pixels {
    cx.try_global::<ColumnHeight>().map_or(px(0.), |h| h.0)
}

/// Empty rows of `row_height` a listing in `window` adds after its last
/// row, so the last rows can scroll clear of the toast column (spec 14
/// "Toasts").
pub fn spacer_rows(row_height: Pixels, window: &Window, cx: &App) -> usize {
    if !windows::is_front(window, cx) {
        return 0;
    }
    rows_for_room(column_height(cx), row_height)
}

/// Rows covering a column `height` tall plus its inset; none for an empty
/// column.
fn rows_for_room(height: Pixels, row_height: Pixels) -> usize {
    if height <= px(0.) || row_height <= px(0.) {
        return 0;
    }
    ((height + card::INSET) / row_height).ceil() as usize
}

/// The bottom-right column: the toasts, then the job progress panel in the
/// corner. Only the front main window has it. Render it as a child of the
/// workspace's main row (the row above the status bar, which must be
/// `relative`), so it keeps clear of the status bar and the terminal bar
/// below it, and `above` the bottom of that row.
pub fn column(above: Pixels, window: &Window, cx: &mut App) -> Option<impl IntoElement> {
    if !windows::is_front(window, cx) {
        return None;
    }
    let column = div()
        .absolute()
        .right(card::INSET)
        .bottom(card::INSET + above)
        .w(card::WIDTH)
        .flex()
        .flex_col()
        .child(toasts(cx))
        .child(crate::ops::jobs_panel(cx))
        .child(
            canvas(record_height, |_, _, _, _| {})
                .absolute()
                .size_full(),
        );
    Some(column)
}

/// Remember the column's height for [`spacer_rows`]; when it changed, draw
/// again so the listings pick it up.
fn record_height(bounds: Bounds<Pixels>, _: &mut Window, cx: &mut App) {
    let height = bounds.size.height;
    if (height - column_height(cx)).abs() < px(0.5) {
        return;
    }
    cx.set_global(ColumnHeight(height));
    cx.defer(|cx| cx.refresh_windows());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_column_needs_no_spacer_rows() {
        assert_eq!(rows_for_room(px(0.), px(22.)), 0);
    }

    #[test]
    fn spacer_rows_cover_the_column_and_its_inset() {
        // 80 px of toasts + 12 px inset = 92 px: five 22 px rows.
        assert_eq!(rows_for_room(px(80.), px(22.)), 5);
        assert_eq!(rows_for_room(px(76.), px(22.)), 4);
    }
}
