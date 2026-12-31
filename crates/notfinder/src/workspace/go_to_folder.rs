//! "Go to Folder…" (⇧⌘G): a small overlay with a path field. Return
//! expands `~` and opens the folder; Esc closes it. (Spec 14 places the
//! path editor in the path bar; this overlay is the stand-in until then.)

use std::path::PathBuf;

use gpui::{
    div, prelude::*, px, App, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable,
    FontWeight, IntoElement, Render, SharedString, Subscription, Window,
};
use nf_i18n::{tf, tr};

use nf_core::package::GoTarget;

use crate::theme::ActiveTheme;
use crate::ui::{TextInput, TextInputEvent};

pub enum GoToFolderEvent {
    /// Open the folder, selecting the named item (a package or a file
    /// that was typed) once it is listed.
    Go(PathBuf, Option<String>),
}

pub struct GoToFolder {
    input: Entity<TextInput>,
    error: Option<SharedString>,
    _subscription: Subscription,
}

impl EventEmitter<DismissEvent> for GoToFolder {}
impl EventEmitter<GoToFolderEvent> for GoToFolder {}

impl Focusable for GoToFolder {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

/// Expand a leading `~` to the home folder.
pub fn expand_tilde(text: &str, home: &std::path::Path) -> PathBuf {
    let text = text.trim();
    if text == "~" {
        home.to_path_buf()
    } else if let Some(rest) = text.strip_prefix("~/") {
        home.join(rest)
    } else {
        PathBuf::from(text)
    }
}

impl GoToFolder {
    pub fn new(current: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let text = current.map(|p| p.display().to_string()).unwrap_or_default();
        let input = cx.new(|cx| {
            TextInput::new(cx)
                .with_text(text)
                .with_placeholder(tr("Enter a folder path"))
        });
        let subscription = cx.subscribe_in(
            &input,
            window,
            |this, _, event: &TextInputEvent, _, cx| match event {
                TextInputEvent::Submit => this.submit(cx),
                TextInputEvent::Cancel => cx.emit(DismissEvent),
                TextInputEvent::Changed => {
                    if this.error.take().is_some() {
                        cx.notify();
                    }
                }
            },
        );
        GoToFolder {
            input,
            error: None,
            _subscription: subscription,
        }
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        let path = expand_tilde(self.input.read(cx).text(), &nf_core::places::home_dir());
        // A folder opens; an app (any package) or a file is shown selected
        // in its folder (spec 40 F23).
        let check = path.clone();
        let target = cx
            .background_executor()
            .spawn(async move { nf_core::package::go_target(&check) });
        cx.spawn(async move |this, cx| {
            let target = target.await;
            this.update(cx, |this, cx| {
                let event = match target {
                    GoTarget::Folder(folder) => GoToFolderEvent::Go(folder, None),
                    GoTarget::Reveal { folder, name } => GoToFolderEvent::Go(folder, Some(name)),
                    GoTarget::Missing => {
                        this.error =
                            Some(tf!("There is no folder at “{}”.", path.display()).into());
                        cx.notify();
                        return;
                    }
                };
                cx.emit(event);
                cx.emit(DismissEvent);
            })
            .ok();
        })
        .detach();
    }
}

impl Render for GoToFolder {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let border = if self.error.is_some() {
            theme.error
        } else {
            theme.accent
        };
        div()
            .w(px(520.))
            .p(px(16.))
            .flex()
            .flex_col()
            .gap(px(8.))
            .rounded(px(10.))
            .bg(theme.surface)
            .border_1()
            .border_color(theme.border_strong)
            .shadow_lg()
            .text_size(px(13.))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.text)
                    .child(tr("Go to Folder")),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .px(px(8.))
                    .rounded(px(6.))
                    .bg(theme.background)
                    .border_1()
                    .border_color(border)
                    .child(self.input.clone()),
            )
            .child(match &self.error {
                Some(error) => div()
                    .text_size(px(12.))
                    .text_color(theme.error)
                    .child(error.clone()),
                None => div()
                    .text_size(px(12.))
                    .text_color(theme.text_muted)
                    .child(tr("Return opens the folder · Esc cancels")),
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn tilde_expansion() {
        let home = Path::new("/Users/me");
        assert_eq!(expand_tilde("~", home), PathBuf::from("/Users/me"));
        assert_eq!(
            expand_tilde(" ~/Docs ", home),
            PathBuf::from("/Users/me/Docs")
        );
        assert_eq!(expand_tilde("/tmp", home), PathBuf::from("/tmp"));
        assert_eq!(expand_tilde("~other", home), PathBuf::from("~other"));
    }
}
