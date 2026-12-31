//! Looking into the folders that are on both sides (spec 44 "Subfolders"):
//! after the two compared folders were read, off the main thread, and again
//! where something changes. What is found is shown in steps, so that a slow
//! drive has results long before the end.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use futures::StreamExt;
use gpui::{App, Context, Global, Subscription, Task};
use nf_core::compare::{
    look_inside, FolderPair, Found, Inside, Looking, Reading, Side, Unfinished,
};
use nf_core::ops::sys::Identity;
use nf_core::watch::{TreeChange, TreeWatch};

use super::reading::SHOW_AFTER;
use super::Comparison;

/// The time between two steps, at least.
const STEP: Duration = Duration::from_secs(1);
/// Changes that come in within this time are looked at together.
const BATCH: Duration = Duration::from_millis(500);

/// What the comparison knows about the folders on both sides.
#[derive(Default)]
pub(super) struct Subfolders {
    /// What was read, also while the comparison waits. It is what is shown.
    pub found: Arc<Inside>,
    /// Everything is being read again: what was read this time. It takes the
    /// place of `found` at the end.
    again: Option<Inside>,
    /// The two folders it was found in.
    of: [Option<Identity>; 2],
    pub job: Option<Job>,
    /// Folders to read again, on each side.
    changed: [HashSet<PathBuf>; 2],
    /// Items that came, went or got another name.
    replaced: [HashSet<PathBuf>; 2],
    /// Something is left to do after the job.
    due: bool,
    /// The user stopped it: only what changes is read.
    pub stopped: bool,
    watches: Vec<Task<()>>,
}

/// Folders being looked into.
pub(super) struct Job {
    id: u64,
    pub reading: Arc<[Reading; 2]>,
    found: Arc<Mutex<Vec<Found>>>,
    /// The sides changed places since it started.
    swapped: bool,
    pub started: Instant,
    /// The progress seen last, and since when.
    pub seen: [(usize, usize); 2],
    pub seen_at: Instant,
    /// Something was found that isn't shown yet.
    news: bool,
    shown_at: Instant,
}

impl Drop for Job {
    fn drop(&mut self) {
        self.reading.iter().for_each(Reading::stop);
    }
}

impl Job {
    /// The items found and read on both sides, and the side that keeps the
    /// other waiting when nothing new comes.
    pub fn progress(&self) -> (usize, usize) {
        let [left, right] = self.seen;
        (left.0 + right.0, left.1 + right.1)
    }

    pub fn waits_for(&self) -> usize {
        let position = self.reading.iter().position(Reading::is_waiting);
        position.unwrap_or(0) ^ usize::from(self.swapped)
    }
}

/// Paths that NotFinder itself has just changed. macOS doesn't report every
/// change on network drives.
struct Touched(Vec<PathBuf>);

impl Global for Touched {}

/// Tell all comparisons that these items were changed.
pub fn note_changed(paths: Vec<PathBuf>, cx: &mut App) {
    if !paths.is_empty() {
        cx.set_global(Touched(paths));
    }
}

/// Look again at what [`note_changed`] tells.
pub(super) fn observe_touched(cx: &mut Context<Comparison>) -> Subscription {
    cx.observe_global::<Touched>(Comparison::on_touched)
}

impl Subfolders {
    /// Everything has to be read again. Until then the results stay.
    pub fn read_again(&mut self) {
        self.interrupt();
        self.again = Some(Inside::default());
        self.stopped = false;
    }

    /// End the job, to begin another one with what is known by then.
    fn interrupt(&mut self) {
        self.take_found();
        self.job = None;
    }

    /// Read again what couldn't be read, and go on after Stop.
    pub fn try_again(&mut self) {
        self.stopped = false;
        for side in 0..2 {
            let unread = self.found.unread(side).map(|path| path.to_path_buf());
            self.changed[side].extend(unread);
        }
    }

    /// Nobody waits for the results any more.
    pub fn pause(&mut self) {
        *self = Subfolders {
            found: std::mem::take(&mut self.found),
            again: Some(Inside::default()),
            of: self.of,
            ..Default::default()
        };
    }

    pub fn swap(&mut self) {
        self.take_found();
        Arc::make_mut(&mut self.found).swap();
        if let Some(again) = &mut self.again {
            again.swap();
        }
        self.of.swap(0, 1);
        self.changed.swap(0, 1);
        self.replaced.swap(0, 1);
        if let Some(job) = &mut self.job {
            job.swapped = !job.swapped;
            job.seen.swap(0, 1);
        }
    }

    /// Whether the user stopped it before it was through.
    pub fn is_unfinished(&self) -> bool {
        self.stopped && self.job.is_none()
    }

    /// Nothing is being read, or about to be.
    pub fn is_settled(&self) -> bool {
        self.job.is_none() && !self.due
    }

    /// The compared folder of `side` was read once more.
    pub fn follow(&mut self, side: usize, before: &Side, now: &Side) {
        for known in self.all_known() {
            known.follow(side, before, now);
        }
    }

    fn all_known(&mut self) -> impl Iterator<Item = &mut Inside> {
        std::iter::once(Arc::make_mut(&mut self.found)).chain(&mut self.again)
    }

    /// One of the compared folders can't be read: neither can what is in it.
    fn give_up(&mut self) {
        self.job = None;
        self.again = Some(Inside::default());
    }

    /// Take over what the job has found until now.
    fn take_found(&mut self) {
        let Some(job) = &mut self.job else {
            return;
        };
        let mut found = job.found.lock().unwrap_or_else(PoisonError::into_inner);
        if found.is_empty() {
            return;
        }
        let known = Arc::make_mut(&mut self.found);
        for folder in found.drain(..) {
            let side = folder.side ^ usize::from(job.swapped);
            let put = |inside: &mut Inside| {
                let (path, other) = (folder.folder.clone(), folder.other.clone());
                inside.put(side, path, other, folder.read.clone());
            };
            put(known);
            if let Some(again) = &mut self.again {
                put(again);
            }
        }
        job.news = true;
    }

    /// Forget folders that are other ones by now.
    fn forget_replaced(&mut self) {
        for side in 0..2 {
            for path in std::mem::take(&mut self.replaced[side]) {
                self.all_known().for_each(|known| known.forget(side, &path));
            }
        }
    }

    /// The changed folders with their counterparts, as far as they are
    /// known. Others are inside of something that is only on one side.
    fn take_changed(&mut self) -> Vec<FolderPair> {
        // What isn't known yet is read anyway.
        let known = self.again.as_ref().unwrap_or(&self.found);
        changed_pairs(known, std::mem::take(&mut self.changed))
    }

    /// Whether a change concerns anything that was compared.
    fn concerns(&self, side: usize, change: &TreeChange) -> bool {
        let known = |path: &PathBuf| self.found.get(side, path).is_some();
        // The job may know it by now.
        self.job.is_some()
            || change.everything
            || change.folders.iter().any(known)
            || change.replaced.iter().any(known)
    }
}

/// See [`Subfolders::take_changed`].
fn changed_pairs(known: &Inside, changed: [HashSet<PathBuf>; 2]) -> Vec<FolderPair> {
    // By the left folder: both sides of one can have changed.
    let mut pairs: HashMap<Arc<Path>, FolderPair> = HashMap::new();
    for (side, folders) in changed.into_iter().enumerate() {
        for folder in folders {
            let Some(other) = known.counterpart(side, &folder).cloned() else {
                continue;
            };
            let mut paths = [Arc::from(folder), other];
            if side == 1 {
                paths.swap(0, 1);
            }
            let pair = pairs.entry(paths[0].clone()).or_insert_with(|| FolderPair {
                read: [0, 1].map(|side| known.get(side, &paths[side]).cloned()),
                paths,
            });
            pair.read[side] = None;
        }
    }
    let mut pairs: Vec<FolderPair> = pairs.into_values().collect();
    pairs.sort_by(|a, b| a.paths[0].cmp(&b.paths[0]));
    pairs
}

impl Comparison {
    /// Look into the folders on both sides that nobody has looked into, and
    /// into those that changed. `told`: the user sees that something is
    /// going on already.
    pub(super) fn look_inside(&mut self, told: bool, cx: &mut Context<Self>) {
        if self.paused {
            return;
        }
        if self.subfolders.job.is_some() || self.sides.iter().any(|side| side.job.is_some()) {
            self.subfolders.due = true;
            return;
        }
        let [Some(left), Some(right)] = [0, 1].map(|ix| self.sides[ix].read.clone()) else {
            return;
        };
        let known = &mut self.subfolders;
        known.due = false;
        if left.unfinished.is_some() || right.unfinished.is_some() {
            return;
        }
        known.forget_replaced();
        let mut folders = known.take_changed();
        if !known.stopped {
            folders.push(FolderPair {
                paths: [0, 1].map(|ix| Arc::from(self.sides[ix].folder.as_path())),
                read: [Some(left), Some(right)],
            });
        }
        if folders.is_empty() {
            return;
        }
        self.last_job += 1;
        let (id, now) = (self.last_job, Instant::now());
        let reading = Arc::<[Reading; 2]>::default();
        let found = Arc::<Mutex<Vec<Found>>>::default();
        let task = {
            let (reading, found) = (reading.clone(), Arc::clone(&found));
            let before = match &known.again {
                Some(again) => Arc::new(again.clone()),
                None => known.found.clone(),
            };
            let deeper = !known.stopped;
            cx.background_executor().spawn(async move {
                let how = Looking {
                    known: &before,
                    deeper,
                    reading: &reading,
                };
                look_inside(folders, how, &|folder: Found| {
                    let mut found = found.lock().unwrap_or_else(PoisonError::into_inner);
                    found.push(folder);
                });
            })
        };
        known.job = Some(Job {
            id,
            reading,
            found,
            swapped: false,
            started: match told {
                true => now.checked_sub(SHOW_AFTER).unwrap_or(now),
                false => now,
            },
            seen: Default::default(),
            seen_at: now,
            news: false,
            shown_at: now,
        });
        cx.spawn(async move |this, cx| {
            task.await;
            this.update(cx, |this, cx| {
                let job = this.subfolders.job.as_ref();
                if job.is_some_and(|job| job.id == id) {
                    this.finish_look(cx);
                }
            })
            .ok();
        })
        .detach();
        self.tick(cx);
    }

    fn finish_look(&mut self, cx: &mut Context<Self>) {
        self.subfolders.take_found();
        let Some(job) = self.subfolders.job.take() else {
            return;
        };
        let known = &mut self.subfolders;
        if let Some(again) = known.again.take() {
            known.found = Arc::new(again);
        }
        log::debug!("looked into folders: {} items known", known.found.len());
        if job.news || self.shown.is_none() {
            self.lay_out_again(cx);
        }
        if self.subfolders.due {
            self.look_inside(false, cx);
        }
        cx.notify();
    }

    /// Called a few times a second while folders are read: note the
    /// progress, and show what was found every now and then.
    pub(super) fn follow_look(&mut self, now: Instant, cx: &mut Context<Self>) {
        self.subfolders.take_found();
        let Some(job) = &mut self.subfolders.job else {
            return;
        };
        let mut seen = [0, 1].map(|side| job.reading[side].progress());
        if job.swapped {
            seen.swap(0, 1);
        }
        if seen != job.seen {
            (job.seen, job.seen_at) = (seen, now);
        }
        let is_time = match self.shown {
            // Folders that are quickly looked into appear with their result.
            None => job.started.elapsed() >= SHOW_AFTER,
            Some(_) => job.news && now - job.shown_at >= STEP.max(self.arrange_cost * 4),
        };
        if is_time {
            (job.news, job.shown_at) = (false, now);
            self.lay_out_again(cx);
        }
    }

    /// Stop looking. What was found stays.
    pub(super) fn stop_looking(&mut self, cx: &mut Context<Self>) {
        self.subfolders.take_found();
        let known = &mut self.subfolders;
        known.stopped = true;
        known.due = false;
        known.again = None;
        if known.job.take().is_none() {
            return;
        }
        // Nobody reads these again: what is known about them is wrong.
        known.forget_replaced();
        for side in 0..2 {
            for folder in std::mem::take(&mut known.changed[side]) {
                Arc::make_mut(&mut known.found).forget(side, &folder);
            }
        }
        self.lay_out_again(cx);
    }

    /// Go on where Stop ended it.
    pub(super) fn go_on(&mut self, cx: &mut Context<Self>) {
        self.subfolders.stopped = false;
        self.look_inside(true, cx);
        cx.notify();
    }

    /// Both compared folders were read. What was found in other ones, such
    /// as on another drive with the same name, doesn't count.
    pub(super) fn check_found(&mut self) {
        let [Some(left), Some(right)] = [0, 1].map(|ix| self.sides[ix].read.as_ref()) else {
            return;
        };
        let of = [left.folder, right.folder];
        let known = &mut self.subfolders;
        if known.of != of {
            (known.of, known.found) = (of, Arc::default());
        }
        let failed = |side: &Side| matches!(side.unfinished, Some(Unfinished::Failed(_)));
        if failed(left) || failed(right) {
            known.give_up();
        }
    }

    /// Read folders again when something in them changes, however deep.
    pub(super) fn watch_subfolders(&mut self, cx: &mut Context<Self>) {
        let watches = self.sides.iter().map(|side| {
            let folder = side.folder.clone();
            let (tx, mut rx) = futures::channel::mpsc::unbounded::<TreeChange>();
            let create = cx.background_executor().spawn({
                let folder = folder.clone();
                async move {
                    TreeWatch::new(&folder, move |change| {
                        let _ = tx.unbounded_send(change);
                    })
                }
            });
            cx.spawn(async move |this, cx| {
                let _watch = match create.await {
                    Ok(watch) => watch,
                    Err(e) => {
                        log::debug!("can't watch the subfolders of {}: {e}", folder.display());
                        return;
                    }
                };
                while let Some(mut change) = rx.next().await {
                    let Ok(cost) = this.read_with(cx, |this, _| this.arrange_cost) else {
                        break;
                    };
                    cx.background_executor().timer(BATCH.max(cost * 4)).await;
                    while let Ok(next) = rx.try_recv() {
                        change.add(next);
                    }
                    let told = this.update(cx, |this, cx| {
                        // Swap Sides may have moved it.
                        let side = this.sides.iter().position(|side| side.folder == folder);
                        if let Some(side) = side {
                            this.on_change_inside(side, change, cx);
                        }
                    });
                    if told.is_err() {
                        break;
                    }
                }
            })
        });
        self.subfolders.watches = watches.collect();
    }

    fn on_change_inside(&mut self, side: usize, change: TreeChange, cx: &mut Context<Self>) {
        let known = &mut self.subfolders;
        if self.paused || !known.concerns(side, &change) {
            return;
        }
        if change.everything && !known.stopped {
            known.read_again();
        }
        known.changed[side].extend(change.folders);
        known.replaced[side].extend(change.replaced);
        self.look_inside(false, cx);
    }

    /// NotFinder changed something itself: that doesn't wait until everything
    /// else was looked into.
    fn on_touched(&mut self, cx: &mut Context<Self>) {
        let Some(paths) = cx.try_global::<Touched>().map(|touched| touched.0.clone()) else {
            return;
        };
        for side in 0..2 {
            let folder = self.sides[side].folder.clone();
            let inside = paths.iter().filter(|path| path.starts_with(&folder));
            let mut change = TreeChange::default();
            for path in inside {
                change.folders.extend(path.parent().map(Path::to_path_buf));
                change.replaced.insert(path.clone());
            }
            if !change.folders.is_empty() && self.subfolders.concerns(side, &change) {
                self.subfolders.interrupt();
                self.on_change_inside(side, change, cx);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known() -> Inside {
        let mut inside = Inside::default();
        for folder in ["Maps", "Videos", "Videos/Raw"] {
            let paths = ["/Mac", "/Backup"].map(|root| Path::new(root).join(folder));
            for side in 0..2 {
                let [path, other] = [&paths[side], &paths[1 - side]];
                let read = Arc::new(Side::complete(Vec::new()));
                inside.put(side, path.as_path().into(), other.as_path().into(), read);
            }
        }
        inside
    }

    fn set(paths: &[&str]) -> HashSet<PathBuf> {
        paths.iter().map(PathBuf::from).collect()
    }

    /// Only the side that changed is read again: the other one can be slow.
    #[test]
    fn a_change_is_looked_at_with_its_counterpart() {
        let changed = [
            set(&["/Mac/Videos", "/Mac/New/deep"]),
            set(&["/Backup/Videos/Raw", "/Backup"]),
        ];
        let pairs = changed_pairs(&known(), changed);
        let pairs: Vec<_> = pairs
            .iter()
            .map(|pair| {
                let [left, right] = &pair.paths;
                let read = pair.read.each_ref().map(Option::is_none);
                (left.to_str().unwrap(), right.to_str().unwrap(), read)
            })
            .collect();
        assert_eq!(
            pairs,
            [
                ("/Mac/Videos", "/Backup/Videos", [true, false]),
                ("/Mac/Videos/Raw", "/Backup/Videos/Raw", [false, true]),
            ]
        );
        // Both sides of a folder changed: it is one pair.
        let both = [set(&["/Mac/Maps"]), set(&["/Backup/Maps"])];
        let pairs = changed_pairs(&known(), both);
        assert_eq!(pairs.len(), 1);
        assert!(pairs[0].read.iter().all(Option::is_none));
    }

    #[test]
    fn a_replaced_folder_is_forgotten_with_what_was_in_it() {
        let mut subfolders = Subfolders {
            found: Arc::new(known()),
            ..Default::default()
        };
        subfolders.replaced[1] = set(&["/Backup/Videos", "/Backup/a.txt"]);
        subfolders.forget_replaced();
        let left = |side, path: &str| subfolders.found.get(side, Path::new(path)).is_some();
        assert!(!left(1, "/Backup/Videos") && !left(1, "/Backup/Videos/Raw"));
        assert!(left(1, "/Backup/Maps") && left(0, "/Mac/Videos"));
    }

    /// A build that runs in a folder on one side only isn't followed.
    #[test]
    fn changes_elsewhere_are_ignored() {
        let subfolders = Subfolders {
            found: Arc::new(known()),
            ..Default::default()
        };
        let change = |folder: &str| TreeChange {
            folders: set(&[folder]),
            ..Default::default()
        };
        assert!(subfolders.concerns(0, &change("/Mac/Videos")));
        assert!(!subfolders.concerns(1, &change("/Mac/Videos")));
        assert!(!subfolders.concerns(0, &change("/Mac/New/deep")));
        let everything = TreeChange {
            everything: true,
            ..Default::default()
        };
        assert!(subfolders.concerns(0, &everything));
    }
}
