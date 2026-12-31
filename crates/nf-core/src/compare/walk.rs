//! Reading the folders that are on both sides, and those in them.
//!
//! Both sides of a folder are read at the same time, on threads of their
//! own, and several folders at once: over a network most of the time is
//! spent waiting. Each folder is passed on as soon as it was read, so that a
//! slow drive shows results long before the end.

use std::collections::HashSet;
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

use rayon::ThreadPool;

use super::inside::{is_folder_pair, Inside};
use super::pairs::{match_items, Options};
use super::side::{threads, Reading, Side, THREADS};
use crate::listing::MAX_ENTRIES;

/// How often waiting threads look whether they should stop.
const LOOK: Duration = Duration::from_millis(100);

/// Two folders that belong together.
#[derive(Clone, Debug)]
pub struct FolderPair {
    /// Left and right.
    pub paths: [Arc<Path>; 2],
    /// What was read of them already. `None`: read it.
    pub read: [Option<Arc<Side>>; 2],
}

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
    /// Folders in it aren't read again, but those inside them can be missing:
    /// it may have been stopped halfway. Empty: read everything.
    pub known: &'a Inside,
    /// Go on with the folders inside.
    pub deeper: bool,
    /// The progress of both sides, and the way to stop.
    pub reading: &'a [Reading; 2],
}

/// Read `folders` and what is in them, and pass each on to `found`, from
/// any thread, a folder before those inside it. Ends early when one of the
/// sides is stopped, or has more items than a list can show: what isn't
/// found then stays "not checked".
///
/// Blocking: call it off the UI thread.
pub fn look_inside(folders: Vec<FolderPair>, how: Looking, found: &(dyn Fn(Found) + Sync)) {
    look_up_to(MAX_ENTRIES, folders, how, found);
}

fn look_up_to(
    limit: usize,
    folders: Vec<FolderPair>,
    how: Looking,
    found: &(dyn Fn(Found) + Sync),
) {
    let walk = Walk {
        how,
        limit,
        found,
        given: folders
            .iter()
            .map(|folders| folders.paths.clone())
            .collect(),
        known_items: Default::default(),
        threads: [threads(), threads()],
        queue: Mutex::new(Queue {
            open: folders.len(),
            waiting: folders.into_iter().rev().collect(),
        }),
        more: Condvar::new(),
    };
    std::thread::scope(|scope| {
        for _ in 0..THREADS {
            scope.spawn(|| walk.work());
        }
    });
}

struct Walk<'a> {
    how: Looking<'a>,
    /// The most items of one side.
    limit: usize,
    found: &'a (dyn Fn(Found) + Sync),
    /// The folders to begin with: one can be inside another one.
    given: HashSet<[Arc<Path>; 2]>,
    /// The items on each side that didn't have to be read.
    known_items: [AtomicUsize; 2],
    threads: [Option<ThreadPool>; 2],
    queue: Mutex<Queue>,
    more: Condvar,
}

struct Queue {
    /// The next one is the last: the results come from top to bottom.
    waiting: Vec<FolderPair>,
    /// How many wait or are being read.
    open: usize,
}

impl Walk<'_> {
    fn work(&self) {
        while let Some(folders) = self.next() {
            let inside = self.look_into(&folders);
            let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
            queue.open = queue.open + inside.len() - 1;
            queue.waiting.extend(inside.into_iter().rev());
            self.more.notify_all();
        }
    }

    /// `None`: there is nothing left to do.
    fn next(&self) -> Option<FolderPair> {
        let mut queue = self.queue.lock().unwrap_or_else(PoisonError::into_inner);
        loop {
            if queue.open == 0 || self.is_over() {
                return None;
            }
            if let Some(folders) = queue.waiting.pop() {
                return Some(folders);
            }
            let waited = self.more.wait_timeout(queue, LOOK);
            queue = waited.unwrap_or_else(PoisonError::into_inner).0;
        }
    }

    fn is_over(&self) -> bool {
        let mut sides = self.how.reading.iter().zip(&self.known_items);
        sides.any(|(reading, known)| {
            let items = reading.progress().0 + known.load(Ordering::Relaxed);
            reading.is_stopped() || items > self.limit
        })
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
        match self.how.deeper {
            true => self.inside(&sides),
            false => Vec::new(),
        }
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
            let right = scope.spawn(|| read(1));
            let left = read(0);
            match right.join() {
                Ok(right) => [left, right],
                Err(panic) => std::panic::resume_unwind(panic),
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
                Some(paths.map(|path| Arc::from(path.as_path())))
            })
            .filter(|paths| !self.given.contains(paths))
            .map(|paths| self.pair(paths))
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
        let read = [0, 1].map(|side| {
            let (path, other) = (&paths[side], &paths[1 - side]);
            let is_pair = known.counterpart(side, path) == Some(other);
            known.get(side, path).filter(|_| is_pair).cloned()
        });
        FolderPair { paths, read }
    }
}

#[cfg(test)]
#[path = "walk_tests.rs"]
mod tests;
