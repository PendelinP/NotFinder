//! The Drop Stack's commands (spec 43): add the selection, deliver to a
//! folder, take things off. A delivery plans off the main thread, asks
//! about taken names, then runs as one job with one undo record. What
//! arrived leaves the stack; the rest stays, and a notice says why.

use std::path::{Path, PathBuf};

use gpui::{prelude::*, App, AppContext, Context, Div, Stateful, Window};
use nf_core::drop_stack::delivery::{self, Planned, Report, Step};
use nf_core::drop_stack::{folder_label, Which};
use nf_core::ops::plan::Answer;
use nf_core::ops::{sys, Mode};
use nf_i18n::{tf, tr};

use super::file_ops_transfer::folder_name;
use super::overlays::Placement;
use super::Workspace;
use crate::actions::drop_stack as act;
use crate::dialogs::conflict::{ConflictDialog, Question};
use crate::drop_stack::store::{self, Flight};
use crate::ops::{history, messages, run_job, sounds, SystemTrash};
use crate::pane::TabLocation;

pub(super) fn register(element: Stateful<Div>, cx: &mut Context<Workspace>) -> Stateful<Div> {
    element
        .on_action(cx.listener(|ws, _: &act::AddToDropStack, _, cx| {
            let targets = ws.targets(cx);
            if targets.is_empty() {
                crate::notices::show(cx, tr("Select the files for the Drop Stack first"));
            } else {
                crate::drop_stack::add(targets, cx);
            }
        }))
        .on_action(cx.listener(|ws, _: &act::MoveDropStackHere, window, cx| {
            ws.deliver_here(Mode::Move, window, cx)
        }))
        .on_action(cx.listener(|ws, _: &act::CopyDropStackHere, window, cx| {
            ws.deliver_here(Mode::Copy, window, cx)
        }))
        .on_action(cx.listener(|ws, _: &act::MoveNextGroupHere, window, cx| {
            ws.deliver_next(Mode::Move, window, cx)
        }))
        .on_action(cx.listener(|ws, _: &act::CopyNextGroupHere, window, cx| {
            ws.deliver_next(Mode::Copy, window, cx)
        }))
        .on_action(|_: &act::ClearDropStack, _, cx| {
            store::update(cx, |stack| stack.clear());
        })
        .on_action(
            cx.listener(|ws, action: &act::DeliverFromDropStack, window, cx| {
                let (dest, mode) = (action.dest.clone(), Some(action.mode));
                ws.deliver(&action.which, dest, mode, window, cx)
            }),
        )
        .on_action(|action: &act::RemoveFromDropStack, _, cx| {
            store::update(cx, |stack| {
                let paths = stack.paths(&action.which);
                stack.take(&paths);
            });
        })
}

impl Workspace {
    /// Where "Move here" and "Copy here" deliver to: like a paste, the
    /// active tab's folder or the focused column's. Only folders on this
    /// Mac, and not the Trash.
    pub fn delivery_folder(&self, cx: &App) -> Option<PathBuf> {
        let tab = self.active_tab(cx);
        if !matches!(tab.read(cx).location(), TabLocation::Local(_)) {
            return None;
        }
        self.target_folder(cx)
            .filter(|folder| !nf_core::trash::is_in_trash(folder, &nf_core::places::home_dir()))
    }

    fn deliver_here(&mut self, mode: Mode, window: &mut Window, cx: &mut Context<Self>) {
        let which = (!store::stack_of(cx).is_empty()).then_some(Which::All);
        self.deliver_to_folder(which, mode, window, cx);
    }

    /// Only the group whose turn it is; the next time the one after it.
    fn deliver_next(&mut self, mode: Mode, window: &mut Window, cx: &mut Context<Self>) {
        let which = store::next_group(cx).map(Which::Group);
        self.deliver_to_folder(which, mode, window, cx);
    }

    /// Deliver `which` to the current folder. `None`: the stack is empty.
    fn deliver_to_folder(
        &mut self,
        which: Option<Which>,
        mode: Mode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match (which, self.delivery_folder(cx)) {
            (None, _) => crate::notices::show(cx, tr("The Drop Stack is empty")),
            (Some(which), Some(dest)) => self.deliver(&which, dest, Some(mode), window, cx),
            (Some(_), None) => {
                crate::notices::show(cx, tr("Open a folder to deliver the Drop Stack to"))
            }
        }
    }

    /// Files were dropped on `dest`. If they were dragged out of the Drop
    /// Stack, deliver them (like any drag, spec 00-decisions #2) and return
    /// true.
    pub(super) fn deliver_dropped(
        &mut self,
        dest: &Path,
        force: Option<Mode>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(drag) = store::drag(cx).cloned() else {
            return false;
        };
        self.deliver(&drag.which, dest.to_path_buf(), force, window, cx);
        true
    }

    /// Deliver files of the stack into `dest`.
    fn deliver(
        &mut self,
        which: &Which,
        dest: PathBuf,
        force: Option<Mode>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let paths = store::stack_of(cx).paths(which);
        let flight = store::depart(cx, paths);
        if flight.paths.is_empty() {
            return; // All on the way already.
        }
        // Out of the way of the panes, and of a question about names.
        self.sidebar
            .update(cx, |sidebar, cx| sidebar.close_drop_stack(window, cx));
        let (sources, plan_dest) = (flight.paths.clone(), dest.clone());
        let planning = cx.background_executor().spawn(async move {
            let planned = delivery::plan(&sources, &plan_dest, force);
            (planned, sys::case_sensitive(&plan_dest))
        });
        cx.spawn_in(window, async move |this, cx| {
            let (planned, case_matters) = planning.await;
            this.update_in(cx, |ws, window, cx| {
                ws.ask_and_deliver(flight, planned, case_matters, dest, window, cx)
            })
            .ok();
        })
        .detach();
    }

    fn ask_and_deliver(
        &mut self,
        flight: Flight,
        mut planned: Vec<Planned>,
        case_matters: bool,
        dest: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let questions = questions(&planned, &dest);
        if questions.is_empty() {
            self.run_delivery(flight, planned, dest, cx);
            return;
        }
        let ws = cx.entity().downgrade();
        let answered = move |answers: Vec<Answer>, _: &mut Window, cx: &mut App| {
            delivery::settle(&mut planned, &answers, case_matters);
            ws.update(cx, |ws, cx| ws.run_delivery(flight, planned, dest, cx))
                .ok();
        };
        let dialog = cx.new(|cx| ConflictDialog::new(questions, answered, cx));
        self.show_overlay(dialog, Placement::Modal, window, cx);
    }

    fn run_delivery(
        &mut self,
        flight: Flight,
        planned: Vec<Planned>,
        dest: PathBuf,
        cx: &mut Context<Self>,
    ) {
        let going: Vec<Mode> = planned
            .iter()
            .filter(|p| matches!(p.step, Step::Go(_)))
            .map(|p| p.mode)
            .collect();
        let ws = cx.entity().downgrade();
        let run_dest = dest.clone();
        run_job(
            cx,
            job_label(&going, &folder_name(&dest)),
            move |progress, cancel| {
                delivery::run(&planned, &run_dest, &SystemTrash, progress, cancel)
            },
            move |report, cx| {
                drop(flight);
                report_delivery(&report, cx);
                let placed = report.outcome.placed.into_iter();
                let arrived: Vec<PathBuf> = placed.map(|p| p.dest).collect();
                ws.update(cx, |ws, cx| {
                    if !arrived.is_empty() {
                        ws.select_in_panes(&arrived, cx);
                    }
                    ws.refresh_panes(cx);
                })
                .ok();
            },
        );
    }
}

/// Take what arrived off the stack, keep the entry for undo and say what
/// happened. Not a method: the window the delivery was started in may be
/// closed by now.
fn report_delivery(report: &Report, cx: &mut App) {
    let mut record = report.record();
    record.from_stack = store::update(cx, |stack| stack.take(report.delivered()));
    history::record(cx, record);
    if let Some(sound) = sounds::for_transfer(&report.outcome) {
        sounds::play(sound, cx);
    }
    let summary = report.summary(&nf_core::places::home_dir());
    match summary.notice {
        Some(text) if summary.is_error => crate::notices::show_error(cx, text),
        Some(text) => crate::notices::show(cx, text),
        None => {}
    }
    if let Some(text) = summary.flash {
        crate::status_bar::flash(cx, text, crate::status_bar::FLASH_DURATION);
    }
}

/// The questions of a plan, in the order [`delivery::settle`] takes the
/// answers.
fn questions(planned: &[Planned], dest: &Path) -> Vec<Question> {
    let home = nf_core::places::home_dir();
    delivery::questions(planned)
        .into_iter()
        .map(|ix| {
            let item = &planned[ix];
            let on_the_way = item.step == Step::Ask(delivery::Conflict::OnTheWay);
            let from = item.source.parent().filter(|_| on_the_way);
            Question {
                name: item.name.clone(),
                folder: folder_name(dest),
                rival_from: from.map(|folder| folder_label(folder, &home)),
            }
        })
        .collect()
}

/// "Moving 8 items to Taxes 2026", or "Delivering …" for moves and copies.
fn job_label(going: &[Mode], folder: &str) -> String {
    let n = going.len();
    match going {
        [first, rest @ ..] if rest.iter().all(|mode| mode == first) => {
            messages::job_label(*first, n, folder)
        }
        _ => tf!("Delivering {} to {folder}", nf_core::ops::journal::items(n)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn job_labels() {
        let label = |modes: &[Mode]| job_label(modes, "Taxes");
        assert_eq!(label(&[Mode::Move, Mode::Move]), "Moving 2 items to Taxes");
        assert_eq!(label(&[Mode::Copy]), "Copying 1 item to Taxes");
        assert_eq!(
            label(&[Mode::Move, Mode::Copy]),
            "Delivering 2 items to Taxes"
        );
    }

    #[test]
    fn questions_say_where_a_rival_comes_from() {
        let item = |source: &str, conflict| Planned {
            source: source.into(),
            name: "x".into(),
            mode: Mode::Move,
            step: Step::Ask(conflict),
        };
        let planned = [
            item("/a/Scans/x", delivery::Conflict::OnTheWay),
            item("/b/x", delivery::Conflict::InFolder),
        ];
        let asked = questions(&planned, Path::new("/Taxes"));
        assert_eq!(asked[0].rival_from, None);
        assert_eq!(asked[1].rival_from.as_deref(), Some("Scans"));
        assert_eq!(asked[1].folder, "Taxes");
    }
}
