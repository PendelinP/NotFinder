//! The Trash and deleting (spec 20 "Move to Trash", "Delete Immediately",
//! spec 40 F33 "Trash"): moving items to the Trash, deleting what is in it
//! already, Empty Trash, and files dropped on the Trash.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use gpui::{AppContext, Context, Window};
use nf_core::ops::create;
use nf_core::ops::journal::{items, trash_hint, trash_label, trash_question};
use nf_core::ops::{sys, Record, Step};
use nf_core::ListError;

use super::overlays::Placement;
use super::Workspace;
use crate::dialogs::confirm::ConfirmDialog;
use crate::ops::{history, messages, run_job};
use crate::pane::TabLocation;

/// Empty Trash asks after at most this long; a Trash that takes longer to
/// measure is asked about without its size.
const MEASURE_FOR: Duration = Duration::from_millis(600);

fn is_in_trash(path: &std::path::Path) -> bool {
    nf_core::trash::is_in_trash(path, &nf_core::places::home_dir())
}

impl Workspace {
    /// Move to Trash, after a confirmation when "Ask before moving to
    /// Trash" is on (00-decisions #3), or always when it would leave no
    /// copy of a duplicate set (spec 40 F29). Items that are in the Trash
    /// already can only be deleted: when there are no others, this asks to
    /// do that (spec 40 F33).
    pub(super) fn request_trash(
        &mut self,
        targets: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if targets.is_empty() {
            return;
        }
        let (trashed, targets): (Vec<PathBuf>, Vec<PathBuf>) =
            targets.into_iter().partition(|p| is_in_trash(p));
        if targets.is_empty() {
            return self.confirm_delete(trashed, window, cx);
        }
        if !trashed.is_empty() {
            crate::notices::show(cx, messages::already_in_trash(trashed.len()));
        }
        let (whole, name) = self.whole_duplicate_sets(&targets, cx);
        if whole == 0 && !crate::prefs::prefs(cx).explorer.confirm_trash {
            return self.move_to_trash(targets, cx);
        }
        let (question, hint) = if whole > 0 {
            (
                crate::duplicates::rows::whole_sets_question(whole, name.as_deref()),
                crate::duplicates::rows::WHOLE_SETS_HINT.to_string(),
            )
        } else {
            (
                trash_question(&targets),
                trash_hint(targets.len()).to_string(),
            )
        };
        let ws = cx.entity().downgrade();
        let dialog = cx.new(|cx| {
            ConfirmDialog::new(
                question,
                hint,
                "Move to Trash",
                true,
                move |_, cx| {
                    ws.update(cx, |ws, cx| ws.move_to_trash(targets, cx)).ok();
                },
                cx,
            )
        });
        self.show_overlay(dialog, Placement::Modal, window, cx);
    }

    /// Files dropped on the Trash (from NotFinder or another app). Items
    /// dragged around inside the Trash stay there; a drop never deletes.
    pub(super) fn trash_dropped(
        &mut self,
        paths: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if paths.iter().all(|p| is_in_trash(p)) {
            crate::notices::show(cx, messages::already_in_trash(paths.len()));
            return;
        }
        self.request_trash(paths, window, cx);
    }

    /// Move to Trash at once; undoable; a notice says what happened.
    fn move_to_trash(&mut self, targets: Vec<PathBuf>, cx: &mut Context<Self>) {
        if targets.is_empty() {
            return;
        }
        let listing = self.active_listing(cx);
        let ws = cx.entity().downgrade();
        run_job(
            cx,
            format!("Moving {} to the Trash", items(targets.len())),
            move |_, cancel| {
                let mut results = Vec::new();
                for path in targets {
                    if cancel.is_cancelled() {
                        break;
                    }
                    let result = nf_macos::files::trash_item(&path);
                    results.push((path, result));
                }
                results
            },
            move |results, cx| {
                let mut record = Record::new(String::new());
                let mut names = Vec::new();
                let mut failures: Vec<String> = Vec::new();
                for (path, result) in results {
                    let name = nf_core::entry::display_name(&path);
                    match result {
                        Ok(in_trash) => {
                            names.push(name);
                            record.steps.push(Step::Trashed {
                                original: path,
                                in_trash,
                            });
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::Unsupported => failures.push(format!(
                            "“{name}” can't be moved to the Trash on this volume; use Delete Immediately instead"
                        )),
                        Err(e) => failures.push(format!("“{name}”: {}", sys::reason(&e))),
                    }
                }
                record.label = trash_label(names.len());
                let trashed: Vec<PathBuf> = record
                    .steps
                    .iter()
                    .filter_map(|step| match step {
                        Step::Trashed { original, .. } => Some(original.clone()),
                        _ => None,
                    })
                    .collect();
                crate::disk_usage::store::note_removed(&trashed, cx);
                crate::duplicates::store::note_removed(&trashed, cx);
                history::record(cx, record);
                if !names.is_empty() {
                    crate::notices::show(cx, messages::trash_notice(&names));
                }
                if !failures.is_empty() {
                    let first = failures[0].clone();
                    crate::notices::show_error(
                        cx,
                        format!(
                            "Couldn't move {} to the Trash: {}",
                            items(failures.len()),
                            nf_core::ops::undo::with_more(first, failures.len())
                        ),
                    );
                }
                if let Some(listing) = listing {
                    listing.update(cx, |l, cx| l.clear_selection_for_ops(cx));
                }
                ws.update(cx, |ws, cx| ws.refresh_panes(cx)).ok();
            },
        );
    }

    /// Delete Immediately: always asks.
    pub(super) fn confirm_delete(
        &mut self,
        targets: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if targets.is_empty() {
            return;
        }
        let title = match targets.as_slice() {
            [one] => format!(
                "Delete “{}” immediately?",
                nf_core::entry::display_name(one)
            ),
            _ => format!("Delete {} immediately?", items(targets.len())),
        };
        let message = match self.whole_duplicate_sets(&targets, cx) {
            (0, _) if targets.iter().all(|p| is_in_trash(p)) => "This can't be undone.".to_string(),
            (0, _) => "This can't be undone. The items won't go to the Trash.".to_string(),
            (whole, _) => format!(
                "This can't be undone, and no copy of {} would be left.",
                nf_core::format::format_count(whole, "file", "files")
            ),
        };
        let label = format!("Deleting {}", items(targets.len()));
        self.ask_and_delete(title, message, "Delete", label, None, targets, window, cx);
    }

    /// Empty Trash: reads what is in the Trash of every drive now, asks,
    /// and deletes exactly that. Items that arrive while the question is
    /// open stay.
    pub(super) fn empty_trash(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let executor = cx.background_executor().clone();
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let read = executor.spawn(async move {
            let found = nf_core::trash::list(&nf_core::trash::current_folders())?;
            let bytes = nf_core::trash::total_size(&found, &flag);
            let paths: Vec<PathBuf> = found.into_iter().map(|e| e.path).collect();
            Ok::<_, ListError>((paths, bytes))
        });
        let timeout = executor.timer(MEASURE_FOR);
        let timeout = executor.spawn(async move {
            timeout.await;
            stop.store(true, Ordering::Relaxed);
        });
        cx.spawn_in(window, async move |this, cx| {
            let found = read.await;
            drop(timeout);
            this.update_in(cx, |ws, window, cx| match found {
                Ok((paths, _)) if paths.is_empty() => {
                    crate::notices::show(cx, "The Trash is already empty")
                }
                Ok((paths, bytes)) => ws.ask_and_delete(
                    "Empty the Trash?".to_string(),
                    messages::empty_trash_hint(paths.len(), bytes),
                    "Empty Trash",
                    "Emptying the Trash".to_string(),
                    Some("Emptied the Trash"),
                    paths,
                    window,
                    cx,
                ),
                // The Trash tab says what to switch on, with a button.
                Err(ListError::BlockedByPrivacy) => {
                    ws.open_in_new_tab(TabLocation::Trash, None, window, cx)
                }
                Err(error) => crate::notices::show_error(
                    cx,
                    format!(
                        "Couldn't empty the Trash: {}",
                        error.message(nf_core::trash::TRASH_LABEL)
                    ),
                ),
            })
            .ok();
        })
        .detach();
    }

    /// Ask, then delete `targets` for good as a job; `done` is the notice
    /// when nothing went wrong.
    #[allow(clippy::too_many_arguments)]
    fn ask_and_delete(
        &mut self,
        title: String,
        message: String,
        confirm: &'static str,
        job: String,
        done: Option<&'static str>,
        targets: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ws = cx.entity().downgrade();
        let dialog = cx.new(|cx| {
            ConfirmDialog::new(
                title,
                message,
                confirm,
                true,
                move |_, cx| {
                    ws.update(cx, |ws, cx| ws.delete_now(targets, job, done, cx))
                        .ok();
                },
                cx,
            )
        });
        self.show_overlay(dialog, Placement::Modal, window, cx);
    }

    fn delete_now(
        &mut self,
        targets: Vec<PathBuf>,
        job: String,
        done: Option<&'static str>,
        cx: &mut Context<Self>,
    ) {
        let ws = cx.entity().downgrade();
        run_job(
            cx,
            job,
            move |_, cancel| {
                let mut deleted = Vec::new();
                let mut errors = Vec::new();
                for path in targets {
                    if cancel.is_cancelled() {
                        break;
                    }
                    match create::delete_permanently(&path) {
                        Ok(()) => deleted.push(path),
                        // Gone meanwhile: nothing left to delete.
                        Err(_) if std::fs::symlink_metadata(&path).is_err_and(is_gone) => {
                            deleted.push(path)
                        }
                        Err(e) => errors.push(sys::reason(&e)),
                    }
                }
                (deleted, errors, cancel.is_cancelled())
            },
            move |(deleted, errors, cancelled), cx| {
                crate::disk_usage::store::note_removed(&deleted, cx);
                crate::duplicates::store::note_removed(&deleted, cx);
                if let Some(first) = errors.first() {
                    crate::notices::show_error(
                        cx,
                        format!("Couldn't delete {}: {first}", items(errors.len())),
                    );
                } else if cancelled {
                    crate::notices::show(
                        cx,
                        format!("Cancelled; {} already deleted", items(deleted.len())),
                    );
                } else if let Some(done) = done {
                    crate::notices::show(cx, done);
                }
                ws.update(cx, |ws, cx| ws.refresh_panes(cx)).ok();
            },
        );
    }
}

fn is_gone(error: std::io::Error) -> bool {
    error.kind() == std::io::ErrorKind::NotFound
}
