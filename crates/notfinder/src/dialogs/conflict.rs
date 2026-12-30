//! "Replace / Keep Both / Skip" (spec 40 F10): asks about taken names one
//! at a time, in the order the sources were given. Enter = Replace,
//! Esc = Stop (cancels the whole paste).
//!
//! A delivery from the Drop Stack (spec 43) also asks when two of its own
//! files have the same name ([`Question::rival_from`]).

use gpui::{
    div, prelude::*, px, App, Context, DismissEvent, EventEmitter, FocusHandle, Focusable,
    IntoElement, KeyDownEvent, Render, Window,
};
use nf_core::ops::plan::Answer;
use nf_i18n::{tf, tr};

use super::common::{button, button_row, card, note, title, ButtonKind};
use crate::theme::ActiveTheme;
use crate::ui::text_input;

/// One taken name.
pub struct Question {
    pub name: String,
    pub folder: String,
    /// The name is taken by another file of the same delivery, not by an
    /// item in the folder: where the asked-about file comes from.
    pub rival_from: Option<String>,
}

impl Question {
    fn title(&self) -> String {
        let (name, folder) = (&self.name, &self.folder);
        match self.rival_from {
            None => tf!("An item named “{}” already exists in “{}”.", name, folder),
            Some(_) => tf!("Another item named “{name}” is on its way to “{folder}”."),
        }
    }

    fn note(&self) -> String {
        match &self.rival_from {
            None => {
                tr("Replacing it moves the existing item to the Trash; Undo puts it back.").into()
            }
            Some(from) => tf!(
                "This one is from “{from}”. Replace delivers it instead, and the other one \
                 stays on the Drop Stack."
            ),
        }
    }
}

/// Called with one answer per question, in order. Stop (or closing the
/// dialog) never calls it: nothing happens at all.
type OnAnswered = Box<dyn FnOnce(Vec<Answer>, &mut Window, &mut App)>;

pub struct ConflictDialog {
    questions: Vec<Question>,
    answers: Vec<Answer>,
    apply_all: bool,
    focus_handle: FocusHandle,
    on_answered: Option<OnAnswered>,
}

impl EventEmitter<DismissEvent> for ConflictDialog {}

impl Focusable for ConflictDialog {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

/// Record `answer` for the current question (and with "Apply to all" for
/// every one up to `alike`). Returns true when all are answered. Pure.
pub fn record_answer(
    answers: &mut Vec<Answer>,
    total: usize,
    answer: Answer,
    apply_all: bool,
    alike: usize,
) -> bool {
    if apply_all {
        answers.resize(alike.min(total), answer);
    } else if answers.len() < total {
        answers.push(answer);
    }
    answers.len() >= total
}

/// Up to which question "Apply to all" goes: an answer about items in the
/// folder isn't one about two files with the same name. Pure.
fn alike(questions: &[Question], current: usize) -> usize {
    let kind = |q: &Question| q.rival_from.is_some();
    let rest = questions.get(current..).unwrap_or(&[]);
    let same = rest.iter().take_while(|q| kind(q) == kind(&rest[0]));
    current + same.count()
}

impl ConflictDialog {
    pub fn new(
        questions: Vec<Question>,
        on_answered: impl FnOnce(Vec<Answer>, &mut Window, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) -> Self {
        ConflictDialog {
            questions,
            answers: Vec::new(),
            apply_all: false,
            focus_handle: cx.focus_handle(),
            on_answered: Some(Box::new(on_answered)),
        }
    }

    fn answer(&mut self, answer: Answer, window: &mut Window, cx: &mut Context<Self>) {
        let alike = alike(&self.questions, self.answers.len());
        if record_answer(
            &mut self.answers,
            self.questions.len(),
            answer,
            self.apply_all,
            alike,
        ) {
            cx.emit(DismissEvent);
            if let Some(on_answered) = self.on_answered.take() {
                on_answered(std::mem::take(&mut self.answers), window, cx);
            }
        } else {
            self.apply_all = false;
            cx.notify();
        }
    }

    fn stop(&mut self, cx: &mut Context<Self>) {
        self.on_answered = None;
        cx.emit(DismissEvent);
    }
}

impl Render for ConflictDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let current = self
            .answers
            .len()
            .min(self.questions.len().saturating_sub(1));
        let remaining = alike(&self.questions, current) - current;
        let Some(question) = self.questions.get(current) else {
            return div().into_any_element();
        };
        let apply_all = self.apply_all;
        let checkbox = (remaining > 1).then(|| {
            div()
                .id("apply-all")
                .flex()
                .flex_row()
                .items_center()
                .gap(px(6.))
                .cursor_pointer()
                .child(
                    div()
                        .size(px(14.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(3.))
                        .border_1()
                        .border_color(theme.border_strong)
                        .when(apply_all, |d| {
                            d.bg(theme.accent).text_color(theme.on_accent)
                        })
                        .text_size(px(10.))
                        .child(if apply_all { "✓" } else { "" }),
                )
                .child(tf!("Apply to all ({remaining} items)"))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.apply_all = !this.apply_all;
                    cx.notify();
                }))
        });
        let answer = |kind: Answer| {
            cx.listener(
                move |this: &mut Self,
                      _: &gpui::ClickEvent,
                      window: &mut Window,
                      cx: &mut Context<Self>| { this.answer(kind, window, cx) },
            )
        };
        div()
            .id("conflict-dialog")
            .key_context("TextInput ConflictDialog")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &text_input::Submit, window, cx| {
                this.answer(Answer::Replace, window, cx)
            }))
            .on_action(cx.listener(|this, _: &text_input::Cancel, _, cx| this.stop(cx)))
            .on_key_down(cx.listener(|_, _: &KeyDownEvent, _, cx| cx.stop_propagation()))
            .child(
                card(460., cx)
                    .child(title(question.title()))
                    .child(note(question.note(), cx))
                    .children(checkbox)
                    .child(
                        button_row()
                            .child(
                                button("conflict-stop", tr("Stop"), ButtonKind::Normal, true, cx)
                                    .on_click(cx.listener(|this, _, _, cx| this.stop(cx))),
                            )
                            .child(div().flex_1())
                            .child(
                                button("conflict-skip", tr("Skip"), ButtonKind::Normal, true, cx)
                                    .on_click(answer(Answer::Skip)),
                            )
                            .child(
                                button(
                                    "conflict-keep",
                                    tr("Keep Both"),
                                    ButtonKind::Normal,
                                    true,
                                    cx,
                                )
                                .on_click(answer(Answer::KeepBoth)),
                            )
                            .child(
                                button(
                                    "conflict-replace",
                                    tr("Replace"),
                                    ButtonKind::Primary,
                                    true,
                                    cx,
                                )
                                .on_click(answer(Answer::Replace)),
                            ),
                    ),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_one_by_one_or_all_at_once() {
        let mut answers = Vec::new();
        assert!(!record_answer(&mut answers, 3, Answer::Replace, false, 3));
        assert!(!record_answer(&mut answers, 3, Answer::Skip, false, 3));
        assert!(record_answer(&mut answers, 3, Answer::KeepBoth, false, 3));
        assert_eq!(answers, [Answer::Replace, Answer::Skip, Answer::KeepBoth]);
        let mut all = vec![Answer::Skip];
        assert!(record_answer(&mut all, 4, Answer::KeepBoth, true, 4));
        assert_eq!(
            all,
            [
                Answer::Skip,
                Answer::KeepBoth,
                Answer::KeepBoth,
                Answer::KeepBoth
            ]
        );
    }

    #[test]
    fn apply_to_all_stays_with_one_kind_of_question() {
        let question = |rival: Option<&str>| Question {
            name: "a".into(),
            folder: "D".into(),
            rival_from: rival.map(str::to_string),
        };
        let questions = [None, None, Some("Desktop")].map(question);
        assert_eq!(alike(&questions, 0), 2);
        assert_eq!(alike(&questions, 1), 2);
        assert_eq!(alike(&questions, 2), 3);
        let mut answers = Vec::new();
        assert!(!record_answer(&mut answers, 3, Answer::Replace, true, 2));
        assert_eq!(answers, [Answer::Replace, Answer::Replace]);
        assert!(questions[2].note().contains("from “Desktop”"));
    }
}
