//! Reading the folders that are on both sides, and those in them.
//!
//! Both sides of a folder are read at the same time, on threads of their
//! own, and several folders at once: over a network most of the time is
//! spent waiting. Each folder is passed on as soon as it was read, so that a
//! slow drive shows results long before the end.

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use rayon::ThreadPool;

use super::inside::{is_folder_pair, Inside};
use super::pairs::{match_items, Options};
use super::side::{threads, Reading, Side, THREADS};
use crate::listing::MAX_ENTRIES;

/// How often waiting threads look whether they should stop.
const LOOK: Duration = Duration::from_millis(100);

/// One folder that was read.
#[derive(Clone, Debug)]
pub struct Found {
    /// 0 is left, 1 is right.
    pub side: usize,
    pub folder: Arc<Path>,
    /// The folder it belongs to on the other side.
    pub other: Arc<Path>,
    pub read: Arc<Side>,
}

/// How to look into folders.
#[derive(Clone, Copy)]
pub struct Looking<'a> {
    /// What was read before. Its fresh folders aren't read again, but those
    /// inside them can be missing: it may have been stopped halfway. Stale
    /// ones come first, whatever the limit.
    pub known: &'a Inside,
    /// Also read the folders that nobody has looked into.
    pub new: bool,
    /// The progress of both sides, and the way to stop.
    pub reading: &'a [Reading; 2],
}

/// Read what is missing in and below `top`, the two compared folders, and
/// pass each folder on to `found`, from any thread, one before those inside
/// it. Ends early when one of the sides is stopped, or has more items than a
/// list can show: what isn't found then stays "not checked".
///
/// Blocking: call it off the UI thread.
pub fn look_inside(top: [Arc<Side>; 2], how: Looking, found: &(dyn Fn(Found) + Sync)) {
    look_up_to(MAX_ENTRIES, top, how, found);
}

fn look_up_to(limit: usize, top: [Arc<Side>; 2], how: Looking, found: &(dyn Fn(Found) + Sync)) {
    let walk = Walk {
        how,
        limit,
        found,
        known_items: Default::default(),
        threads: [threads(), threads()],
        queue: Mutex::default(),
        more: Condvar::new(),
    };
    walk.count_known(&top);
    walk.add(walk.inside(&top));
    std::thread::scope(|scope| {
        for _ in 1..THREADS {
            // With fewer threads it only takes longer.
            let _ = std::thread::Builder::new().spawn_scoped(scope, || walk.work());
        }
        walk.work();
    });
}

/// Two folders that belong together.
struct FolderPair {
    /// Left and right.
    paths: [Arc<Path>; 2],
    /// What was read of them already. `None`: read it.
    read: [Option<Arc<Side>>; 2],
    /// Nobody has looked into them yet.
    is_new: bool,
}

struct Walk<'a> {
    how: Looking<'a>,
    /// The most items of one side.
    limit: usize,
    found: &'a (dyn Fn(Found) + Sync),
    /// The items on each side that didn't have to be read.
    known_items: [AtomicUsize; 2],
    threads: [Option<ThreadPool>; 2],
    queue: Mutex<Queue>,
    more: Condvar,
}

/// What is left to do. The next one is always the last: the results come from
/// top to bottom.
#[derive(Default)]
struct Queue {
    /// Folders that someone has looked into before.
    known: Vec<FolderPair>,
    new: Vec<FolderPair>,
    /// How many of both kinds wait or are being read.
    open: usize,
    /// A thread broke off, so `open` never becomes 0.
    broken: bool,
}

impl Walk<'_> {
    fn work(&self) {
        let _guard = EndOnPanic(self);
        while let Some(folders) = self.next() {
            let inside = self.look_into(&folders);
            self.add(inside);
            self.queue().open -= 1;
            self.more.notify_all();
        }
    }

    fn queue(&self) -> MutexGuard<'_, Queue> {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn add(&self, folders: Vec<FolderPair>) {
        let mut queue = self.queue();
        for folders in folders.into_iter().rev() {
            if folders.is_new && !self.how.new {
                continue;
            }
            queue.open += 1;
            match folders.is_new {
                true => queue.new.push(folders),
                false => queue.known.push(folders),
            }
        }
    }

    /// `None`: there is nothing left to do.
    fn next(&self) -> Option<FolderPair> {
        let mut queue = self.queue();
        loop {
            if queue.broken || self.how.reading.iter().any(Reading::is_stopped) {
                return None;
            }
            if let Some(folders) = queue.known.pop() {
                return Some(folders);
            }
            if !queue.new.is_empty() && self.is_full() {
                queue.open -= queue.new.len();
                queue.new.clear();
                self.more.notify_all();
            }
            if let Some(folders) = queue.new.pop() {
                return Some(folders);
            }
            if queue.open == 0 {
                return None;
            }
            let waited = self.more.wait_timeout(queue, LOOK);
            queue = waited.unwrap_or_else(PoisonError::into_inner).0;
        }
    }

    /// One side has more items than a list can show.
    fn is_full(&self) -> bool {
        let mut sides = self.how.reading.iter().zip(&self.known_items);
        sides.any(|(reading, known)| {
            reading.progress().0 + known.load(Ordering::Relaxed) > self.limit
        })
    }

    fn count_known(&self, sides: &[Arc<Side>; 2]) {
        for (items, side) in self.known_items.iter().zip(sides) {
            items.fetch_add(side.entries.len(), Ordering::Relaxed);
        }
    }

    /// Read one folder on both sides, and return the folders inside to go on
    /// with.
    fn look_into(&self, folders: &FolderPair) -> Vec<FolderPair> {
        let sides = self.read_both(folders);
        if self.how.reading.iter().any(Reading::is_stopped) {
            // It may lack something.
            return Vec::new();
        }
        for side in 0..2 {
            if folders.read[side].is_some() {
                let items = sides[side].entries.len();
                self.known_items[side].fetch_add(items, Ordering::Relaxed);
                continue;
            }
            (self.found)(Found {
                side,
                folder: folders.paths[side].clone(),
                other: folders.paths[1 - side].clone(),
                read: sides[side].clone(),
            });
        }
        self.inside(&sides)
    }

    fn read_both(&self, folders: &FolderPair) -> [Arc<Side>; 2] {
        let read = |side: usize| match &folders.read[side] {
            Some(known) => known.clone(),
            None => {
                let (path, reading) = (&folders.paths[side], &self.how.reading[side]);
                Arc::new(match &self.threads[side] {
                    Some(threads) => threads.install(|| Side::read_here(path, reading)),
                    None => Side::read_here(path, reading),
                })
            }
        };
        if folders.read.iter().any(Option::is_some) {
            return [read(0), read(1)];
        }
        std::thread::scope(|scope| {
            let right = std::thread::Builder::new().spawn_scoped(scope, || read(1));
            let left = read(0);
            match right.map(|right| right.join()) {
                Ok(Ok(right)) => [left, right],
                Ok(Err(panic)) => std::panic::resume_unwind(panic),
                // There can't be another thread.
                Err(_) => [left, read(1)],
            }
        })
    }

    /// The folders on both sides in these two, in the order of their names.
    fn inside(&self, sides: &[Arc<Side>; 2]) -> Vec<FolderPair> {
        let [left, right] = sides;
        let mut folders: Vec<FolderPair> = match_items(left, right, &Options::default())
            .iter()
            .filter(|pair| is_folder_pair(pair, left, right))
            .filter_map(|pair| {
                let paths = [
                    &left.entries[pair.left?].path,
                    &right.entries[pair.right?].path,
                ];
                Some(self.pair(paths.map(|path| Arc::from(path.as_path()))))
            })
            .collect();
        folders.sort_by(|a, b| {
            let [a, b] = [a, b].map(|folders| folders.paths[0].to_string_lossy());
            crate::natural::natural_cmp(&a, &b)
        });
        folders
    }

    /// With what was read of them as each other's counterpart.
    fn pair(&self, paths: [Arc<Path>; 2]) -> FolderPair {
        let known = self.how.known;
        let is_pair = [0, 1].map(|side| {
            let (path, other) = (&paths[side], &paths[1 - side]);
            known.counterpart(side, path) == Some(other)
        });
        let read = |side: usize| known.fresh(side, &paths[side]).filter(|_| is_pair[side]);
        FolderPair {
            read: [0, 1].map(|side| read(side).cloned()),
            is_new: is_pair != [true, true],
            paths,
        }
    }
}

/// The other threads would wait forever for one that broke off.
struct EndOnPanic<'a>(&'a Walk<'a>);

impl Drop for EndOnPanic<'_> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            self.0.queue().broken = true;
            self.0.more.notify_all();
        }
    }
}

#[cfg(test)]
#[path = "walk_tests.rs"]
mod tests;
