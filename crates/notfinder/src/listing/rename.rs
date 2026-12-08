//! Inline rename (spec 12 and 20 "Inline rename"): the item's name cell
//! becomes a text field with the whole name selected, validated live; an
//! invalid name shows a pill near the bottom of the pane and Return does
//! nothing. Return renames exclusively (undoable), Esc or a click
//! elsewhere cancels.
//!
//! Views show the field with [`Listing::rename_field`] in place of the
//! item's name (List view does), and the pill with
//! [`Listing::rename_pill`]. The field must be rendered inside the
//! listing so keys reach it.

use std::path::PathBuf;

use gpui::{
    div, prelude::*, px, AnyElement, AppContext, Context, Entity, Focusable, IntoElement,
    MouseButton, Subscription, Window,
};
use nf_core::ops::rename::{self as rules, Commit, NameProblem};
use nf_core::ops::{Record, Step};

use super::Listing;
use crate::actions::selection as sel;
use crate::pane::TabLocation;
use crate::theme::ActiveTheme;
use crate::ui::{TextInput, TextInputEvent};

pub struct RenameState {
    /// The name when the rename started.
    name: String,
    path: PathBuf,
    input: Entity<TextInput>,
    problem: Option<NameProblem>,
    /// Focus and event wiring happen at the next render (they need the
    /// window).
    wired: bool,
    _subscriptions: Vec<Subscription>,
}

impl Listing {
    pub fn is_renaming(&self) -> bool {
        self.file_ops.rename.is_some()
    }

    /// F2, Return, the context menu: rename the focused item.
    pub fn start_rename_focused(&mut self, cx: &mut Context<Self>) {
        if let Some(ix) = self.selection.focused() {
            self.start_rename_at(ix, cx);
        }
    }

    /// Rename the item called `name`, if it is listed.
    pub fn start_rename_named(&mut self, name: &str, cx: &mut Context<Self>) {
        if let Some(ix) = self
            .order
            .iter()
            .position(|&i| self.entries[i as usize].name == name)
        {
            self.start_rename_at(ix, cx);
        }
    }

    fn start_rename_at(&mut self, ix: usize, cx: &mut Context<Self>) {
        if let Some(refusal) = crate::remote::rename_refusal(&self.location) {
            crate::notices::show(cx, refusal);
            return;
        }
        if !matches!(
            self.location,
            TabLocation::Local(_) | TabLocation::Remote(_)
        ) {
            crate::notices::show(cx, "Renaming isn't available here yet");
            return;
        }
        let Some(entry) = self.entry(ix) else {
            return;
        };
        let (name, path) = (entry.name.clone(), entry.path.clone());
        self.selection.click(ix);
        self.scroll_to(ix, cx);
        let len = name.len();
        let input = cx.new(|cx| TextInput::new(cx).with_text(name.clone()));
        input.update(cx, |input, cx| input.select(0..len, cx));
        self.file_ops.rename = Some(RenameState {
            name,
            path,
            input,
            problem: None,
            wired: false,
            _subscriptions: Vec::new(),
        });
        self.selection_changed(cx);
    }

    /// Close the field without renaming.
    pub fn cancel_rename(&mut self, cx: &mut Context<Self>) {
        if self.file_ops.rename.take().is_some() {
            cx.notify();
        }
    }

    /// Called while rendering: focus the field and listen to it once, and
    /// drop a rename whose item is no longer in this folder.
    pub(super) fn prepare_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let in_folder = self.file_ops.rename.as_ref().is_some_and(|state| {
            (self.location.local_path() == state.path.parent()
                || crate::remote::guard::is_remote_entry(&state.path))
                && self.entries.iter().any(|e| e.path == state.path)
        });
        if !in_folder {
            if self.file_ops.rename.take().is_some() {
                window.focus(&self.focus_handle);
            }
            return;
        }
        let Some(state) = self.file_ops.rename.as_mut() else {
            return;
        };
        if state.wired {
            return;
        }
        state.wired = true;
        let handle = state.input.focus_handle(cx);
        let blur = cx.on_blur(&handle, window, |this, _, cx| this.cancel_rename(cx));
        let events = cx.subscribe_in(
            &state.input,
            window,
            |this, _, event: &TextInputEvent, window, cx| match event {
                TextInputEvent::Changed => this.rename_changed(cx),
                TextInputEvent::Submit => this.commit_rename(window, cx),
                TextInputEvent::Cancel => {
                    this.cancel_rename(cx);
                    window.focus(&this.focus_handle);
                }
            },
        );
        state._subscriptions = vec![blur, events];
        cx.defer_in(window, move |_, window, _| window.focus(&handle));
    }

    fn validate_rename(&self, cx: &gpui::App) -> Option<(String, Option<NameProblem>)> {
        let state = self.file_ops.rename.as_ref()?;
        let text = state.input.read(cx).text().to_string();
        let problem = rules::validate(
            &text,
            &state.name,
            self.entries.iter().map(|e| e.name.as_str()),
        )
        .err();
        Some((text, problem))
    }

    fn rename_changed(&mut self, cx: &mut Context<Self>) {
        let Some((_, problem)) = self.validate_rename(cx) else {
            return;
        };
        if let Some(state) = self.file_ops.rename.as_mut() {
            if state.problem != problem {
                state.problem = problem;
                cx.notify();
            }
        }
    }

    fn commit_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some((text, problem)) = self.validate_rename(cx) else {
            return;
        };
        if problem.is_some() {
            // Return does nothing while the name is invalid.
            self.rename_changed(cx);
            return;
        }
        let Some(state) = self.file_ops.rename.take() else {
            return;
        };
        window.focus(&self.focus_handle);
        cx.notify();
        let Commit::Rename(new_name) = rules::commit(&text, &state.name) else {
            return;
        };
        let (path, old) = (state.path, state.name);
        if matches!(self.location, TabLocation::Remote(_)) {
            let location = self.location.clone();
            crate::remote::rename_inline(cx.entity(), location, old, new_name, cx);
            return;
        }
        let task = cx.background_executor().spawn(async move {
            match rules::rename(&path, &new_name) {
                Ok(to) => Ok((path, to, new_name)),
                Err(e) => Err(nf_core::ops::sys::reason(&e)),
            }
        });
        cx.spawn(async move |this, cx| match task.await {
            Ok((from, to, new_name)) => {
                cx.update(|cx| {
                    let mut record = Record::new(nf_core::ops::journal::rename_label(
                        std::slice::from_ref(&new_name),
                    ));
                    record.steps.push(Step::Renamed { from, to });
                    crate::ops::history::record(cx, record);
                })
                .ok();
                this.update(cx, |this, cx| this.select_names(vec![new_name], cx))
                    .ok();
            }
            Err(reason) => {
                cx.update(|cx| {
                    crate::notices::show_error(cx, format!("Couldn't rename “{old}”: {reason}"))
                })
                .ok();
            }
        })
        .detach();
    }

    /// The text field for display index `ix` while it is being renamed.
    pub fn rename_field(&self, ix: usize, cx: &gpui::App) -> Option<AnyElement> {
        let state = self.file_ops.rename.as_ref()?;
        if self.entry(ix)?.path != state.path {
            return None;
        }
        let theme = cx.theme();
        let border = if state.problem.is_some() {
            theme.error
        } else {
            theme.accent
        };
        Some(
            div()
                .flex_1()
                .min_w_0()
                .h(px(20.))
                .px(px(4.))
                .flex()
                .items_center()
                .rounded(px(3.))
                .bg(theme.background)
                .border_1()
                .border_color(border)
                .text_color(theme.text)
                // Clicks in the field stay in the field (no row click, no
                // focus change).
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                // While renaming, list keys don't move the selection.
                .on_action(|_: &sel::SelectNext, _, _| {})
                .on_action(|_: &sel::SelectPrevious, _, _| {})
                .on_action(|_: &sel::ExtendNext, _, _| {})
                .on_action(|_: &sel::ExtendPrevious, _, _| {})
                .on_action(|_: &sel::SelectFirst, _, _| {})
                .on_action(|_: &sel::SelectLast, _, _| {})
                .on_action(|_: &sel::ExtendFirst, _, _| {})
                .on_action(|_: &sel::ExtendLast, _, _| {})
                .on_action(|_: &sel::PageUp, _, _| {})
                .on_action(|_: &sel::PageDown, _, _| {})
                .on_action(|_: &sel::ExtendPageUp, _, _| {})
                .on_action(|_: &sel::ExtendPageDown, _, _| {})
                .child(state.input.clone())
                .into_any_element(),
        )
    }

    /// The pill explaining why the typed name can't be used, at the
    /// bottom centre of the pane.
    pub fn rename_pill(&self, cx: &gpui::App) -> Option<AnyElement> {
        let problem = self.file_ops.rename.as_ref()?.problem?;
        let theme = cx.theme();
        Some(
            div()
                .absolute()
                .bottom(px(16.))
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(6.))
                        .px(px(12.))
                        .py(px(5.))
                        .rounded(px(14.))
                        .bg(theme.surface)
                        .border_1()
                        .border_color(theme.error)
                        .shadow_md()
                        .text_size(px(12.))
                        .text_color(theme.text)
                        .child(div().text_color(theme.error).child("⚠"))
                        .child(problem.message()),
                )
                .into_any_element(),
        )
    }
}
