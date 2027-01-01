//! Copies and moves from the workspace (spec 20, 15, 40 F08–F10): paste,
//! drops, Duplicate, Copy/Move to the other pane. Plans off the main
//! thread, asks about taken names, runs the transfer as a job, then
//! records it for undo, reports problems, selects the placed items in every
//! pane that shows them and flashes "Copied N items".

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::{App, AppContext, Context, Window};
use nf_core::compare::IntoFolder;
use nf_core::ops::journal::{copy_label, items, move_label};
use nf_core::ops::plan::{build_request, plan, questions, Answer, Disposition, Planned};
use nf_core::ops::transfer::{How, Item, NamePolicy, Request};
use nf_core::ops::{Mode, Outcome, Record};
use nf_core::volumes::same_volume;
use nf_i18n::{tf, tr};
use nf_macos::promises::Promised;
use tempfile::TempDir;

use super::overlays::Placement;
use super::Workspace;
use crate::dialogs::conflict::{ConflictDialog, Question};
use crate::ops::{history, messages, on_request, run_job, sounds, Contents, SystemTrash};

/// The display name of a folder for labels.
pub(super) fn folder_name(path: &Path) -> String {
    nf_core::entry::display_name(path)
}

/// The folder another app wrote dropped files into (see
/// [`Workspace::receive_dropped`]), kept until they are copied. None for files
/// that were there already.
type Staged = Option<Arc<TempDir>>;

/// What goes into one folder.
struct Group<T> {
    mode: Mode,
    dest: PathBuf,
    items: Vec<T>,
}

impl Workspace {
    /// Copy or move `sources` into `dest`: plan, ask, run.
    pub(super) fn transfer_into(
        &mut self,
        groups: Vec<(Mode, Vec<PathBuf>)>,
        dest: PathBuf,
        contents: Contents,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let groups = groups.into_iter().map(|(mode, items)| Group {
            mode,
            dest: dest.clone(),
            items,
        });
        self.transfer_groups(groups.collect(), contents, None, window, cx);
    }

    /// Copy or move items into several folders at once: one round of
    /// questions, one job, one step to undo (Copy to Other Pane, spec 44).
    pub(super) fn transfer_into_folders(
        &mut self,
        mode: Mode,
        folders: Vec<IntoFolder>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let groups = folders
            .into_iter()
            .map(|(dest, items)| Group { mode, dest, items });
        self.transfer_groups(groups.collect(), Contents::OnDisk, None, window, cx);
    }

    fn transfer_groups(
        &mut self,
        groups: Vec<Group<PathBuf>>,
        contents: Contents,
        staged: Staged,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let planning = cx.background_executor().spawn(async move {
            groups
                .into_iter()
                .filter(|group| !group.items.is_empty())
                .map(|Group { mode, dest, items }| Group {
                    items: plan(&items, &dest, mode),
                    mode,
                    dest,
                })
                .collect::<Vec<_>>()
        });
        cx.spawn_in(window, async move |this, cx| {
            let groups = planning.await;
            this.update_in(cx, |ws, window, cx| {
                ws.ask_and_run(groups, contents, staged, window, cx)
            })
            .ok();
        })
        .detach();
    }

    /// Files dropped on a folder: same volume moves, another volume
    /// copies, ⌥ copies, ⌘ moves; decided per item (00-decisions #2).
    pub(super) fn drop_files(
        &mut self,
        paths: Vec<PathBuf>,
        dest: PathBuf,
        force: Option<Mode>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let check_dest = dest.clone();
        let grouping = cx.background_executor().spawn(async move {
            let (mut copies, mut moves) = (Vec::new(), Vec::new());
            for path in paths {
                let mode = force.unwrap_or_else(|| {
                    if same_volume(&path, &check_dest) {
                        Mode::Move
                    } else {
                        Mode::Copy
                    }
                });
                match mode {
                    Mode::Copy => copies.push(path),
                    Mode::Move => moves.push(path),
                }
            }
            vec![(Mode::Move, moves), (Mode::Copy, copies)]
        });
        cx.spawn_in(window, async move |this, cx| {
            let groups = grouping.await;
            this.update_in(cx, |ws, window, cx| {
                ws.transfer_into(groups, dest, Contents::OnDisk, window, cx)
            })
            .ok();
        })
        .detach();
    }

    /// Files that another app only promised were dropped on `dest`, such as a
    /// message from Mail (spec 15). The app writes them into a folder of their
    /// own first, so that nothing half-written shows up in `dest`, and that
    /// taken names and ⌘Z work as for every copy.
    pub fn receive_dropped(
        &mut self,
        promised: Promised,
        dest: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let staged = match tempfile::Builder::new()
            .prefix("NotFinder-dropped-")
            .tempdir()
        {
            Ok(folder) => folder,
            Err(e) => {
                let e = nf_core::ops::sys::reason(&e);
                crate::notices::show_error(cx, tf!("Couldn't receive the files: {e}"));
                return;
            }
        };
        let receiving = promised.receive(staged.path());
        let (ws, window) = (cx.entity().downgrade(), window.window_handle());
        run_job(
            cx,
            tr("Receiving files from another app"),
            move |_, cancel| receiving.wait(&|| cancel.is_cancelled()),
            move |received, cx| {
                let Some(received) = received else {
                    return; // Cancelled, and the folder goes away.
                };
                if let Some(e) = messages::problems_text(&received.errors) {
                    crate::notices::show_error(cx, tf!("Couldn't receive the files: {e}"));
                }
                let group = Group {
                    mode: Mode::Copy,
                    dest,
                    items: received.files,
                };
                let staged = Some(Arc::new(staged));
                window
                    .update(cx, |_, window, cx| {
                        ws.update(cx, |ws, cx| {
                            ws.transfer_groups(vec![group], Contents::OnDisk, staged, window, cx)
                        })
                    })
                    .ok();
            },
        );
    }

    fn ask_and_run(
        &mut self,
        groups: Vec<Group<Planned>>,
        contents: Contents,
        staged: Staged,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let asked: Vec<Question> = groups
            .iter()
            .flat_map(|group| group.items.iter().map(|item| (&group.dest, item)))
            .filter(|(_, p)| p.disposition == Disposition::Taken)
            .map(|(dest, p)| Question {
                name: p.name.clone(),
                folder: folder_name(dest),
                rival_from: None,
            })
            .collect();
        if asked.is_empty() {
            self.run_groups(groups, &[], contents, staged, cx);
            return;
        }
        let ws = cx.entity().downgrade();
        let dialog = cx.new(move |cx| {
            ConflictDialog::new(
                asked,
                move |answers, _window, cx| {
                    ws.update(cx, |ws, cx| {
                        ws.run_groups(groups, &answers, contents, staged, cx)
                    })
                    .ok();
                },
                cx,
            )
        });
        self.show_overlay(dialog, Placement::Modal, window, cx);
    }

    fn run_groups(
        &mut self,
        groups: Vec<Group<Planned>>,
        answers: &[Answer],
        contents: Contents,
        staged: Staged,
        cx: &mut Context<Self>,
    ) {
        for requests in requests_by_mode(&groups, answers) {
            self.start_transfer(requests, None, contents, staged.clone(), cx);
        }
    }

    /// Run requests (of one mode) as one job.
    fn start_transfer(
        &mut self,
        requests: Vec<Request>,
        label: Option<String>,
        contents: Contents,
        staged: Staged,
        cx: &mut Context<Self>,
    ) {
        let requests: Vec<Request> = requests
            .into_iter()
            .filter(|r| !r.items.is_empty())
            .collect();
        let Some(first) = requests.first() else {
            return; // Nothing left to do: nothing happens.
        };
        let mode = first.mode;
        let count: usize = requests.iter().map(|r| r.items.len()).sum();
        // Several folders lie below the first one's level: name the top one.
        let dests = requests.iter().map(|r| &r.dest);
        let top = dests.min_by_key(|dest| dest.components().count());
        let into = folder_name(top.unwrap_or(&first.dest));
        let label = label.unwrap_or_else(|| messages::job_label(mode, count, &into));
        let ws = cx.entity().downgrade();
        run_job(
            cx,
            label,
            move |progress, cancel| {
                let outcome =
                    on_request::transfer(&requests, contents, &SystemTrash, progress, cancel);
                drop(staged);
                outcome
            },
            move |outcome, cx| {
                report_transfer(mode, &outcome, cx);
                let dests: Vec<PathBuf> = outcome.placed.into_iter().map(|p| p.dest).collect();
                ws.update(cx, |ws, cx| {
                    if !dests.is_empty() {
                        ws.select_in_panes(&dests, cx);
                    }
                    ws.refresh_panes(cx);
                })
                .ok();
            },
        );
    }

    /// Paste the pasteboard's files into `into` (or the active folder):
    /// a copy, or a move after a cut or with `force_move` (⌥⌘V).
    pub(super) fn paste(
        &mut self,
        into: Option<PathBuf>,
        force_move: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let location = self.active_tab(cx).read(cx).location().clone();
        if into.is_none() && crate::listing::refuse_in_results(&location, cx) {
            return;
        }
        let Some(dest) = into.or_else(|| self.target_folder(cx)) else {
            return; // Paste is ignored where it doesn't apply (servers).
        };
        let sources = nf_macos::pasteboard::read_files();
        if sources.is_empty() {
            crate::notices::show(cx, tr("Nothing to paste"));
            return;
        }
        let change_count = nf_macos::pasteboard::change_count();
        let contents = crate::ops::ops(cx).read(cx).pasted_contents();
        let was_cut =
            crate::ops::ops(cx).update(cx, |ops, cx| ops.take_cut_for(&sources, change_count, cx));
        let mode = if force_move || was_cut {
            Mode::Move
        } else {
            Mode::Copy
        };
        self.transfer_into(vec![(mode, sources)], dest, contents, window, cx);
    }

    /// Duplicate each target beside itself ("name copy").
    pub(super) fn duplicate(&mut self, targets: Vec<PathBuf>, cx: &mut Context<Self>) {
        if targets.is_empty() {
            return;
        }
        let names: Vec<String> = targets.iter().map(|p| folder_name(p)).collect();
        let mut requests: Vec<Request> = Vec::new();
        for target in targets {
            let Some(parent) = target.parent().map(Path::to_path_buf) else {
                continue;
            };
            let item = Item {
                source: target,
                policy: NamePolicy::CopyName,
            };
            match requests.iter_mut().find(|r| r.dest == parent) {
                Some(request) => request.items.push(item),
                None => requests.push(Request {
                    items: vec![item],
                    dest: parent,
                    mode: Mode::Copy,
                }),
            }
        }
        let label = messages::duplicate_label(&names);
        self.start_transfer(requests, Some(label), Contents::OnDisk, None, cx);
    }
}

/// The transfers to run, with the user's answers: one job for what is
/// copied and one for what is moved, in the order of `groups`.
fn requests_by_mode(groups: &[Group<Planned>], answers: &[Answer]) -> Vec<Vec<Request>> {
    let mut jobs: Vec<Vec<Request>> = Vec::new();
    let mut offset = 0;
    for Group { mode, dest, items } in groups {
        let n = questions(items);
        let end = (offset + n).min(answers.len());
        let request = build_request(items, &answers[offset.min(end)..end], dest, *mode);
        offset += n;
        match jobs.iter_mut().find(|job| job[0].mode == *mode) {
            Some(job) => job.push(request),
            None => jobs.push(vec![request]),
        }
    }
    jobs
}

/// What the app keeps and tells about a finished copy or move: the entry for
/// undo, the sound, the toast, the status bar. Not a method: the window the
/// transfer was started in may be closed by now.
fn report_transfer(mode: Mode, outcome: &Outcome, cx: &mut App) {
    let placed = outcome.placed.len();
    let partial = outcome
        .placed
        .iter()
        .any(|p| matches!(p.how, How::PartlyMoved { .. }));
    let label = if partial {
        tr("Partial move").to_string()
    } else {
        match mode {
            Mode::Copy => copy_label(placed),
            Mode::Move => move_label(placed),
        }
    };
    history::record(cx, Record::from_outcome(label, outcome));
    if let Some(sound) = sounds::for_transfer(outcome) {
        sounds::play(sound, cx);
    }
    if let Some(text) = messages::problems_text(&outcome.problems) {
        crate::notices::show_error(cx, text);
    } else if outcome.cancelled {
        crate::notices::show(
            cx,
            if placed > 0 {
                tf!(
                    "Cancelled; {} were already done and can be undone",
                    items(placed)
                )
            } else {
                tr("Cancelled").to_string()
            },
        );
    }
    if placed > 0 {
        crate::status_bar::flash(
            cx,
            messages::flash_label(mode, placed),
            crate::status_bar::FLASH_DURATION,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nf_core::ops::plan::Disposition::{Free, Taken};

    fn group(mode: Mode, dest: &str, items: &[(&str, Disposition)]) -> Group<Planned> {
        let planned = |(name, disposition): &(&str, Disposition)| Planned {
            source: PathBuf::from("/Mac/Trip").join(name),
            name: name.to_string(),
            disposition: *disposition,
        };
        Group {
            mode,
            dest: dest.into(),
            items: items.iter().map(planned).collect(),
        }
    }

    /// Copy to Other Pane with files from subfolders: every file goes to its
    /// folder, with the answer given for it, and it is one step to undo.
    #[test]
    fn several_folders_are_one_job() {
        let groups = [
            group(Mode::Copy, "/Backup/Trip", &[("a", Free), ("b", Taken)]),
            group(Mode::Copy, "/Backup/Trip/Videos", &[("c", Taken)]),
        ];
        let jobs = requests_by_mode(&groups, &[Answer::Skip, Answer::Replace]);
        assert_eq!(jobs.len(), 1);
        let placed: Vec<(&Path, Vec<&Path>)> = jobs[0]
            .iter()
            .map(|r| {
                let items = r.items.iter().map(|i| i.source.as_path());
                (r.dest.as_path(), items.collect())
            })
            .collect();
        assert_eq!(
            placed,
            [
                (Path::new("/Backup/Trip"), vec![Path::new("/Mac/Trip/a")]),
                (
                    Path::new("/Backup/Trip/Videos"),
                    vec![Path::new("/Mac/Trip/c")]
                ),
            ]
        );
        assert_eq!(jobs[0][1].items[0].policy, NamePolicy::Replace);
    }

    /// A drop of files from this drive and another one.
    #[test]
    fn copies_and_moves_are_two_jobs() {
        let groups = [
            group(Mode::Move, "/D", &[("a", Free)]),
            group(Mode::Copy, "/D", &[("b", Free)]),
        ];
        let jobs = requests_by_mode(&groups, &[]);
        let modes: Vec<Mode> = jobs.iter().map(|job| job[0].mode).collect();
        assert_eq!(modes, [Mode::Move, Mode::Copy]);
    }
}
