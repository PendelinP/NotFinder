//! "Edit Saved Search" and "Edit Search" (spec 40 F14): what a search looks
//! for and where, for a saved one its name, too. Return takes the changes,
//! Tab goes to the other field, ↑ and ↓ choose the place, Esc or a click on
//! the backdrop cancels. A tab that shows the search then shows the new one.

use gpui::{
    div, prelude::*, px, App, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable,
    IntoElement, KeyDownEvent, Render, Subscription, Window,
};
use nf_i18n::{tr, tr_in};

use super::places::place_choices;
use super::saved::{self, Draft, SavedSearch, Scope};
use super::saved_actions;
use crate::dialogs::common::{
    button, button_row, card, moved, note, text_field, title, ButtonKind,
};
use crate::ui::{TextInput, TextInputEvent};

pub struct EditSearchDialog {
    /// The saved search being changed; none for the one a tab shows.
    saved: Option<SavedSearch>,
    /// The search as it was, with the folder to choose.
    draft: Draft,
    scopes: Vec<Scope>,
    scope: Scope,
    name: Entity<TextInput>,
    query: Entity<TextInput>,
    _subscriptions: [Subscription; 2],
}

impl EventEmitter<DismissEvent> for EditSearchDialog {}

impl Focusable for EditSearchDialog {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.query.focus_handle(cx)
    }
}

/// The places for `query`, and the one that is chosen now: `chosen` while
/// it is there.
fn places(draft: &Draft, query: &str, chosen: Scope) -> (Vec<Scope>, Scope) {
    let draft = Draft {
        query: query.to_string(),
        ..draft.clone()
    };
    let scopes = draft.scopes(&nf_core::places::home_dir());
    let scope = match scopes.contains(&chosen) {
        true => chosen,
        false => scopes.first().copied().unwrap_or(Scope::Home),
    };
    (scopes, scope)
}

impl EditSearchDialog {
    pub fn new(
        saved: Option<SavedSearch>,
        draft: Draft,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let name = saved.as_ref().and_then(|s| s.name.clone());
        let name = cx.new(|cx| TextInput::new(cx).with_text(name.unwrap_or_default()));
        let query = cx.new(|cx| TextInput::new(cx).with_text(draft.query.trim()));
        let subscriptions = [&name, &query].map(|input| {
            cx.subscribe_in(input, window, |this, _, event, window, cx| match event {
                TextInputEvent::Submit => this.finish(window, cx),
                TextInputEvent::Cancel => cx.emit(DismissEvent),
                TextInputEvent::Changed => this.on_typed(cx),
            })
        });
        let current = draft.current().scope;
        let (scopes, scope) = places(&draft, &draft.query, current);
        let dialog = EditSearchDialog {
            saved,
            draft,
            scopes,
            scope,
            name,
            query,
            _subscriptions: subscriptions,
        };
        dialog.show_summary(cx);
        dialog
    }

    fn on_typed(&mut self, cx: &mut Context<Self>) {
        // Not every place fits every query.
        let query = self.query.read(cx).text().to_string();
        (self.scopes, self.scope) = places(&self.draft, &query, self.scope);
        self.show_summary(cx);
        cx.notify();
    }

    fn choose(&mut self, scope: Scope, cx: &mut Context<Self>) {
        self.scope = scope;
        self.show_summary(cx);
        cx.notify();
    }

    /// An empty name field says what the sidebar shows without a name.
    fn show_summary(&self, cx: &mut Context<Self>) {
        let summary = self.edited(cx).map(|search| search.summary());
        self.name.update(cx, |name, cx| {
            name.set_placeholder(summary.unwrap_or_default(), cx)
        });
    }

    /// The search as it is typed; none while there is nothing to look for.
    fn edited(&self, cx: &App) -> Option<SavedSearch> {
        let query = self.query.read(cx).text().trim().to_string();
        let draft = Draft {
            query,
            ..self.draft.clone()
        };
        let search = draft.search(self.scope);
        let name = self
            .saved
            .as_ref()
            .and_then(|_| saved::own_name(self.name.read(cx).text(), &search));
        (!draft.query.is_empty()).then_some(SavedSearch { name, ..search })
    }

    fn finish(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(new) = self.edited(cx) else {
            return;
        };
        let old = self.draft.current();
        if let Some(saved) = &self.saved {
            saved::change(saved, new.clone(), cx);
        }
        cx.emit(DismissEvent);
        // Once the dialog is closed, so that the keyboard goes to the tab.
        let always = self.saved.is_none();
        window.defer(cx, move |window, cx| {
            saved_actions::show_edited(&old, new, always, window, cx)
        });
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let key = event.keystroke.key.as_str();
        if let Some(scope) = moved(key, &self.scopes, self.scope) {
            self.choose(scope, cx);
        } else if key == "tab" && self.saved.is_some() {
            let name = self.name.focus_handle(cx);
            let next = match name.is_focused(window) {
                true => self.query.focus_handle(cx),
                false => name,
            };
            window.focus(&next);
        } else {
            return;
        }
        cx.stop_propagation();
        cx.notify();
    }
}

impl Render for EditSearchDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let field = |label: &'static str, input: &Entity<TextInput>, cx: &App| {
            let focused = input.focus_handle(cx).is_focused(window);
            div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(note(label, cx))
                .child(text_field(input, focused, cx))
        };
        let (heading, action) = match self.saved {
            Some(_) => (tr("Edit Saved Search"), tr("Save")),
            None => (tr("Edit Search"), tr_in("button", "Search")),
        };
        let name = self
            .saved
            .is_some()
            .then(|| field(tr("Name"), &self.name, cx));
        let query = field(tr("Search for"), &self.query, cx);
        let folder = self.draft.folder.as_deref();
        let choices: Vec<_> = place_choices(&self.scopes, self.scope, folder, cx)
            .map(|(scope, choice)| {
                choice.on_click(cx.listener(move |this, _, _, cx| this.choose(scope, cx)))
            })
            .collect();
        let normal = ButtonKind::Normal;
        let cancel = button("edit-search-cancel", tr("Cancel"), normal, true, cx)
            .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent)));
        let ready = self.edited(cx).is_some();
        let done = button("edit-search-ok", action, ButtonKind::Primary, ready, cx)
            .on_click(cx.listener(|this, _, window, cx| this.finish(window, cx)));
        div()
            .id("edit-search")
            .on_key_down(cx.listener(|this, event, window, cx| this.on_key(event, window, cx)))
            .child(
                card(400., cx)
                    .child(title(heading))
                    .children(name)
                    .child(query)
                    .child(note(tr("Search in"), cx).pt(px(2.)))
                    .child(div().flex().flex_col().children(choices))
                    .child(button_row().child(cancel).child(done)),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_places_follow_the_query() {
        use Scope::*;
        let draft = Draft {
            query: "img".into(),
            folder: Some("/Work".into()),
            scope: Home,
        };
        let all = vec![Folder, Subfolders, Home];
        assert_eq!(places(&draft, "img", Home), (all.clone(), Home));
        assert_eq!(places(&draft, "img", Folder), (all, Folder));
        // The filter of a folder doesn't know this syntax.
        let fewer = vec![Subfolders, Home];
        assert_eq!(places(&draft, "^img", Folder), (fewer, Subfolders));
        let nowhere = Draft {
            folder: None,
            ..draft
        };
        assert_eq!(places(&nowhere, "img", Home), (vec![Home], Home));
    }
}
