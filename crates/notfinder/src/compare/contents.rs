//! Comparing by contents (spec 44 "By contents"): once the folders were
//! read, the files of the same size are read, too, off the main thread. What
//! is found is shown in steps. It starts only when the user asks for it: on
//! a slow drive it can take hours.

use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::Context;
use nf_core::compare::{check_contents, Checking, Contents};
use nf_core::watch::TreeChange;

use super::reading::{SHOW_AFTER, STALLED_AFTER};
use super::{Comparison, Role};

/// The time between two steps, at least.
const STEP: Duration = Duration::from_secs(1);

/// What the comparison knows about the contents of the files.
#[derive(Default)]
pub(super) struct Checks {
    /// The user chose to compare by contents.
    on: bool,
    known: Arc<Contents>,
    job: Option<Job>,
    /// There is something new to read after the job.
    due: bool,
    /// The user stopped it: nothing is read until Continue.
    stopped: bool,
    /// What changed and wasn't looked at yet. What was read there may not
    /// count any more.
    changed: TreeChange,
    /// Someone is looking at what changed.
    looking: bool,
    /// The version of `known` that the rows on screen show. `None`: they go
    /// by date and size.
    shown: Option<u64>,
}

/// Files being read.
struct Job {
    id: u64,
    checking: Arc<Checking>,
    /// The sides changed places since it started.
    swapped: bool,
    started: Instant,
    /// The bytes read on each side when someone looked last, and since when.
    seen: [u64; 2],
    seen_at: [Instant; 2],
    shown_at: Instant,
}

impl Drop for Job {
    fn drop(&mut self) {
        self.checking.stop();
    }
}

impl Job {
    /// The bytes read and all there are, on the side that is `side` now.
    fn bytes(&self, side: usize) -> (u64, u64) {
        self.checking.progress(side ^ usize::from(self.swapped))
    }
}

/// What the column between the lists says while files are read.
pub(super) struct ContentsProgress {
    pub read: u64,
    pub total: u64,
    /// The side that brings nothing new.
    pub waiting_for: Option<usize>,
}

impl Checks {
    /// What the next rows go by. They will show everything known by now.
    pub fn for_rows(&mut self) -> Option<Arc<Contents>> {
        self.shown = self.on.then(|| self.known.version());
        self.on.then(|| self.known.clone())
    }

    /// Whether the rows on screen go by contents.
    pub fn rows_by_contents(&self) -> bool {
        self.shown.is_some()
    }

    fn has_news(&self) -> bool {
        self.shown != self.on.then(|| self.known.version())
    }

    pub fn is_running(&self) -> bool {
        self.job.is_some()
    }

    /// The user stopped it before everything was read.
    pub fn is_stopped(&self) -> bool {
        self.on && self.stopped && self.job.is_none()
    }

    /// `None` while there is nothing to say: it won't take long.
    pub fn progress(&self) -> Option<ContentsProgress> {
        let job = self.job.as_ref()?;
        if job.started.elapsed() < SHOW_AFTER {
            return None;
        }
        let sides = [0, 1].map(|side| job.bytes(side));
        let stalled = |&side: &usize| {
            let (read, total) = sides[side];
            read < total && job.seen_at[side].elapsed() >= STALLED_AFTER
        };
        Some(ContentsProgress {
            read: sides[0].0 + sides[1].0,
            total: sides[0].1 + sides[1].1,
            waiting_for: [0, 1].into_iter().find(stalled),
        })
    }

    /// Stop reading. `busy`: something was still to be read, perhaps the
    /// folders first.
    pub fn stop(&mut self, busy: bool) {
        self.stopped |= self.on && busy;
        (self.job, self.due) = (None, false);
    }

    /// Read on where Stop ended it.
    pub fn go_on(&mut self) {
        self.stopped = false;
    }

    /// Go on after Stop, and read again what couldn't be read.
    pub fn try_again(&mut self) {
        self.stopped = false;
        self.known.forget_unreadable();
    }

    /// Everything has to be read again.
    pub fn read_again(&mut self) {
        (self.job, self.stopped) = (None, false);
        // A new one: the job before may still bring something.
        self.known = Arc::default();
        self.changed = TreeChange::default();
        // The rows show what was known before.
        self.shown = self.shown.map(|_| u64::MAX);
    }

    /// Nobody waits for the results any more. Later they count only for files
    /// that didn't change.
    pub fn pause(&mut self) {
        (self.job, self.due, self.stopped) = (None, false, false);
        self.changed.everything = true;
    }

    pub fn swap(&mut self) {
        if let Some(job) = &mut self.job {
            job.swapped = !job.swapped;
            job.seen.swap(0, 1);
            job.seen_at.swap(0, 1);
        }
    }
}

impl Comparison {
    pub fn by_contents(&self) -> bool {
        self.contents.on
    }

    /// Compare files by their contents, or by date and size. The next
    /// comparison starts with date and size again.
    pub fn compare_by(&mut self, contents: bool, cx: &mut Context<Self>) {
        if contents == self.contents.on {
            return;
        }
        self.contents.stop(false);
        (self.contents.on, self.contents.stopped) = (contents, false);
        self.check_contents(cx);
        // Files that are quickly read appear with their result.
        if self.contents.job.is_none() {
            self.lay_out_again(cx);
        }
        cx.notify();
    }

    /// Read the files that have to be compared and that nobody has read yet.
    /// First come the folders they are in.
    pub(super) fn check_contents(&mut self, cx: &mut Context<Self>) {
        if !self.contents.on || self.contents.stopped || self.paused {
            return;
        }
        if self.is_reading() {
            self.contents.due = true;
            return;
        }
        let [Some(left), Some(right)] = [0, 1].map(|ix| self.sides[ix].read.clone()) else {
            return;
        };
        self.last_job += 1;
        let (id, now) = (self.last_job, Instant::now());
        let checking = Arc::<Checking>::default();
        let task = {
            let (known, checking) = (self.contents.known.clone(), checking.clone());
            let inside = self.subfolders.found.clone();
            cx.background_executor()
                .spawn(async move { check_contents([&*left, &*right], &inside, &known, &checking) })
        };
        self.contents.due = false;
        self.contents.job = Some(Job {
            id,
            checking,
            swapped: false,
            started: now,
            seen: [0; 2],
            seen_at: [now; 2],
            shown_at: now,
        });
        cx.spawn(async move |this, cx| {
            task.await;
            this.update(cx, |this, cx| {
                let job = this.contents.job.as_ref();
                if job.is_some_and(|job| job.id == id) {
                    this.finish_contents(cx);
                }
            })
            .ok();
        })
        .detach();
        self.tick(cx);
    }

    fn finish_contents(&mut self, cx: &mut Context<Self>) {
        self.contents.job = None;
        if std::mem::take(&mut self.contents.due) {
            self.check_contents(cx);
        }
        self.show_contents(cx);
        cx.notify();
    }

    /// Bring the rows up to date with what was read.
    fn show_contents(&mut self, cx: &mut Context<Self>) {
        if self.contents.has_news() {
            self.subfolders.news = true;
            self.show_news(cx);
        }
    }

    /// Called a few times a second while something is read: note the
    /// progress, and show what was found every now and then.
    pub(super) fn follow_contents(&mut self, now: Instant, cx: &mut Context<Self>) {
        let by_contents = self.contents.rows_by_contents();
        let Some(job) = &mut self.contents.job else {
            return;
        };
        for side in 0..2 {
            let (read, _) = job.bytes(side);
            if read != job.seen[side] {
                (job.seen[side], job.seen_at[side]) = (read, now);
            }
        }
        let is_time = match by_contents {
            false => job.started.elapsed() >= SHOW_AFTER,
            true => now - job.shown_at >= STEP.max(self.arrange_cost * 4),
        };
        if is_time {
            job.shown_at = now;
            self.show_contents(cx);
        }
    }

    /// Something changed in the compared folders. What was read of the files
    /// there counts only for those that are still the same: one can have
    /// other contents although its size and date are the old ones.
    pub(super) fn note_contents_changed(&mut self, change: TreeChange, cx: &mut Context<Self>) {
        if !self.contents.known.is_empty() {
            self.contents.changed.add(change);
            self.look_at_changes(cx);
        }
    }

    /// Also called when the comparison goes on after a pause.
    pub(super) fn look_at_changes(&mut self, cx: &mut Context<Self>) {
        let checks = &mut self.contents;
        if checks.looking || self.paused || checks.changed == TreeChange::default() {
            return;
        }
        checks.looking = true;
        let (known, change) = (checks.known.clone(), std::mem::take(&mut checks.changed));
        let task = cx
            .background_executor()
            .spawn(async move { known.forget_changed(&change) });
        cx.spawn(async move |this, cx| {
            task.await;
            this.update(cx, |this, cx| {
                this.contents.looking = false;
                this.look_at_changes(cx);
                if this.contents.has_news() && !this.paused {
                    this.check_contents(cx);
                    this.show_contents(cx);
                }
            })
            .ok();
        })
        .detach();
    }

    /// The name of the drive or folder of a side, for "Waiting for Backup".
    pub(super) fn place_name(&self, side: usize) -> String {
        let role = [Role::Master, Role::Copy][side];
        match &self.side(role).drive {
            Some(Some(drive)) => drive.clone(),
            _ => nf_core::entry::display_name(self.folder(role)),
        }
    }
}
