//! Looking into the folders that are on both sides (spec 44 "Subfolders"):
//! after the two compared folders were read, off the main thread, and again
//! where something changes. What is found is shown in steps, so that a slow
//! drive has results long before the end.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use futures::StreamExt;
use gpui::{App, Context, Global, Subscription, Task};
use nf_core::compare::{look_inside, Found, Inside, Looking, Reading, Side, Unfinished};
use nf_core::ops::sys::Identity;
use nf_core::watch::{TreeChange, TreeWatch};

use super::reading::{LOOK, SHOW_AFTER};
use super::Comparison;

/// The time between two steps, at least.
const STEP: Duration = Duration::from_secs(1);
/// Changes that come in within this time are looked at together.
const BATCH: Duration = Duration::from_millis(500);

/// What the comparison knows about the folders on both sides.
#[derive(Default)]
pub(super) struct Subfolders {
    /// What was read, also while the comparison waits. It is what is shown.
    /// What has to be read again is stale in it until a job has done that; at
    /// the end, and after Stop, nothing in it is.
    pub found: Arc<Inside>,
    /// The two folders it was found in.
    of: [Option<Identity>; 2],
    pub job: Option<Job>,
    /// What changed since the job started, on each side: it may have read
    /// that before.
    changed: [TreeChange; 2],
    /// Something is left to do after the job.
    due: bool,
    /// The user stopped it: only what changes is read.
    pub stopped: bool,
    /// The rows on screen don't show all of `found` yet.
    pub news: bool,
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

/// What NotFinder itself has just changed. macOS doesn't report every change
/// on network drives.
struct Touched {
    /// Items that came, went or got another name.
    replaced: Vec<PathBuf>,
    /// The same items as before, with other tags for example.
    edited: Vec<PathBuf>,
}

impl Global for Touched {}

/// Tell all comparisons that these items came, went or got another name, and
/// those were `edited`.
pub fn note_changed(replaced: Vec<PathBuf>, edited: Vec<PathBuf>, cx: &mut App) {
    if !replaced.is_empty() || !edited.is_empty() {
        cx.set_global(Touched { replaced, edited });
    }
}

/// Look again at what [`note_changed`] tells.
pub(super) fn observe_touched(cx: &mut Context<Comparison>) -> Subscription {
    cx.observe_global::<Touched>(Comparison::on_touched)
}

impl Touched {
    /// What it means for the compared folder `folder`.
    fn below(&self, folder: &Path) -> TreeChange {
        let mut change = TreeChange::default();
        let all = self.replaced.iter().chain(&self.edited);
        for path in all.filter(|path| path.starts_with(folder)) {
            change.folders.extend(path.parent().map(Path::to_path_buf));
        }
        let replaced = self.replaced.iter();
        change.replaced = replaced
            .filter(|path| path.starts_with(folder))
            .cloned()
            .collect();
        change
    }
}

impl Subfolders {
    fn found_mut(&mut self) -> &mut Inside {
        Arc::make_mut(&mut self.found)
    }

    /// Everything has to be read again. Until then the results stay.
    pub fn read_again(&mut self) {
        self.interrupt();
        self.mark_all();
        self.stopped = false;
    }

    fn mark_all(&mut self) {
        for side in 0..2 {
            self.found_mut().mark_all(side);
        }
    }

    /// End the job, to begin another one: that also reads what this one
    /// didn't get to.
    fn interrupt(&mut self) {
        self.take_found();
        self.job = None;
    }

    /// Read again what couldn't be read, and go on after Stop.
    pub fn try_again(&mut self) {
        self.stopped = false;
        self.take_found();
        self.found_mut().mark_unread();
    }

    /// Nobody waits for the results any more. Later everything has to be read
    /// again.
    pub fn pause(&mut self) {
        self.take_found();
        self.mark_all();
        *self = Subfolders {
            found: std::mem::take(&mut self.found),
            of: self.of,
            ..Default::default()
        };
    }

    pub fn swap(&mut self) {
        self.take_found();
        self.found_mut().swap();
        self.of.swap(0, 1);
        self.changed.swap(0, 1);
        if let Some(job) = &mut self.job {
            job.swapped = !job.swapped;
            job.seen.swap(0, 1);
        }
    }

    /// Whether the user stopped it.
    pub fn is_stopped(&self) -> bool {
        self.stopped && self.job.is_none()
    }

    /// Nothing is being read, or about to be.
    pub fn is_settled(&self) -> bool {
        self.job.is_none() && !self.due
    }

    /// The compared folder of `side` was read once more.
    pub fn follow(&mut self, side: usize, before: &Side, now: &Side) {
        self.news |= self.found_mut().follow(side, before, now);
    }

    /// Other folders are compared now, or one of them can't be read: nothing
    /// that was found counts any more.
    fn start_over(&mut self) {
        self.interrupt();
        (self.found, self.news) = (Arc::default(), true);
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
        let swapped = usize::from(job.swapped);
        let found = found.drain(..).map(|folder| Found {
            side: folder.side ^ swapped,
            ..folder
        });
        Arc::make_mut(&mut self.found).put_all(found);
        self.news = true;
    }

    /// Note what changed: it is stale now. Call it without a job, which could
    /// still bring what it read before the change.
    fn take_changed(&mut self) {
        for (side, change) in std::mem::take(&mut self.changed).into_iter().enumerate() {
            if change == TreeChange::default() {
                continue;
            }
            let found = self.found_mut();
            let news = found.forget(side, change.replaced.iter().map(PathBuf::as_path));
            found.mark(side, change.folders.iter().map(PathBuf::as_path));
            if change.everything {
                found.mark_all(side);
            }
            self.news |= news;
        }
    }

    /// Nobody reads again what is stale: then it doesn't count any more.
    fn forget_stale(&mut self) {
        if self.found.has_stale() {
            self.news |= self.found_mut().forget_stale();
        }
    }

    /// Whether there is anything to do for a job. Nothing is stale any more
    /// when it is through.
    fn prepare(&mut self) -> bool {
        self.due = false;
        self.take_changed();
        !self.stopped || self.found.has_stale()
    }

    /// The job is through. What is still stale is gone, or there was too much.
    fn finish(&mut self) {
        self.interrupt();
        self.forget_stale();
    }

    /// Stop looking. What is up to date stays.
    fn stop(&mut self) {
        self.interrupt();
        self.take_changed();
        self.forget_stale();
        (self.stopped, self.due) = (true, false);
    }

    /// Whether a change concerns anything that was compared.
    fn concerns(&self, side: usize, change: &TreeChange) -> bool {
        // The job may know it by now.
        self.job.is_some()
            || change.everything
            || change
                .folders
                .iter()
                .any(|path| self.found.knows(side, path))
            || change
                .replaced
                .iter()
                .any(|path| self.found.knows(side, path))
    }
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
        let go_on = known.prepare();
        if left.unfinished.is_some() || right.unfinished.is_some() {
            known.forget_stale();
            return;
        }
        if !go_on {
            return;
        }
        self.last_job += 1;
        let (id, now) = (self.last_job, Instant::now());
        let reading = Arc::<[Reading; 2]>::default();
        let found = Arc::<Mutex<Vec<Found>>>::default();
        let task = {
            let (reading, found) = (reading.clone(), Arc::clone(&found));
            let (before, new) = (known.found.clone(), !known.stopped);
            cx.background_executor().spawn(async move {
                let how = Looking {
                    known: &before,
                    new,
                    reading: &reading,
                };
                look_inside([left, right], how, &|folder: Found| {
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
        self.subfolders.finish();
        let known = &self.subfolders.found;
        log::debug!("looked into folders: {} items known", known.len());
        if self.shown.is_none() {
            self.subfolders.news = true;
        }
        if self.subfolders.due {
            self.look_inside(false, cx);
        }
        self.check_contents(cx);
        self.show_news(cx);
        cx.notify();
    }

    /// Bring the rows up to date, unless that is going on: starting again and
    /// again, it would never be through. `show` calls this once more.
    pub(super) fn show_news(&mut self, cx: &mut Context<Self>) {
        if self.subfolders.news && self.arranging.is_none() {
            if let Some(job) = &mut self.subfolders.job {
                job.shown_at = Instant::now();
            }
            self.lay_out_again(cx);
        }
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
            Some(_) => now - job.shown_at >= STEP.max(self.arrange_cost * 4),
        };
        if is_time {
            self.subfolders.news |= self.shown.is_none();
            self.show_news(cx);
        }
    }

    /// Stop looking. What was found stays.
    pub(super) fn stop_looking(&mut self, cx: &mut Context<Self>) {
        self.subfolders.stop();
        self.show_news(cx);
    }

    /// Go on where Stop ended it.
    pub(super) fn go_on(&mut self, cx: &mut Context<Self>) {
        self.subfolders.stopped = false;
        self.contents.go_on();
        self.look_inside(true, cx);
        self.check_contents(cx);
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
        let failed = |side: &Side| matches!(side.unfinished, Some(Unfinished::Failed(_)));
        if known.of != of || failed(left) || failed(right) {
            if known.of != of {
                self.contents.read_again();
            }
            known.start_over();
            known.of = of;
        }
    }

    /// Read folders again when something in them changes, however deep.
    pub(super) fn watch_subfolders(&mut self, cx: &mut Context<Self>) {
        let watches = self.sides.iter().map(|side| {
            let folder = side.folder.clone();
            let (tx, mut rx) = futures::channel::mpsc::unbounded::<TreeChange>();
            let create = {
                let folder = folder.clone();
                move || {
                    let (folder, tx) = (folder.clone(), tx.clone());
                    TreeWatch::new(&folder, move |change| {
                        let _ = tx.unbounded_send(change);
                    })
                }
            };
            cx.spawn(async move |this, cx| {
                let mut missed = TreeChange::default();
                let _watch = loop {
                    let create = create.clone();
                    match cx
                        .background_executor()
                        .spawn(async move { create() })
                        .await
                    {
                        Ok(watch) => break watch,
                        Err(e) => log::debug!("can't watch {}: {e}", folder.display()),
                    }
                    // Its drive isn't there, but it can come back.
                    missed.everything = true;
                    cx.background_executor().timer(LOOK).await;
                };
                if missed.everything {
                    let missed = missed.clone();
                    let told =
                        this.update(cx, |this, cx| this.on_change_below(&folder, missed, cx));
                    if told.is_err() {
                        return;
                    }
                }
                while let Some(mut change) = rx.next().await {
                    let Ok(cost) = this.read_with(cx, |this, _| this.arrange_cost) else {
                        break;
                    };
                    cx.background_executor().timer(BATCH.max(cost * 4)).await;
                    while let Ok(next) = rx.try_recv() {
                        change.add(next);
                    }
                    let told =
                        this.update(cx, |this, cx| this.on_change_below(&folder, change, cx));
                    if told.is_err() {
                        break;
                    }
                }
            })
        });
        self.subfolders.watches = watches.collect();
    }

    fn on_change_below(&mut self, folder: &Path, change: TreeChange, cx: &mut Context<Self>) {
        // Swap Sides may have moved it.
        let Some(side) = self.sides.iter().position(|side| side.folder == folder) else {
            return;
        };
        self.note_contents_changed(change.clone(), cx);
        let known = &mut self.subfolders;
        if self.paused || !known.concerns(side, &change) {
            return;
        }
        known.changed[side].add(change);
        if known.stopped && known.changed[side].everything {
            // The user had enough of reading everything.
            self.stop_looking(cx);
            return;
        }
        self.look_inside(false, cx);
        self.show_what_is_gone(cx);
    }

    /// A job shows what it finds, but there may be none.
    fn show_what_is_gone(&mut self, cx: &mut Context<Self>) {
        if self.subfolders.job.is_none() && self.shown.is_some() {
            self.show_news(cx);
        }
    }

    /// NotFinder changed something itself: that doesn't wait until everything
    /// else was looked into.
    fn on_touched(&mut self, cx: &mut Context<Self>) {
        let Some(touched) = cx.try_global::<Touched>().filter(|_| !self.paused) else {
            return;
        };
        let changes = [0, 1].map(|side| touched.below(&self.sides[side].folder));
        let mut concerned = false;
        for (side, change) in changes.into_iter().enumerate() {
            self.note_contents_changed(change.clone(), cx);
            if !change.folders.is_empty() && self.subfolders.concerns(side, &change) {
                self.subfolders.changed[side].add(change);
                concerned = true;
            }
        }
        if concerned {
            let told = self.progress().is_some();
            self.subfolders.interrupt();
            self.look_inside(told, cx);
            self.show_what_is_gone(cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    fn known() -> Inside {
        let mut inside = Inside::default();
        for folder in ["Maps", "Videos", "Videos/Raw"] {
            let paths = ["/Mac", "/Backup"].map(|root| Path::new(root).join(folder));
            for side in 0..2 {
                let [path, other] = [&paths[side], &paths[1 - side]];
                inside.put_all([Found {
                    side,
                    folder: path.as_path().into(),
                    other: other.as_path().into(),
                    read: Arc::new(Side::complete(Vec::new())),
                }]);
            }
        }
        inside
    }

    fn set(paths: &[&str]) -> HashSet<PathBuf> {
        paths.iter().map(PathBuf::from).collect()
    }

    fn subfolders() -> Subfolders {
        Subfolders {
            found: Arc::new(known()),
            ..Default::default()
        }
    }

    /// `subfolders` with a job that has read these folders on the left again.
    fn reading(mut subfolders: Subfolders, folders: &[&str]) -> Subfolders {
        let now = Instant::now();
        let found = folders.iter().map(|folder| Found {
            side: 0,
            folder: Path::new("/Mac").join(folder).into(),
            other: Path::new("/Backup").join(folder).into(),
            read: Arc::new(Side::complete(Vec::new())),
        });
        subfolders.job = Some(Job {
            id: 1,
            reading: Default::default(),
            found: Arc::new(Mutex::new(found.collect())),
            swapped: false,
            started: now,
            seen: Default::default(),
            seen_at: now,
            shown_at: now,
        });
        subfolders
    }

    fn change(folders: &[&str]) -> TreeChange {
        TreeChange {
            folders: set(folders),
            ..Default::default()
        }
    }

    /// Which of these are up to date on the left.
    fn fresh(subfolders: &Subfolders) -> [bool; 3] {
        let folders = ["/Mac/Maps", "/Mac/Videos", "/Mac/Videos/Raw"];
        folders.map(|folder| subfolders.found.fresh(0, Path::new(folder)).is_some())
    }

    fn known_at_all(subfolders: &Subfolders, side: usize) -> usize {
        let root = ["/Mac", "/Backup"][side];
        let folders = ["Maps", "Videos", "Videos/Raw"].map(|f| Path::new(root).join(f));
        let known = folders.iter().filter(|f| subfolders.found.knows(side, f));
        known.count()
    }

    /// Refresh, then Stop: what wasn't read again could have changed. It must
    /// not stay "Same" for good.
    #[test]
    fn stop_forgets_what_was_not_read_again() {
        let mut subfolders = subfolders();
        subfolders.read_again();
        assert_eq!(fresh(&subfolders), [false; 3]);
        assert_eq!(known_at_all(&subfolders, 0), 3, "it is shown until then");
        assert!(subfolders.prepare());
        let mut subfolders = reading(subfolders, &["Maps"]);
        subfolders.stop();
        assert!(subfolders.news);
        assert_eq!(fresh(&subfolders), [true, false, false]);
        assert_eq!(known_at_all(&subfolders, 0), 1);
        assert_eq!(known_at_all(&subfolders, 1), 0);
        // Also when it wasn't looking yet, but reading the compared folders.
        let mut subfolders = self::subfolders();
        subfolders.read_again();
        subfolders.stop();
        assert!(subfolders.news && subfolders.found.is_empty());
        subfolders.news = false;
        subfolders.stop();
        assert!(!subfolders.news, "nothing is left to change");
    }

    /// The user copies something, and renames something else while the copies
    /// are being looked at.
    #[test]
    fn an_interrupted_job_leaves_the_rest_to_the_next_one() {
        let mut subfolders = subfolders();
        subfolders.changed[0] = change(&["/Mac/Maps", "/Mac/Videos"]);
        assert!(subfolders.prepare());
        assert_eq!(fresh(&subfolders), [false, false, true]);
        let mut subfolders = reading(subfolders, &["Maps"]);
        subfolders.changed[0].add(change(&["/Mac/Videos/Raw"]));
        subfolders.interrupt();
        // The next job may find nothing new: this has to be shown anyway.
        assert!(subfolders.news);
        assert!(subfolders.prepare());
        assert_eq!(fresh(&subfolders), [true, false, false]);
    }

    /// It may have read the folder before that.
    #[test]
    fn what_changes_during_a_job_is_read_once_more() {
        let mut subfolders = reading(subfolders(), &["Maps"]);
        subfolders.changed[0].add(change(&["/Mac/Maps"]));
        subfolders.finish();
        assert!(subfolders.news && subfolders.prepare());
        assert_eq!(fresh(&subfolders), [false, true, true]);
    }

    #[test]
    fn after_stop_only_what_changes_is_read() {
        let mut subfolders = subfolders();
        subfolders.stop();
        assert!(!subfolders.prepare());
        subfolders.changed[0] = change(&["/Mac/Maps", "/Mac/Nobody was here"]);
        assert!(subfolders.prepare());
        // Too much changed to say what: nobody reads all of it again.
        subfolders.changed[0].everything = true;
        subfolders.stop();
        assert_eq!(known_at_all(&subfolders, 0), 0);
        assert_eq!(known_at_all(&subfolders, 1), 3);
    }

    /// After Stop nobody reads the new one, but the rows must not go on with
    /// the old one.
    #[test]
    fn a_replaced_folder_is_forgotten_with_what_was_in_it() {
        let mut subfolders = subfolders();
        subfolders.stopped = true;
        subfolders.changed[1].replaced = set(&["/Backup/Videos", "/Backup/a.txt"]);
        assert!(!subfolders.prepare());
        assert!(subfolders.news);
        assert_eq!(known_at_all(&subfolders, 1), 1);
        assert_eq!(known_at_all(&subfolders, 0), 3);
    }

    /// Moving a file to the other side concerns both, and a tag leaves the
    /// folder that has it what it is.
    #[test]
    fn what_notfinder_changed_itself() {
        let touched = Touched {
            replaced: vec!["/Mac/Videos/a.mov".into(), "/Backup/Videos/a.mov".into()],
            edited: vec!["/Mac/Maps".into(), "/Elsewhere/b".into()],
        };
        let mac = touched.below(Path::new("/Mac"));
        assert_eq!(mac.folders, set(&["/Mac", "/Mac/Videos"]));
        assert_eq!(mac.replaced, set(&["/Mac/Videos/a.mov"]));
        let backup = touched.below(Path::new("/Backup"));
        assert_eq!(backup.folders, set(&["/Backup/Videos"]));
        assert_eq!(touched.below(Path::new("/Other")), TreeChange::default());
    }

    /// A build that runs in a folder on one side only isn't followed.
    #[test]
    fn changes_elsewhere_are_ignored() {
        let subfolders = subfolders();
        assert!(subfolders.concerns(0, &change(&["/Mac/Videos"])));
        assert!(!subfolders.concerns(1, &change(&["/Mac/Videos"])));
        assert!(!subfolders.concerns(0, &change(&["/Mac/New/deep"])));
        let everything = TreeChange {
            everything: true,
            ..Default::default()
        };
        assert!(subfolders.concerns(0, &everything));
    }
}
