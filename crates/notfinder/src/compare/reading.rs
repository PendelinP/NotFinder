//! Reading the two folders (spec 44 "Reading"): off the main thread, with
//! the number of items read so far, and with a way out when a drive doesn't
//! answer.

use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::Context;
use nf_core::compare::{Reading, Side, Unfinished};

use super::{Comparison, ComparisonEvent, OneSide, STOP_WAIT};

/// Quick comparisons show no progress.
pub(super) const SHOW_AFTER: Duration = Duration::from_millis(300);
/// A drive that brings nothing new for this long is waited for.
pub(super) const STALLED_AFTER: Duration = Duration::from_secs(3);
const TICK: Duration = Duration::from_millis(150);
/// How often to look whether the folders are still there.
pub(super) const LOOK: Duration = Duration::from_millis(1500);

/// A folder being read.
pub(super) struct Job {
    id: u64,
    reading: Arc<Reading>,
    started: Instant,
    /// The progress seen last, and since when.
    seen: (usize, usize),
    seen_at: Instant,
    pub(super) stopped: bool,
}

impl Drop for Job {
    /// Nobody waits for it any more.
    fn drop(&mut self) {
        self.reading.stop();
    }
}

/// What the column between the lists says while the folders are read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Progress {
    /// Items found and items read so far, in both folders.
    pub found: usize,
    pub read: usize,
    /// The files themselves are read, to compare them by contents: the
    /// bytes read so far, and all there are.
    pub bytes: Option<(u64, u64)>,
    /// The name of a drive or folder that brings nothing new.
    pub waiting_for: Option<String>,
}

impl Comparison {
    /// Read the folder of side `ix`, once more if it is being read.
    pub(super) fn read(&mut self, ix: usize, cx: &mut Context<Self>) {
        let side = &mut self.sides[ix];
        if side.job.is_some() {
            side.again = true;
            return;
        }
        let reading = Arc::new(Reading::default());
        let task = {
            let (folder, reading) = (side.folder.clone(), reading.clone());
            cx.background_executor()
                .spawn(async move { Side::read(&folder, &reading) })
        };
        self.last_job += 1;
        let (id, now) = (self.last_job, Instant::now());
        side.job = Some(Job {
            id,
            reading,
            started: now,
            seen: (0, 0),
            seen_at: now,
            stopped: false,
        });
        cx.spawn(async move |this, cx| {
            let read = task.await;
            this.update(cx, |this, cx| {
                // Swap Sides may have moved it, and Stop given up on it.
                let is_it = |side: &OneSide| side.job.as_ref().is_some_and(|job| job.id == id);
                if let Some(ix) = this.sides.iter().position(is_it) {
                    this.finish_read(ix, read, cx);
                }
            })
            .ok();
        })
        .detach();
        self.tick(cx);
    }

    fn finish_read(&mut self, ix: usize, read: Side, cx: &mut Context<Self>) {
        // Looking into the folders is part of the same work.
        let told = self.progress().is_some();
        let side = &mut self.sides[ix];
        log::debug!(
            "compared folder: {} items, unfinished: {:?}",
            read.entries.len(),
            read.unfinished
        );
        side.job = None;
        if let Some(before) = &side.read {
            self.subfolders.follow(ix, before, &read);
        }
        side.read = Some(Arc::new(read));
        if std::mem::take(&mut side.again) {
            self.read(ix, cx);
        }
        if let [Some(master), Some(copy)] = [0, 1].map(|ix| self.sides[ix].read.as_ref()) {
            if master.is_same_folder(copy) {
                cx.emit(ComparisonEvent::SameFolder);
                return;
            }
        }
        self.check_found();
        self.look_inside(told, cx);
        self.check_contents(cx);
        // With one of them still being read again, its last state stays. The
        // first time, folders that are quickly looked into appear with their
        // result (`follow_look`).
        if self.shown.is_some() || self.subfolders.job.is_none() {
            self.lay_out_again(cx);
        }
        cx.notify();
    }

    /// Update the progress while something is read.
    pub(super) fn tick(&mut self, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.ticking, true) {
            return;
        }
        cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(TICK).await;
            let more = this.update(cx, |this, cx| {
                let now = Instant::now();
                for job in this.sides.iter_mut().filter_map(|side| side.job.as_mut()) {
                    let progress = job.reading.progress();
                    if progress != job.seen {
                        (job.seen, job.seen_at) = (progress, now);
                    }
                }
                this.follow_look(now, cx);
                this.follow_contents(now, cx);
                cx.notify();
                this.ticking = this.is_reading();
                this.ticking
            });
            if !more.unwrap_or(false) {
                break;
            }
        })
        .detach();
    }

    pub(super) fn is_reading(&self) -> bool {
        self.subfolders.job.is_some()
            || self.contents.is_running()
            || self.sides.iter().any(|side| side.job.is_some())
    }

    /// `None` while there is nothing to say: everything was read, or it
    /// won't take long.
    pub(super) fn progress(&self) -> Option<Progress> {
        self.folder_progress().or_else(|| {
            let files = self.contents.progress()?;
            Some(Progress {
                found: 0,
                read: 0,
                bytes: Some((files.read, files.total)),
                waiting_for: files.waiting_for.map(|side| self.place_name(side)),
            })
        })
    }

    fn folder_progress(&self) -> Option<Progress> {
        let jobs = || self.sides.iter().filter_map(|s| Some((s, s.job.as_ref()?)));
        let inside = self.subfolders.job.as_ref();
        let mut started = jobs().map(|(_, job)| job.started);
        let mut started = started.by_ref().chain(inside.map(|job| job.started));
        started.find(|started| started.elapsed() >= SHOW_AFTER)?;
        let is_stalled = |seen_at: Instant| seen_at.elapsed() >= STALLED_AFTER;
        let stalled = jobs().find(|(_, job)| is_stalled(job.seen_at));
        let stalled = stalled.map(|(side, _)| side).or_else(|| {
            let job = inside.filter(|job| is_stalled(job.seen_at))?;
            Some(&self.sides[job.waits_for()])
        });
        let position =
            |side: &OneSide| usize::from(!std::ptr::eq(side, self.side(super::Role::Master)));
        let seen = |side: &OneSide| match (&side.job, &side.read) {
            (Some(job), _) => job.seen,
            (None, Some(read)) => (read.entries.len(), read.entries.len()),
            (None, None) => (0, 0),
        };
        let [master, copy] = [0, 1].map(|ix| seen(&self.sides[ix]));
        let inside = inside.map_or((0, 0), |job| job.progress());
        Some(Progress {
            found: master.0 + copy.0 + inside.0,
            read: master.1 + copy.1 + inside.1,
            bytes: None,
            waiting_for: stalled.map(|side| self.place_name(position(side))),
        })
    }

    /// Stop reading. What was read is compared, the rest is unknown.
    pub(super) fn stop(&mut self, cx: &mut Context<Self>) {
        self.contents.stop(self.is_reading());
        for side in &mut self.sides {
            side.again = false;
            if let Some(job) = &mut side.job {
                job.stopped = true;
                job.reading.stop();
            }
        }
        self.stop_looking(cx);
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(STOP_WAIT).await;
            this.update(cx, |this, cx| this.give_up(cx)).ok();
        })
        .detach();
        cx.notify();
    }

    /// Go on without the drives that didn't react to Stop.
    fn give_up(&mut self, cx: &mut Context<Self>) {
        let given_up = [0, 1].map(|ix| {
            let side = &mut self.sides[ix];
            let gave_up = side.job.as_ref().is_some_and(|job| job.stopped);
            if gave_up {
                side.job = None;
                side.read = Some(Arc::new(Side::unread(Unfinished::Stopped)));
            }
            gave_up
        });
        if given_up == [false; 2] {
            return;
        }
        self.lay_out_again(cx);
        for ix in 0..2 {
            // Asked for since Stop.
            if given_up[ix] && std::mem::take(&mut self.sides[ix].again) {
                self.read(ix, cx);
            }
        }
        cx.notify();
    }

    /// Read what couldn't be read, or wasn't because of Stop, also in the
    /// folders inside. An item can be unreadable in a folder that was read to
    /// its end: then both.
    pub(super) fn try_again(&mut self, cx: &mut Context<Self>) {
        self.dismiss_error(cx);
        let unfinished = |side: &OneSide| {
            let read = side.read.as_ref();
            read.is_none_or(|read| read.unfinished.is_some())
        };
        let which: Vec<usize> = (0..2).filter(|&ix| unfinished(&self.sides[ix])).collect();
        self.subfolders.try_again();
        self.contents.try_again();
        for ix in if which.is_empty() { vec![0, 1] } else { which } {
            self.read(ix, cx);
        }
        cx.notify();
    }

    /// Read a folder again when its drive goes away or comes back: macOS
    /// doesn't report that as a change of the folder. Until then the old
    /// result would stay. Runs as long as the comparison.
    pub(super) fn watch_drives(&mut self, cx: &mut Context<Self>) {
        for side in &self.sides {
            let listing = side.listing.clone();
            cx.spawn(async move |this, cx| loop {
                cx.background_executor().timer(LOOK).await;
                // Swap Sides may have moved it.
                let position = |this: &Self| this.sides.iter().position(|s| s.listing == listing);
                let look = this.update(cx, |this, _| {
                    let side = &this.sides[position(this)?];
                    let idle = !this.paused && side.job.is_none() && !side.is_stopped();
                    let read = side.read.clone().filter(|_| idle)?;
                    Some((side.folder.clone(), read))
                });
                let Ok(look) = look else { break };
                let Some((folder, read)) = look else { continue };
                // A drive that doesn't answer holds up only this.
                let changed = cx
                    .background_executor()
                    .spawn({
                        let read = read.clone();
                        async move { read.drive_changed(&folder) }
                    })
                    .await;
                if !changed {
                    continue;
                }
                this.update(cx, |this, cx| {
                    let Some(ix) = position(this) else { return };
                    let side = &this.sides[ix];
                    let same = side.read.as_ref().is_some_and(|r| Arc::ptr_eq(r, &read));
                    if same && !this.paused && side.job.is_none() {
                        this.read(ix, cx);
                    }
                })
                .ok();
            })
            .detach();
        }
    }

    /// Find out where the folders are: "on this Mac", "on Backup".
    pub(super) fn find_drives(&mut self, cx: &mut Context<Self>) {
        for side in &self.sides {
            let (folder, listing) = (side.folder.clone(), side.listing.clone());
            let ask = cx
                .background_executor()
                .spawn(async move { nf_core::volumes::drive_name(&folder) });
            cx.spawn(async move |this, cx| {
                let drive = ask.await;
                this.update(cx, |this, cx| {
                    let mut sides = this.sides.iter_mut();
                    if let Some(side) = sides.find(|side| side.listing == listing) {
                        side.drive = Some(drive);
                        cx.notify();
                    }
                })
                .ok();
            })
            .detach();
        }
    }
}
