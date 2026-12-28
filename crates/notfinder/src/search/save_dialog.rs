//! "Save Search" (spec 40 F14): an optional name and where the search
//! looks. Return saves, ↑ and ↓ choose the place, Esc or a click on the
//! backdrop cancels.

use gpui::{
    div, prelude::*, px, App, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable,
    IntoElement, KeyDownEvent, Render, SharedString, Subscription, Window,
};
use nf_core::entry::display_name;
use nf_i18n::{tf, tr};

use super::saved::{self, Draft, SavedSearch, Scope};
use crate::dialogs::common::{button, button_row, card, note, title, ButtonKind};
use crate::theme::ActiveTheme;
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

/// The choice `delta` places below `current`; it stops at both ends.
fn moved(scopes: &[Scope], current: Scope, delta: isize) -> Scope {
    let at = scopes.iter().position(|s| *s == current).unwrap_or(0);
    let to = at.saturating_add_signed(delta).min(scopes.len() - 1);
    scopes[to]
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
        let delta = match event.keystroke.key.as_str() {
            "up" => -1,
            "down" => 1,
            _ => return,
        };
        self.scope = moved(&self.scopes, self.scope, delta);
        cx.stop_propagation();
        cx.notify();
    }

    fn label(&self, scope: Scope) -> SharedString {
        let folder = self
            .draft
            .folder
            .as_deref()
            .map(display_name)
            .unwrap_or_default();
        match scope {
            Scope::Folder => tf!("Only “{folder}”").into(),
            Scope::Subfolders => tf!("“{folder}” and its subfolders").into(),
            Scope::Home => tr("The whole home folder").into(),
        }
    }

    fn choice(&self, ix: usize, scope: Scope, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let chosen = scope == self.scope;
        let circle = div().flex_none().size(px(14.)).rounded_full();
        let circle = if chosen {
            circle
                .border_4()
                .border_color(theme.accent)
                .bg(theme.on_accent)
        } else {
            circle.border_1().border_color(theme.text_dim)
        };
        div()
            .id(("save-search-scope", ix))
            .h(px(24.))
            .flex()
            .flex_row()
            .items_center()
            .gap(px(8.))
            .cursor_pointer()
            .text_color(if chosen { theme.text } else { theme.text_muted })
            .child(circle)
            .child(div().min_w_0().truncate().child(self.label(scope)))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.scope = scope;
                window.focus(&this.input.focus_handle(cx));
                cx.notify();
            }))
    }
}

impl Render for SaveSearchDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let hint = tf!(
            "Finds “{}”. Without a name, the sidebar shows the search itself.",
            self.draft.query.trim()
        );
        let choices: Vec<_> = self
            .scopes
            .clone()
            .into_iter()
            .enumerate()
            .map(|(ix, scope)| self.choice(ix, scope, cx).into_any_element())
            .collect();
        div()
            .id("save-search")
            .on_key_down(cx.listener(|this, event, _, cx| this.on_key(event, cx)))
            .child(
                card(400., cx)
                    .child(title(tr("Save Search")))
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
                    .child(note(hint, cx))
                    .child(note(tr("Search in"), cx).pt(px(2.)))
                    .child(div().flex().flex_col().children(choices))
                    .child(
                        button_row()
                            .child(
                                button(
                                    "save-search-cancel",
                                    tr("Cancel"),
                                    ButtonKind::Normal,
                                    true,
                                    cx,
                                )
                                .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent))),
                            )
                            .child(
                                button("save-search-ok", tr("Save"), ButtonKind::Primary, true, cx)
                                    .on_click(cx.listener(|this, _, _, cx| this.save(cx))),
                            ),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrows_stop_at_the_first_and_last_place() {
        use Scope::*;
        let all = [Folder, Subfolders, Home];
        assert_eq!(moved(&all, Folder, 1), Subfolders);
        assert_eq!(moved(&all, Folder, -1), Folder);
        assert_eq!(moved(&all, Home, 1), Home);
        assert_eq!(moved(&all, Home, -1), Subfolders);
        assert_eq!(moved(&[Home], Home, 1), Home);
    }
}
