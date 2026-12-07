//! Transient banners under the title strip (spec 14 "Notice banner",
//! "Error banner").
//!
//! From anywhere with an `App`: [`show`] for a notice that hides after 6 s,
//! [`show_sticky`] for one that stays until replaced, [`show_error`] for the
//! red error banner that stays until dismissed. Only one notice exists at a
//! time; a new one replaces the old one and restarts the timer.

use std::time::Duration;

use gpui::{
    div, prelude::*, px, App, Context, Global, IntoElement, ParentElement, Render, SharedString,
    Styled, Task, WeakEntity, Window,
};

use crate::theme::ActiveTheme;

const AUTO_HIDE: Duration = Duration::from_secs(6);

#[derive(Clone, Debug)]
pub struct Notice {
    pub message: SharedString,
    pub sticky: bool,
}

#[derive(Default)]
pub struct Notices {
    notice: Option<Notice>,
    error: Option<SharedString>,
    hide_task: Option<Task<()>>,
}

impl Notices {
    pub fn show(&mut self, notice: Notice, cx: &mut Context<Self>) {
        let sticky = notice.sticky;
        self.notice = Some(notice);
        // Replacing the task cancels the older auto-hide, so it can't hide
        // this newer notice.
        self.hide_task = (!sticky).then(|| {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(AUTO_HIDE).await;
                this.update(cx, |this, cx| {
                    this.notice = None;
                    cx.notify();
                })
                .ok();
            })
        });
        cx.notify();
    }

    pub fn show_error(&mut self, message: SharedString, cx: &mut Context<Self>) {
        self.error = Some(message);
        cx.notify();
    }

    pub fn dismiss_error(&mut self, cx: &mut Context<Self>) {
        self.error = None;
        cx.notify();
    }

    #[allow(dead_code)] // sticky notices are cleared by their owner
    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.notice = None;
        self.hide_task = None;
        cx.notify();
    }
}

impl Render for Notices {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let error = self.error.clone().map(|message| {
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(8.))
                .w_full()
                .px(px(16.))
                .py(px(6.))
                .bg(theme.error_banner)
                .text_color(theme.on_accent)
                .text_size(px(13.))
                .child("⚠")
                .child(div().flex_1().min_w_0().truncate().child(message))
                .child(
                    div()
                        .id("dismiss-error")
                        .px(px(6.))
                        .rounded(px(4.))
                        .cursor_pointer()
                        .hover(|s| s.bg(gpui::white().opacity(0.2)))
                        .child("✕")
                        .on_click(cx.listener(|this, _, _, cx| this.dismiss_error(cx))),
                )
        });
        let notice = self.notice.clone().map(|notice| {
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(8.))
                .w_full()
                .px(px(16.))
                .py(px(6.))
                .bg(theme.notice_banner)
                .text_color(theme.on_accent)
                .text_size(px(13.))
                .child("↻")
                .child(div().flex_1().min_w_0().truncate().child(notice.message))
        });
        div()
            .flex()
            .flex_col()
            .w_full()
            .children(error)
            .children(notice)
    }
}

/// Where notices go: the main window's notice area.
pub struct NoticesGlobal(pub WeakEntity<Notices>);

impl Global for NoticesGlobal {}

fn with_notices(cx: &mut App, f: impl FnOnce(&mut Notices, &mut Context<Notices>)) {
    let Some(entity) = cx.try_global::<NoticesGlobal>().and_then(|g| g.0.upgrade()) else {
        return;
    };
    entity.update(cx, f);
}

/// A notice that hides itself after 6 s.
pub fn show(cx: &mut App, message: impl Into<SharedString>) {
    let notice = Notice {
        message: message.into(),
        sticky: false,
    };
    log::info!("notice: {}", notice.message);
    with_notices(cx, |n, cx| n.show(notice, cx));
}

/// A notice that stays until another notice replaces it.
#[allow(dead_code)] // ejecting, syncing
pub fn show_sticky(cx: &mut App, message: impl Into<SharedString>) {
    let notice = Notice {
        message: message.into(),
        sticky: true,
    };
    with_notices(cx, |n, cx| n.show(notice, cx));
}

/// The red error banner; stays until dismissed or replaced.
pub fn show_error(cx: &mut App, message: impl Into<SharedString>) {
    let message = message.into();
    log::warn!("error banner: {message}");
    with_notices(cx, |n, cx| n.show_error(message, cx));
}
