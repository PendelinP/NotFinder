//! "Save Search" for a Find Files form (spec 40 F14, F32): an optional name.
//! In a tab that shows a saved search, whose form was changed, it asks
//! whether to change that one or to save another. Return saves, ↑ and ↓
//! choose, Esc or a click on the backdrop cancels.

use gpui::{
    div, prelude::*, px, App, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable,
    IntoElement, KeyDownEvent, Render, Subscription, Window,
};
use nf_i18n::{tf, tr};

use super::saved::{self, SavedSearch};
use super::saved_actions;
use crate::dialogs::common::{
    button, button_row, card, choice, moved, note, text_field, title, ButtonKind,
};
use crate::find::form::Form;
use crate::find::FindHandle;
use crate::ui::{TextInput, TextInputEvent};

/// What becomes of the saved search the tab was opened from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Keep {
    /// It looks for the new form from now on.
    Changed,
    /// It stays, next to a new one.
    Both,
}

const CHOICES: [Keep; 2] = [Keep::Changed, Keep::Both];

pub struct SaveFindDialog {
    handle: FindHandle,
    form: Form,
    /// The saved search the tab was opened from.
    old: Option<SavedSearch>,
    keep: Keep,
    input: Entity<TextInput>,
    _subscription: Subscription,
}

impl EventEmitter<DismissEvent> for SaveFindDialog {}

impl Focusable for SaveFindDialog {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

impl SaveFindDialog {
    /// `old`: the saved search the tab of `handle` shows, if any.
    pub fn new(
        handle: FindHandle,
        old: Option<SavedSearch>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let name = old.as_ref().and_then(|s| s.name.clone());
        let name = name.unwrap_or_default();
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
            |this, _, event: &TextInputEvent, window, cx| match event {
                TextInputEvent::Submit => this.save(window, cx),
                TextInputEvent::Cancel => cx.emit(DismissEvent),
                TextInputEvent::Changed => {}
            },
        );
        SaveFindDialog {
            form: handle.form().unwrap_or_default(),
            handle,
            old,
            keep: Keep::Changed,
            input,
            _subscription: subscription,
        }
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let search = SavedSearch::find_files(self.form.clone());
        let name = saved::own_name(self.input.read(cx).text(), &search);
        let search = SavedSearch { name, ..search };
        match self.old.as_ref().filter(|_| self.keep == Keep::Changed) {
            Some(old) => saved::change(old, search, cx),
            None => saved::save(search, cx),
        }
        // The tab shows this one from now on.
        self.handle.set_saved(self.form.clone());
        cx.emit(DismissEvent);
        if self.handle.is_outdated() {
            window.defer(cx, saved_actions::search_again);
        }
    }

    fn choose(&mut self, keep: Keep, cx: &mut Context<Self>) {
        self.keep = keep;
        // Two searches needn't have one name, so another one starts without
        // it; a name typed meanwhile stays.
        let old = self.old.as_ref().and_then(|s| s.name.clone());
        let old = old.unwrap_or_default();
        self.input.update(cx, |input, cx| match keep {
            Keep::Changed if input.text().is_empty() => input.set_text(old, cx),
            Keep::Both if input.text() == old => input.set_text("", cx),
            _ => {}
        });
        cx.notify();
    }

    fn on_key(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        if self.old.is_none() {
            return;
        }
        if let Some(keep) = moved(&event.keystroke.key, &CHOICES, self.keep) {
            self.choose(keep, cx);
            cx.stop_propagation();
        }
    }

    fn choices(&self, old: &SavedSearch, cx: &mut Context<Self>) -> impl IntoElement {
        let choices = CHOICES.map(|keep| {
            let (id, label) = match keep {
                Keep::Changed => ("save-find-change", tf!("Change {}", old.shown())),
                Keep::Both => ("save-find-new", tr("Save as another search").to_string()),
            };
            choice(id, label, self.keep == keep, cx).on_click(cx.listener(
                move |this, _, window, cx| {
                    this.choose(keep, cx);
                    window.focus(&this.input.focus_handle(cx));
                },
            ))
        });
        div().pt(px(2.)).flex().flex_col().children(choices)
    }
}

impl Render for SaveFindDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let hint = tf!(
            "Saves the whole form: {}. Without a name, the sidebar shows the search itself.",
            SavedSearch::find_files(self.form.clone()).summary()
        );
        let choices = self
            .old
            .clone()
            .map(|old| self.choices(&old, cx).into_any_element());
        let normal = ButtonKind::Normal;
        let cancel = button("save-find-cancel", tr("Cancel"), normal, true, cx)
            .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent)));
        let save = button("save-find-ok", tr("Save"), ButtonKind::Primary, true, cx)
            .on_click(cx.listener(|this, _, window, cx| this.save(window, cx)));
        div()
            .id("save-find")
            .on_key_down(cx.listener(|this, event, _, cx| this.on_key(event, cx)))
            .child(
                card(400., cx)
                    .child(title(tr("Save Search")))
                    .child(text_field(&self.input, true, cx))
                    .child(note(hint, cx))
                    .children(choices)
                    .child(button_row().child(cancel).child(save)),
            )
    }
}
