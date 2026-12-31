//! The Trash and deleting (spec 20 "Move to Trash", "Delete Immediately",
//! spec 40 F33 "Trash"): moving items to the Trash, deleting what is in it
//! already, Empty Trash, and files dropped on the Trash.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use gpui::{AnyWindowHandle, AppContext, Context, Window};
use nf_core::ops::create;
use nf_core::ops::journal::{
    items, locked_delete_question, locked_trash_question, trash_hint, trash_label, trash_question,
};
use nf_core::ops::{sys, Record, Step};
use nf_core::ListError;
use nf_i18n::{tf, tr};

use super::overlays::Placement;
use super::Workspace;
use crate::dialogs::confirm::ConfirmDialog;
use crate::ops::sounds::{self, Sound};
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
        // Locked items always ask: moving them needs unlocking them first.
        let locked: Vec<PathBuf> = targets
            .iter()
            .filter(|p| sys::is_locked(p))
            .cloned()
            .collect();
        let (whole, name) = self.whole_duplicate_sets(&targets, cx);
        if whole == 0 && locked.is_empty() && !crate::prefs::prefs(cx).explorer.confirm_trash {
            return self.move_to_trash(targets, Vec::new(), cx);
        }
        let (question, mut hint) = if whole > 0 {
            (
                crate::duplicates::rows::whole_sets_question(whole, name.as_deref()),
                tr(crate::duplicates::rows::WHOLE_SETS_HINT).to_string(),
            )
        } else if !locked.is_empty() {
            (
                locked_trash_question(&locked),
                trash_hint(targets.len()).to_string(),
            )
        } else {
            (
                trash_question(&targets),
                trash_hint(targets.len()).to_string(),
            )
        };
        if !locked.is_empty() {
            hint.push_str(tr(" Locked items are unlocked first."));
        }
        let ws = cx.entity().downgrade();
        let dialog = cx.new(|cx| {
            ConfirmDialog::new(
                question,
                hint,
                tr("Move to Trash"),
                true,
                move |_, cx| {
                    ws.update(cx, |ws, cx| ws.move_to_trash(targets, locked, cx))
                        .ok();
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
        crate::drop_stack::store::dropped_on_trash(cx);
        self.request_trash(paths, window, cx);
    }

    /// Move to Trash at once; undoable; a notice says what happened.
    /// `unlock` are locked targets the user agreed to move anyway.
    fn move_to_trash(
        &mut self,
        targets: Vec<PathBuf>,
        unlock: Vec<PathBuf>,
        cx: &mut Context<Self>,
    ) {
        if targets.is_empty() {
            return;
        }
        let listing = self.active_listing(cx);
        let ws = cx.entity().downgrade();
        run_job(
            cx,
            tf!("Moving {} to the Trash", items(targets.len())),
            move |_, cancel| {
                let mut results = Vec::new();
                for path in targets {
                    if cancel.is_cancelled() {
                        break;
                    }
                    let result = if unlock.contains(&path) {
                        sys::unlock(&path).and_then(|()| nf_macos::files::trash_item(&path))
                    } else {
                        nf_macos::files::trash_item(&path)
                    };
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
                        Err(e) if e.kind() == std::io::ErrorKind::Unsupported => failures.push(tf!(
                            "“{name}” can't be moved to the Trash on this volume; use Delete Immediately instead"
                        )),
                        Err(e) => failures.push(format!(
                            "{}: {}",
                            nf_i18n::quoted(&name),
                            sys::reason_at(&e, &path)
                        )),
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
                record.from_stack = crate::drop_stack::store::take_trashed(cx, &trashed);
                history::record(cx, record);
                if !names.is_empty() {
                    sounds::play(Sound::Trashed, cx);
                    crate::notices::show(cx, messages::trash_notice(&names));
                }
                if !failures.is_empty() {
                    let first = failures[0].clone();
                    crate::notices::show_error(
                        cx,
                        tf!(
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

    /// Delete Immediately: always asks. Drives can't be deleted, only what
    /// is on them; a notice says so.
    pub(super) fn confirm_delete(
        &mut self,
        targets: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (drives, targets) = nf_core::space::split_off_drives(targets);
        if !drives.is_empty() {
            crate::notices::show(cx, messages::drives_stay(&drives));
        }
        if targets.is_empty() {
            return;
        }
        let title = match targets.as_slice() {
            [one] => tf!(
                "Delete “{}” immediately?",
                nf_core::entry::display_name(one)
            ),
            _ => tf!("Delete {} immediately?", items(targets.len())),
        };
        let message = match self.whole_duplicate_sets(&targets, cx) {
            (0, _) if targets.iter().all(|p| is_in_trash(p)) => {
                tr("This can't be undone.").to_string()
            }
            (0, _) => tr("This can't be undone. The items won't go to the Trash.").to_string(),
            (whole, _) => tf!(
                "This can't be undone, and no copy of {} would be left.",
                nf_core::format::format_count(whole, tr("file"), tr("files"))
            ),
        };
        let label = tf!("Deleting {}", items(targets.len()));
        self.ask_and_delete(
            title,
            message,
            tr("Delete"),
            label,
            None,
            targets,
            window,
            cx,
        );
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
                    crate::notices::show(cx, tr("The Trash is already empty"))
                }
                Ok((paths, bytes)) => ws.ask_and_delete(
                    tr("Empty the Trash?").to_string(),
                    messages::empty_trash_hint(paths.len(), bytes),
                    tr("Empty Trash"),
                    tr("Emptying the Trash").to_string(),
                    Some(tr("Emptied the Trash")),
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
                    tf!(
                        "Couldn't empty the Trash: {}",
                        error.message(tr(nf_core::trash::TRASH_LABEL))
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
                move |window, cx| {
                    let handle = window.window_handle();
                    ws.update(cx, |ws, cx| ws.delete_now(targets, job, done, handle, cx))
                        .ok();
                },
                cx,
            )
        });
        self.show_overlay(dialog, Placement::Modal, window, cx);
    }

    /// Delete `targets` for good, except locked items: when some are
    /// left, ask whether to delete them anyway.
    fn delete_now(
        &mut self,
        targets: Vec<PathBuf>,
        job: String,
        done: Option<&'static str>,
        window: AnyWindowHandle,
        cx: &mut Context<Self>,
    ) {
        let ws = cx.entity().downgrade();
        run_job(
            cx,
            job,
            move |_, cancel| {
                let mut run = DeleteRun::default();
                for path in targets {
                    if cancel.is_cancelled() {
                        break;
                    }
                    run.delete_keeping_locked(path);
                }
                run.cancelled = cancel.is_cancelled();
                run
            },
            move |run, cx| {
                if run.locked.is_empty() || run.cancelled {
                    run.report(done, cx);
                } else {
                    run.report_progress(cx);
                    let DeleteRun { locked, held, .. } = run;
                    window
                        .update(cx, |_, window, cx| {
                            ws.update(cx, |ws, cx| {
                                ws.ask_to_delete_locked(locked, held, done, window, cx)
                            })
                        })
                        .ok();
                }
                ws.update(cx, |ws, cx| ws.refresh_panes(cx)).ok();
            },
        );
    }

    /// Delete Immediately left `locked` items, inside `held` (the targets
    /// that still exist): ask, then delete those for good, unlocked.
    fn ask_to_delete_locked(
        &mut self,
        locked: Vec<PathBuf>,
        held: Vec<PathBuf>,
        done: Option<&'static str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let ws = cx.entity().downgrade();
        let dialog = cx.new(|cx| {
            ConfirmDialog::new(
                locked_delete_question(&locked),
                tr("This can't be undone."),
                tr("Delete"),
                true,
                move |_, cx| {
                    ws.update(cx, |ws, cx| ws.delete_unlocking(held, done, cx))
                        .ok();
                },
                cx,
            )
        });
        self.show_overlay(dialog, Placement::Modal, window, cx);
    }

    fn delete_unlocking(
        &mut self,
        targets: Vec<PathBuf>,
        done: Option<&'static str>,
        cx: &mut Context<Self>,
    ) {
        let ws = cx.entity().downgrade();
        run_job(
            cx,
            tf!("Deleting {}", items(targets.len())),
            move |_, cancel| {
                let mut run = DeleteRun::default();
                for path in targets {
                    if cancel.is_cancelled() {
                        break;
                    }
                    match create::delete_permanently_unlocking(&path) {
                        Ok(()) => run.deleted.push(path),
                        Err(e) => run.failed(path, &e),
                    }
                }
                run.cancelled = cancel.is_cancelled();
                run
            },
            move |run, cx| {
                run.report(done, cx);
                ws.update(cx, |ws, cx| ws.refresh_panes(cx)).ok();
            },
        );
    }
}

/// What one deleting job did.
#[derive(Default)]
struct DeleteRun {
    deleted: Vec<PathBuf>,
    errors: Vec<String>,
    /// Locked items that were kept.
    locked: Vec<PathBuf>,
    /// Targets that still exist because they are or hold locked items.
    held: Vec<PathBuf>,
    cancelled: bool,
}

impl DeleteRun {
    /// Delete `path` for good, except the locked items in it, which are
    /// kept for the question that follows.
    fn delete_keeping_locked(&mut self, path: PathBuf) {
        let locked_before = self.locked.len();
        match create::delete_permanently(&path, &mut self.locked) {
            Ok(()) if self.locked.len() > locked_before => self.held.push(path),
            Ok(()) => self.deleted.push(path),
            Err(e) => {
                // The target stays anyway, so its locked items aren't
                // asked about: the second pass wouldn't touch them.
                self.locked.truncate(locked_before);
                self.failed(path, &e);
            }
        }
    }

    fn failed(&mut self, path: PathBuf, error: &std::io::Error) {
        // Gone meanwhile: nothing left to delete.
        if std::fs::symlink_metadata(&path).is_err_and(is_gone) {
            self.deleted.push(path);
        } else {
            self.errors.push(sys::reason_at(error, &path));
        }
    }

    /// Tell the views what is gone, play the sound for it, and show
    /// errors; no closing notice yet.
    fn report_progress(&self, cx: &mut gpui::App) {
        if !self.deleted.is_empty() {
            sounds::play(Sound::Deleted, cx);
        }
        crate::disk_usage::store::note_removed(&self.deleted, cx);
        crate::duplicates::store::note_removed(&self.deleted, cx);
        crate::compare::note_changed(self.deleted.clone(), Vec::new(), cx);
        if let Some(first) = self.errors.first() {
            crate::notices::show_error(
                cx,
                tf!("Couldn't delete {}: {first}", items(self.errors.len())),
            );
        }
    }

    /// [`Self::report_progress`], then the closing notice: cancelled, or
    /// `done` when nothing went wrong.
    fn report(&self, done: Option<&'static str>, cx: &mut gpui::App) {
        self.report_progress(cx);
        if !self.errors.is_empty() {
            return;
        }
        if self.cancelled {
            crate::notices::show(
                cx,
                tf!("Cancelled; {} already deleted", items(self.deleted.len())),
            );
        } else if let Some(done) = done {
            crate::notices::show(cx, done);
        }
    }
}

fn is_gone(error: std::io::Error) -> bool {
    error.kind() == std::io::ErrorKind::NotFound
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scripts::testdir::TestDir;
    use std::path::Path;
    use std::process::Command;

    fn chflags(flags: &str, path: &Path) {
        let ok = Command::new("chflags")
            .arg(flags)
            .arg(path)
            .status()
            .is_ok_and(|s| s.success());
        assert!(ok, "chflags {flags} {}", path.display());
    }

    #[test]
    fn locked_items_are_held_for_the_question() {
        let dir = TestDir::new("delete-locked");
        let held = dir.path().join("held");
        std::fs::create_dir(&held).unwrap();
        std::fs::write(held.join("locked"), "x").unwrap();
        std::fs::write(held.join("plain"), "x").unwrap();
        chflags("uchg", &held.join("locked"));
        let plain = dir.path().join("plain");
        std::fs::write(&plain, "x").unwrap();

        let mut run = DeleteRun::default();
        run.delete_keeping_locked(held.clone());
        run.delete_keeping_locked(plain.clone());
        assert_eq!(run.locked, [held.join("locked")]);
        assert_eq!(run.held, std::slice::from_ref(&held));
        assert_eq!(run.deleted, [plain]);
        assert!(run.errors.is_empty());
        assert!(!held.join("plain").exists());
        chflags("nouchg", &held.join("locked"));
    }

    #[test]
    fn a_target_that_fails_is_not_asked_about() {
        let dir = TestDir::new("delete-locked-failing");
        let target = dir.path().join("target");
        std::fs::create_dir(&target).unwrap();
        std::fs::write(target.join("locked"), "x").unwrap();
        // Append-only: can't be deleted, but isn't locked either.
        std::fs::write(target.join("append-only"), "x").unwrap();
        chflags("uchg", &target.join("locked"));
        chflags("uappnd", &target.join("append-only"));

        let mut run = DeleteRun::default();
        run.delete_keeping_locked(target.clone());
        assert!(run.locked.is_empty());
        assert!(run.held.is_empty());
        assert_eq!(run.errors.len(), 1);
        chflags("nouchg", &target.join("locked"));
        chflags("nouappnd", &target.join("append-only"));
    }
}
