//! "Rename N Items" (spec 20 "Batch rename"): Replace Text, Add Text and
//! Number modes with a live preview. Tab cycles the fields, Return
//! applies, Esc cancels. The planning rules live in `nf_core::ops::batch`.

use std::path::PathBuf;

use gpui::{
    div, prelude::*, px, App, AppContext, Context, DismissEvent, Entity, EventEmitter, FocusHandle,
    Focusable, IntoElement, KeyDownEvent, Render, SharedString, Subscription, Window,
};
use nf_core::ops::batch::{is_valid, plan, BatchItem, BatchMode, BatchRow};
use nf_i18n::{tf, tr, tr_in};

use super::common::{button, button_row, card, note, title, ButtonKind};
use crate::theme::ActiveTheme;
use crate::ui::{TextInput, TextInputEvent};

/// Preview rows shown before "…and N more".
const PREVIEW_ROWS: usize = 8;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tab {
    Replace,
    Add,
    Number,
}

/// Called with the renames to apply: (item, new name), unchanged names
/// left out.
type OnApply = Box<dyn FnOnce(Vec<(PathBuf, String)>, &mut App)>;

pub struct BatchRenameDialog {
    paths: Vec<PathBuf>,
    items: Vec<BatchItem>,
    others: Vec<String>,
    tab: Tab,
    find: Entity<TextInput>,
    with: Entity<TextInput>,
    text: Entity<TextInput>,
    name: Entity<TextInput>,
    start: Entity<TextInput>,
    before: bool,
    rows: Vec<BatchRow>,
    on_apply: Option<OnApply>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<DismissEvent> for BatchRenameDialog {}

impl Focusable for BatchRenameDialog {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.fields()[0].focus_handle(cx)
    }
}

impl BatchRenameDialog {
    /// `items`: (path, is folder) in listing order; `others`: the names of
    /// the folder's other items.
    pub fn new(
        items: Vec<(PathBuf, bool)>,
        others: Vec<String>,
        on_apply: impl FnOnce(Vec<(PathBuf, String)>, &mut App) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let field = |placeholder: &str, cx: &mut Context<Self>| {
            let placeholder = placeholder.to_string();
            cx.new(|cx| TextInput::new(cx).with_placeholder(placeholder))
        };
        let find = field(tr("Find"), cx);
        let with = field(tr("Replace with"), cx);
        let text = field(tr("Text"), cx);
        let name = field(tr("Name"), cx);
        let start = field("1", cx);
        let mut subscriptions = Vec::new();
        for input in [&find, &with, &text, &name, &start] {
            subscriptions.push(cx.subscribe_in(
                input,
                window,
                |this, _, event: &TextInputEvent, _, cx| match event {
                    TextInputEvent::Changed => this.update_preview(cx),
                    TextInputEvent::Submit => this.apply(cx),
                    TextInputEvent::Cancel => cx.emit(DismissEvent),
                },
            ));
        }
        let mut dialog = BatchRenameDialog {
            paths: items.iter().map(|(p, _)| p.clone()).collect(),
            items: items
                .iter()
                .map(|(p, is_dir)| BatchItem {
                    name: nf_core::entry::display_name(p),
                    is_dir: *is_dir,
                })
                .collect(),
            others,
            tab: Tab::Replace,
            find,
            with,
            text,
            name,
            start,
            before: false,
            rows: Vec::new(),
            on_apply: Some(Box::new(on_apply)),
            _subscriptions: subscriptions,
        };
        dialog.update_preview(cx);
        dialog
    }

    fn fields(&self) -> Vec<&Entity<TextInput>> {
        match self.tab {
            Tab::Replace => vec![&self.find, &self.with],
            Tab::Add => vec![&self.text],
            Tab::Number => vec![&self.name, &self.start],
        }
    }

    fn mode(&self, cx: &App) -> BatchMode {
        let text = |input: &Entity<TextInput>| input.read(cx).text().to_string();
        match self.tab {
            Tab::Replace => BatchMode::Replace {
                find: text(&self.find),
                with: text(&self.with),
            },
            Tab::Add => BatchMode::Add {
                text: text(&self.text),
                before: self.before,
            },
            Tab::Number => BatchMode::Number {
                name: text(&self.name),
                start: text(&self.start),
            },
        }
    }

    fn update_preview(&mut self, cx: &mut Context<Self>) {
        self.rows = plan(&self.items, &self.mode(cx), &self.others);
        cx.notify();
    }

    fn set_tab(&mut self, tab: Tab, window: &mut Window, cx: &mut Context<Self>) {
        self.tab = tab;
        let first = self.fields()[0].focus_handle(cx);
        window.focus(&first);
        self.update_preview(cx);
    }

    fn cycle_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let fields: Vec<FocusHandle> = self.fields().iter().map(|f| f.focus_handle(cx)).collect();
        let current = fields.iter().position(|f| f.is_focused(window));
        let next = current.map(|i| (i + 1) % fields.len()).unwrap_or(0);
        window.focus(&fields[next]);
    }

    fn apply(&mut self, cx: &mut Context<Self>) {
        if !is_valid(&self.rows) {
            return;
        }
        let renames: Vec<(PathBuf, String)> = self
            .paths
            .iter()
            .zip(&self.rows)
            .filter_map(|(path, row)| match &row.new {
                Ok(new) if *new != row.old => Some((path.clone(), new.clone())),
                _ => None,
            })
            .collect();
        cx.emit(DismissEvent);
        if let (false, Some(on_apply)) = (renames.is_empty(), self.on_apply.take()) {
            on_apply(renames, cx);
        }
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key == "tab" {
            self.cycle_focus(window, cx);
            cx.stop_propagation();
        }
    }
}

fn field_box(label: &'static str, input: &Entity<TextInput>, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.))
        .child(div().w(px(90.)).text_color(theme.text_muted).child(label))
        .child(
            div()
                .flex_1()
                .flex()
                .items_center()
                .px(px(6.))
                .rounded(px(5.))
                .bg(theme.background)
                .border_1()
                .border_color(theme.border_strong)
                .child(input.clone()),
        )
}

impl Render for BatchRenameDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let tab_button = |tab: Tab, label: &'static str, cx: &mut Context<Self>| {
            let selected = self.tab == tab;
            div()
                .id(label)
                .px(px(10.))
                .py(px(3.))
                .rounded(px(5.))
                .cursor_pointer()
                .when(selected, |d| d.bg(theme.accent).text_color(theme.on_accent))
                .when(!selected, |d| d.hover(|s| s.bg(theme.hover)))
                .child(label)
                .on_click(cx.listener(move |this, _, window, cx| this.set_tab(tab, window, cx)))
        };
        let tabs = div()
            .flex()
            .flex_row()
            .gap(px(4.))
            .child(tab_button(Tab::Replace, tr("Replace Text"), cx))
            .child(tab_button(Tab::Add, tr("Add Text"), cx))
            .child(tab_button(Tab::Number, tr("Number"), cx));
        let fields = match self.tab {
            Tab::Replace => div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(field_box(tr("Find"), &self.find, cx))
                .child(field_box(tr("Replace with"), &self.with, cx)),
            Tab::Add => {
                let before = self.before;
                let toggle = |value: bool, label: &'static str, cx: &mut Context<Self>| {
                    div()
                        .id(label)
                        .px(px(8.))
                        .py(px(2.))
                        .rounded(px(5.))
                        .cursor_pointer()
                        .when(before == value, |d| {
                            d.bg(theme.accent).text_color(theme.on_accent)
                        })
                        .child(label)
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.before = value;
                            this.update_preview(cx);
                        }))
                };
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(field_box(tr("Text"), &self.text, cx))
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .gap(px(4.))
                            .child(
                                div()
                                    .w(px(90.))
                                    .text_color(theme.text_muted)
                                    .child(tr_in("where text is added to a name", "Where")),
                            )
                            .child(toggle(false, tr("after name"), cx))
                            .child(toggle(true, tr("before name"), cx)),
                    )
            }
            Tab::Number => div()
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(field_box(tr("Name"), &self.name, cx))
                .child(field_box(tr("Start at"), &self.start, cx)),
        };
        let preview = div()
            .flex()
            .flex_col()
            .gap(px(2.))
            .p(px(8.))
            .rounded(px(6.))
            .bg(theme.background)
            .text_size(px(12.))
            .children(self.rows.iter().take(PREVIEW_ROWS).map(|row| {
                let (new, color): (SharedString, _) = match &row.new {
                    Ok(new) => (new.clone().into(), theme.text),
                    Err(problem) => (problem.message().into(), theme.error),
                };
                div()
                    .flex()
                    .flex_row()
                    .gap(px(6.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_color(theme.text_muted)
                            .child(row.old.clone()),
                    )
                    .child("→")
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_color(color)
                            .child(new),
                    )
            }))
            .when(self.rows.len() > PREVIEW_ROWS, |d| {
                d.child(
                    div()
                        .text_color(theme.text_muted)
                        .child(tf!("…and {} more", self.rows.len() - PREVIEW_ROWS)),
                )
            });
        let valid = is_valid(&self.rows);
        div()
            .id("batch-rename")
            .key_context("BatchRename")
            .on_key_down(cx.listener(Self::on_key_down))
            .child(
                card(520., cx)
                    .child(title(tf!("Rename {} Items", self.items.len())))
                    .child(tabs)
                    .child(fields)
                    .child(preview)
                    .child(note(
                        tr("Extensions are kept. Return renames, Esc cancels."),
                        cx,
                    ))
                    .child(
                        button_row()
                            .child(
                                button("batch-cancel", tr("Cancel"), ButtonKind::Normal, true, cx)
                                    .on_click(cx.listener(|_, _, _, cx| cx.emit(DismissEvent))),
                            )
                            .child(
                                button("batch-apply", tr("Rename"), ButtonKind::Primary, valid, cx)
                                    .on_click(cx.listener(|this, _, _, cx| this.apply(cx))),
                            ),
                    ),
            )
    }
}
