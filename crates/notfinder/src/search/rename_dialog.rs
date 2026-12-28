//! "Rename Saved Search" (spec 40 F14): another name in the sidebar. The
//! dialog says what the search finds and gives the name up again with "Use
//! Search Text" while there is one. So does an empty field. Return renames,
//! Esc or a click on the backdrop cancels.

use gpui::{
    div, prelude::*, px, App, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable,
    IntoElement, Render, Subscription, Window,
};
use nf_i18n::{tf, tr};

use super::saved::{self, SavedSearch};
use crate::dialogs::common::{button, card, note, title, ButtonKind};
use crate::theme::ActiveTheme;
use crate::ui::{TextInput, TextInputEvent};

/// The dialog's width where the buttons fit into it.
const MIN_WIDTH: f32 = 400.;

pub struct RenameSavedSearchDialog {
    search: SavedSearch,
    input: Entity<TextInput>,
    _subscription: Subscription,
}

impl EventEmitter<DismissEvent> for RenameSavedSearchDialog {}

impl Focusable for RenameSavedSearchDialog {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

impl RenameSavedSearchDialog {
    pub fn new(search: SavedSearch, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let shown = search.title();
        let input = cx.new(|cx| {
            let mut input = TextInput::new(cx)
                .with_placeholder(search.summary())
                .with_text(shown.clone());
            input.select(0..shown.len(), cx);
            input
        });
        let subscription = cx.subscribe_in(
            &input,
            window,
            |this, _, event: &TextInputEvent, _, cx| match event {
                TextInputEvent::Submit => this.rename(cx),
                TextInputEvent::Cancel => cx.emit(DismissEvent),
                TextInputEvent::Changed => {}
            },
        );
        RenameSavedSearchDialog {
            search,
            input,
            _subscription: subscription,
        }
    }

    fn rename(&mut self, cx: &mut Context<Self>) {
        let name = saved::own_name(self.input.read(cx).text(), &self.search);
        self.finish(name, cx);
    }

    fn finish(&mut self, name: Option<String>, cx: &mut Context<Self>) {
        saved::rename(&self.search, name, cx);
        cx.emit(DismissEvent);
    }
}

impl Render for RenameSavedSearchDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let hint = tf!(
            "Only the name in the sidebar changes. It still finds {}.",
            self.search.summary()
        );
        let normal = |id: &'static str, label: &'static str, cx: &App| {
            button(id, label, ButtonKind::Normal, true, cx)
        };
        let reset = self.search.name.is_some().then(|| {
            normal("rename-search-reset", tr("Use Search Text"), cx)
                .on_click(cx.listener(|this, _, _, cx| this.finish(None, cx)))
        });
        let cancel = normal("rename-search-cancel", tr("Cancel"), cx)
            .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent)));
        let rename = button(
            "rename-search-ok",
            tr("Rename"),
            ButtonKind::Primary,
            true,
            cx,
        )
        .on_click(cx.listener(|this, _, _, cx| this.rename(cx)));
        div().id("rename-search").child(
            // As wide as the buttons need in the language, side by side.
            card(MIN_WIDTH, cx)
                .w_auto()
                .min_w(px(MIN_WIDTH))
                .child(title(tr("Rename Saved Search")))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .px(px(8.))
                        .rounded(px(6.))
                        .bg(theme.background)
                        .border_1()
                        .border_color(theme.accent)
                        .child(self.input.clone()),
                )
                // Only the buttons make it wider, not this text.
                .child(note(hint, cx).max_w(px(MIN_WIDTH - 38.)))
                .child(
                    div()
                        .pt(px(6.))
                        .flex()
                        .flex_row()
                        .gap(px(8.))
                        .children(reset)
                        .child(div().flex_1())
                        .child(cancel)
                        .child(rename),
                ),
        )
    }
}
