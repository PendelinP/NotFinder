//! "Rename Bookmark" (spec 13 "Bookmarks"): a name for the bookmark alone,
//! any text, also with a `/`. The dialog says that the folder keeps its
//! name, and brings that back with "Use Folder Name" while the bookmark has
//! one of its own. So does an empty field. Return renames, Esc or a click on
//! the backdrop cancels.

use std::path::PathBuf;

use gpui::{
    div, prelude::*, px, App, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable,
    IntoElement, Render, SharedString, Subscription, Window,
};

use super::places::path_label;
use super::store::{self, Bookmark};
use crate::dialogs::common::{button, card, note, title, ButtonKind};
use crate::theme::ActiveTheme;
use crate::ui::{TextInput, TextInputEvent};

pub struct RenameBookmarkDialog {
    path: PathBuf,
    /// What the item is really called.
    real_name: String,
    /// The bookmark has a name of its own now.
    renamed: bool,
    /// "folder" or "file".
    kind: &'static str,
    input: Entity<TextInput>,
    _subscription: Subscription,
}

impl EventEmitter<DismissEvent> for RenameBookmarkDialog {}

impl Focusable for RenameBookmarkDialog {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

/// The bookmark's own name after `typed` was entered: none if that is what
/// the item is called anyway.
fn own_name(typed: &str, real_name: &str) -> Option<String> {
    let typed = typed.trim();
    (!typed.is_empty() && typed != real_name).then(|| typed.to_string())
}

impl RenameBookmarkDialog {
    pub fn new(mark: Bookmark, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let real_name = path_label(&mark.path, cx);
        let shown = mark.name.clone().unwrap_or_else(|| real_name.clone());
        let input = cx.new(|cx| {
            let mut input = TextInput::new(cx)
                .with_placeholder(real_name.clone())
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
        let kind = match store::is_folder(cx, &mark.path) {
            Some(false) => "file",
            _ => "folder",
        };
        RenameBookmarkDialog {
            path: mark.path,
            real_name,
            renamed: mark.name.is_some(),
            kind,
            input,
            _subscription: subscription,
        }
    }

    fn rename(&mut self, cx: &mut Context<Self>) {
        let name = own_name(self.input.read(cx).text(), &self.real_name);
        self.finish(name, cx);
    }

    fn finish(&mut self, name: Option<String>, cx: &mut Context<Self>) {
        let path = self.path.clone();
        store::update_bookmarks(cx, move |b| b.rename(&path, name.as_deref()));
        cx.emit(DismissEvent);
    }
}

impl Render for RenameBookmarkDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let (reset_label, hint): (SharedString, SharedString) = (
            match self.kind {
                "file" => "Use File Name".into(),
                _ => "Use Folder Name".into(),
            },
            format!(
                "Only the name in the sidebar changes. The {} is still called “{}”.",
                self.kind, self.real_name
            )
            .into(),
        );
        let reset = self.renamed.then(|| {
            button(
                "rename-bookmark-reset",
                reset_label,
                ButtonKind::Normal,
                true,
                cx,
            )
            .on_click(cx.listener(|this, _, _, cx| this.finish(None, cx)))
        });
        let cancel = button(
            "rename-bookmark-cancel",
            "Cancel",
            ButtonKind::Normal,
            true,
            cx,
        )
        .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent)));
        let rename = button(
            "rename-bookmark-ok",
            "Rename",
            ButtonKind::Primary,
            true,
            cx,
        )
        .on_click(cx.listener(|this, _, _, cx| this.rename(cx)));
        div().id("rename-bookmark").child(
            card(360., cx)
                .child(title("Rename Bookmark"))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_typed_as_a_name() {
        let name = |typed| own_name(typed, "Website");
        assert_eq!(name(" Clients/Website "), Some("Clients/Website".into()));
        assert_eq!(name("website"), Some("website".into()));
        // The folder's own name, however it is asked for.
        assert_eq!(name("Website"), None);
        assert_eq!(name(""), None);
        assert_eq!(name("  "), None);
    }
}
