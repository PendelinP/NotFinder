//! The path editor in the path bar (spec 14 "Path editor"): ⇧⌘G / ⌘L or a
//! click on the empty part of the breadcrumb turns the breadcrumb into a
//! text field holding the folder's path. Return goes there (a leading `~`
//! is the home folder); an invalid path keeps the editor open with a red
//! border. Esc, a click elsewhere, or any navigation closes it.

use std::path::{Path, PathBuf};

use gpui::{prelude::*, Context, Entity, Focusable, Subscription, Window};

use nf_core::package::{go_target, GoTarget};

use super::location::TabLocation;
use super::tab::Tab;
use crate::ui::{TextInput, TextInputEvent};

pub struct PathEditor {
    pub input: Entity<TextInput>,
    /// The last Return named no folder (red border until the text changes).
    pub invalid: bool,
    _subscriptions: [Subscription; 2],
}

/// Expand a leading `~` / `~/` to `home` and trim the text.
pub fn expand_path(text: &str, home: &Path) -> PathBuf {
    let text = text.trim();
    if text == "~" {
        home.to_path_buf()
    } else if let Some(rest) = text.strip_prefix("~/") {
        home.join(rest)
    } else {
        PathBuf::from(text)
    }
}

impl Tab {
    /// Show the path editor with the current folder's path, caret at the end.
    /// Returns false where there is no path to edit (not a local folder).
    pub fn edit_path(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(path) = self.location().local_path() else {
            return false;
        };
        if let Some(editor) = &self.path_editor {
            window.focus(&editor.input.focus_handle(cx));
            return true;
        }
        let text = path.display().to_string();
        let input = cx.new(|cx| TextInput::new(cx).with_text(text));
        let events = cx.subscribe_in(
            &input,
            window,
            |tab, _, event: &TextInputEvent, window, cx| match event {
                TextInputEvent::Submit => tab.submit_path(window, cx),
                TextInputEvent::Cancel => tab.close_path_editor(window, cx),
                TextInputEvent::Changed => {
                    if let Some(editor) = tab.path_editor.as_mut().filter(|e| e.invalid) {
                        editor.invalid = false;
                        cx.notify();
                    }
                }
            },
        );
        let focus = input.focus_handle(cx);
        let blur = cx.on_blur(&focus, window, |tab, _, cx| {
            if tab.path_editor.take().is_some() {
                cx.notify();
            }
        });
        window.focus(&focus);
        self.path_editor = Some(PathEditor {
            input,
            invalid: false,
            _subscriptions: [events, blur],
        });
        cx.notify();
        true
    }

    /// Close the editor without navigating and give the list the keyboard.
    pub fn close_path_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.path_editor.take().is_some() {
            if let Some(handle) = self.focus_handle(cx) {
                window.focus(&handle);
            }
            cx.notify();
        }
    }

    fn submit_path(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = &self.path_editor else {
            return;
        };
        let path = expand_path(editor.input.read(cx).text(), &nf_core::places::home_dir());
        // A folder opens; an app (any package) or a file is shown selected
        // in its folder (spec 40 F23).
        let target = cx
            .background_executor()
            .spawn(async move { go_target(&path) });
        cx.spawn_in(window, async move |this, cx| {
            let target = target.await;
            this.update_in(cx, |tab, window, cx| match target {
                GoTarget::Folder(folder) => {
                    tab.close_path_editor(window, cx);
                    tab.navigate(TabLocation::Local(folder), None, cx);
                }
                GoTarget::Reveal { folder, name } => {
                    tab.close_path_editor(window, cx);
                    tab.navigate(TabLocation::Local(folder), Some(name), cx);
                }
                GoTarget::Missing => {
                    if let Some(editor) = tab.path_editor.as_mut() {
                        editor.invalid = true;
                        cx.notify();
                    }
                }
            })
            .ok();
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tilde_and_whitespace() {
        let home = Path::new("/Users/me");
        assert_eq!(expand_path("~", home), PathBuf::from("/Users/me"));
        assert_eq!(
            expand_path(" ~/Docs ", home),
            PathBuf::from("/Users/me/Docs")
        );
        assert_eq!(expand_path("/tmp", home), PathBuf::from("/tmp"));
        assert_eq!(expand_path("~other", home), PathBuf::from("~other"));
    }
}
