//! "Save Search" (spec 40 F14): an optional name and where the search
//! looks. Return saves, ↑ and ↓ choose the place, Esc or a click on the
//! backdrop cancels.

use gpui::{
    div, prelude::*, px, App, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable,
    IntoElement, KeyDownEvent, Render, Subscription, Window,
};
use nf_i18n::{tf, tr};

use super::places::place_choices;
use super::saved::{self, Draft, SavedSearch, Scope};
use crate::dialogs::common::{
    button, button_row, card, moved, note, text_field, title, ButtonKind,
};
use crate::ui::{TextInput, TextInputEvent};

pub struct SaveSearchDialog {
    draft: Draft,
    scopes: Vec<Scope>,
    scope: Scope,
    input: Entity<TextInput>,
    _subscription: Subscription,
}

impl EventEmitter<DismissEvent> for SaveSearchDialog {}

impl Focusable for SaveSearchDialog {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

impl SaveSearchDialog {
    pub fn new(draft: Draft, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let scopes = draft.scopes(&nf_core::places::home_dir());
        let current = draft.current();
        // Saving a search again is how to see and change its name.
        let name = saved::find(&current, cx)
            .and_then(|s| s.name)
            .unwrap_or_default();
        let input = cx.new(|cx| {
            let mut input = TextInput::new(cx)
                .with_placeholder(tr("Name"))
                .with_text(name.clone());
            input.select(0..name.len(), cx);
            input
        });
        let subscription = cx.subscribe_in(
            &input,
            window,
            |this, _, event: &TextInputEvent, _, cx| match event {
                TextInputEvent::Submit => this.save(cx),
                TextInputEvent::Cancel => cx.emit(DismissEvent),
                TextInputEvent::Changed => {}
            },
        );
        SaveSearchDialog {
            draft,
            scopes,
            scope: current.scope,
            input,
            _subscription: subscription,
        }
    }

    fn save(&mut self, cx: &mut Context<Self>) {
        let search = self.draft.search(self.scope);
        let name = saved::own_name(self.input.read(cx).text(), &search);
        saved::save(SavedSearch { name, ..search }, cx);
        cx.emit(DismissEvent);
    }

    fn on_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        if let Some(scope) = moved(&event.keystroke.key, &self.scopes, self.scope) {
            self.scope = scope;
            cx.stop_propagation();
            cx.notify();
        }
    }
}

impl Render for SaveSearchDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let hint = tf!(
            "Finds “{}”. Without a name, the sidebar shows the search itself.",
            self.draft.query.trim()
        );
        let folder = self.draft.folder.as_deref();
        let choices: Vec<_> = place_choices(&self.scopes, self.scope, folder, cx)
            .map(|(scope, choice)| {
                choice.on_click(cx.listener(move |this, _, window, cx| {
                    this.scope = scope;
                    window.focus(&this.input.focus_handle(cx));
                    cx.notify();
                }))
            })
            .collect();
        let normal = ButtonKind::Normal;
        let cancel = button("save-search-cancel", tr("Cancel"), normal, true, cx)
            .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent)));
        let save = button("save-search-ok", tr("Save"), ButtonKind::Primary, true, cx)
            .on_click(cx.listener(|this, _, _, cx| this.save(cx)));
        div()
            .id("save-search")
            .on_key_down(cx.listener(|this, event, _, cx| this.on_key(event, cx)))
            .child(
                card(400., cx)
                    .child(title(tr("Save Search")))
                    .child(text_field(&self.input, true, cx))
                    .child(note(hint, cx))
                    .child(note(tr("Search in"), cx).pt(px(2.)))
                    .child(div().flex().flex_col().children(choices))
                    .child(button_row().child(cancel).child(save)),
            )
    }
}
