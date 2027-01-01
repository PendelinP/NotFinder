//! Comparing files by what is in them, whatever their dates say.
//!
//! Every file that has a counterpart of the same size is read once, and its
//! SHA-256 kept in [`Contents`]. Files without one of that size are never
//! read. What is known of a file counts only as long as the file is the one
//! that was read: with its size and date, and after a change in its folder
//! also with its inode and the time of its last change
//! ([`Contents::forget_changed`]).
//!
//! Files that are only in the cloud aren't downloaded for it.

use std::collections::{HashMap, HashSet};
use std::fs::{File, Metadata, OpenOptions};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};
use std::time::SystemTime;

use super::inside::{is_folder_pair, Inside};
use super::names::folded;
use super::pairs::{match_items, Options};
use super::side::Side;
use super::status::{CompareBy, Status, DATE_TOLERANCE};
use crate::cloud::SF_DATALESS;
use crate::entry::Entry;
use crate::file_hash::{hash_open, Digest};
use crate::watch::TreeChange;

/// Files of one side that are read at the same time. More would only make
/// the heads of a hard disk jump.
const THREADS: usize = 2;

/// What is known about the contents of files, on both sides. Shared with the
/// threads that read them.
#[derive(Debug, Default)]
pub struct Contents {
    files: RwLock<Files>,
    version: AtomicU64,
}

/// The files of [`Contents`].
#[derive(Debug, Default, PartialEq)]
pub struct Files(HashMap<Arc<Path>, Known>);

/// A file that someone tried to read.
#[derive(Debug, PartialEq)]
struct Known {
    facts: Facts,
    /// `None`: it couldn't be read.
    read: Option<(Digest, Stamp)>,
}

/// What a listing says about a file.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Facts {
    size: u64,
    modified: Option<SystemTime>,
}

/// Tells a file from every other one, and from itself after a change, even
/// if someone gave it back its old date.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Stamp {
    inode: u64,
    size: u64,
    modified: (i64, i64),
    changed: (i64, i64),
}

/// What is known about the contents of two files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Compared {
    Same,
    Different,
    /// One of them couldn't be read.
    Unreadable,
    /// Nobody has read both yet.
    NotYet,
}

impl Contents {
    /// What is known now. Don't hold it across a frame: files that were read
    /// wait for it.
    pub fn files(&self) -> RwLockReadGuard<'_, Files> {
        self.files.read().unwrap_or_else(PoisonError::into_inner)
    }

    fn files_mut(&self) -> RwLockWriteGuard<'_, Files> {
        self.files.write().unwrap_or_else(PoisonError::into_inner)
    }

    /// Another number whenever something changed.
    pub fn version(&self) -> u64 {
        self.version.load(Ordering::Acquire)
    }

    fn changed(&self) {
        self.version.fetch_add(1, Ordering::Release);
    }

    /// Try again to read what couldn't be read.
    pub fn forget_unreadable(&self) {
        self.files_mut().0.retain(|_, file| file.read.is_some());
        self.changed();
    }

    pub fn is_empty(&self) -> bool {
        self.files().0.is_empty()
    }

    /// Forget the files that aren't the ones that were read any more. Only
    /// those that `change` may concern are looked at.
    ///
    /// Blocking: call it off the UI thread. It can be called while other
    /// files are read.
    pub fn forget_changed(&self, change: &TreeChange) {
        let concerned = {
            let files = self.files();
            let may_concern = Concerned::new(change);
            let paths = files.0.keys().filter(|path| may_concern.file(path));
            let stamped = paths.map(|path| (path.clone(), files.0[path].read.map(|(_, s)| s)));
            stamped.collect::<Vec<_>>()
        };
        let is_same = |path: &Path, stamp: Option<Stamp>| {
            stamp.is_some() && std::fs::metadata(path).ok().map(|meta| Stamp::of(&meta)) == stamp
        };
        let gone: Vec<Arc<Path>> = concerned
            .into_iter()
            .filter(|(path, stamp)| !is_same(path, *stamp))
            .map(|(path, _)| path)
            .collect();
        if gone.is_empty() {
            return;
        }
        let mut files = self.files_mut();
        for path in gone {
            files.0.remove(&path);
        }
        drop(files);
        self.changed();
    }
}

/// The files that a change may concern.
struct Concerned<'a> {
    change: &'a TreeChange,
    /// On FAT and exFAT, macOS reports a change with another spelling than
    /// the folder has.
    folders: HashSet<String>,
    replaced: HashSet<String>,
}

impl<'a> Concerned<'a> {
    fn new(change: &'a TreeChange) -> Self {
        let spelled = |paths: &HashSet<PathBuf>| {
            let paths = paths.iter().map(|path| folded(&path.to_string_lossy()));
            paths.collect()
        };
        Concerned {
            change,
            folders: spelled(&change.folders),
            replaced: spelled(&change.replaced),
        }
    }

    fn file(&self, path: &Path) -> bool {
        let is_in = |paths: &HashSet<String>, path: &Path| {
            !paths.is_empty() && paths.contains(&folded(&path.to_string_lossy()))
        };
        self.change.everything
            || path.parent().is_some_and(|f| is_in(&self.folders, f))
            || (!self.replaced.is_empty() && path.ancestors().any(|a| is_in(&self.replaced, a)))
    }
}

impl Files {
    /// What was found out about `entry`, if it is still the file that was
    /// read. Inner `None`: it couldn't be read.
    fn of(&self, entry: &Entry) -> Option<Option<&Digest>> {
        let file = self.0.get(entry.path.as_path())?;
        let digest = file.read.as_ref().map(|(digest, _)| digest);
        (Some(file.facts) == Facts::of(entry)).then_some(digest)
    }

    /// The digest of a file, if it was read.
    pub(super) fn digest(&self, entry: &Entry) -> Option<&Digest> {
        self.of(entry).flatten()
    }

    /// Someone tried to read it and couldn't.
    pub(super) fn is_unreadable(&self, entry: &Entry) -> bool {
        self.of(entry) == Some(None)
    }

    /// Compare two files of the same size.
    pub(super) fn compare(&self, left: &Entry, right: &Entry) -> Compared {
        match (self.of(left), self.of(right)) {
            (Some(None), _) | (_, Some(None)) => Compared::Unreadable,
            (Some(Some(left)), Some(Some(right))) if left == right => Compared::Same,
            (Some(Some(_)), Some(Some(_))) => Compared::Different,
            _ => Compared::NotYet,
        }
    }
}

impl Facts {
    fn of(entry: &Entry) -> Option<Facts> {
        Some(Facts {
            size: entry.size?,
            modified: entry.modified,
        })
    }

    /// Whether `meta` can be the file the listing shows.
    fn fit(&self, meta: &Metadata) -> bool {
        let close = |a: SystemTime, b: SystemTime| {
            let apart = a.duration_since(b).unwrap_or_else(|e| e.duration());
            apart <= DATE_TOLERANCE
        };
        let dates = self.modified.zip(meta.modified().ok());
        meta.len() == self.size && dates.is_none_or(|(a, b)| close(a, b))
    }
}

impl Stamp {
    fn of(meta: &Metadata) -> Stamp {
        Stamp {
            inode: meta.ino(),
            size: meta.len(),
            modified: (meta.mtime(), meta.mtime_nsec()),
            changed: (meta.ctime(), meta.ctime_nsec()),
        }
    }
}

/// How far reading the files has come, and the way to stop it.
#[derive(Debug, Default)]
pub struct Checking {
    stopped: AtomicBool,
    /// Left and right.
    sides: [Amount; 2],
}

/// The bytes of one side.
#[derive(Debug, Default)]
struct Amount {
    read: AtomicU64,
    total: AtomicU64,
}

impl Checking {
    /// Stop. What was read stays known. A drive that doesn't answer keeps its
    /// threads waiting: don't wait for them.
    pub fn stop(&self) {
        self.stopped.store(true, Ordering::Relaxed);
    }

    fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::Relaxed)
    }

    /// The bytes read so far on `side`, and all there are to read.
    pub fn progress(&self, side: usize) -> (u64, u64) {
        let Amount { read, total } = &self.sides[side];
        let total = total.load(Ordering::Relaxed);
        (read.load(Ordering::Relaxed).min(total), total)
    }
}

/// A file that has to be read.
#[derive(Clone, Debug, PartialEq)]
struct ToRead {
    path: Arc<Path>,
    facts: Facts,
}

/// Read the files whose contents have to be compared, and note them in
/// `contents`, from several threads, one by one.
///
/// Blocking: call it off the UI thread.
pub fn check_contents(
    sides: [&Side; 2],
    inside: &Inside,
    contents: &Contents,
    checking: &Checking,
) {
    let files = files_to_read(sides, inside, &contents.files());
    for (amount, files) in checking.sides.iter().zip(&files) {
        let total = files.iter().map(|file| file.facts.size).sum();
        amount.total.store(total, Ordering::Relaxed);
    }
    let next = [AtomicUsize::new(0), AtomicUsize::new(0)];
    let work = |side: usize| loop {
        let position = next[side].fetch_add(1, Ordering::Relaxed);
        let Some(file) = files[side].get(position) else {
            break;
        };
        if checking.is_stopped() {
            break;
        }
        let amount = &checking.sides[side];
        if let Some(known) = read_file(file, checking, amount) {
            contents.files_mut().0.insert(file.path.clone(), known);
            contents.changed();
        }
    };
    std::thread::scope(|scope| {
        for (side, files) in files.iter().enumerate() {
            for _ in 0..THREADS.min(files.len()) {
                let work = &work;
                // With fewer threads it only takes longer.
                let _ = std::thread::Builder::new().spawn_scoped(scope, move || work(side));
            }
        }
        // Whatever no thread could be started for.
        work(0);
        work(1);
    });
}

/// Read one file. `None`: it was stopped, or it isn't the file the listing
/// shows (any more). Then the folder will be read again.
fn read_file(file: &ToRead, checking: &Checking, amount: &Amount) -> Option<Known> {
    let counted = AtomicU64::new(0);
    let count = |n: u64| {
        counted.fetch_add(n, Ordering::Relaxed);
        amount.read.fetch_add(n, Ordering::Relaxed);
    };
    let known = read_whole(file, &checking.stopped, &count);
    // It counts in full, however it went.
    let rest = (file.facts.size).saturating_sub(counted.load(Ordering::Relaxed));
    amount.read.fetch_add(rest, Ordering::Relaxed);
    known
}

fn read_whole(file: &ToRead, stopped: &AtomicBool, count: &dyn Fn(u64)) -> Option<Known> {
    let unreadable = Known {
        facts: file.facts,
        read: None,
    };
    let opened = open(&file.path).and_then(|opened| Ok((opened.metadata()?, opened)));
    let Ok((before, mut opened)) = opened else {
        return Some(unreadable);
    };
    if !before.is_file() || std::os::darwin::fs::MetadataExt::st_flags(&before) & SF_DATALESS != 0 {
        return Some(unreadable);
    }
    if !file.facts.fit(&before) {
        return None;
    }
    let digest = hash_open(&mut opened, before.len(), stopped, count);
    if stopped.load(Ordering::Relaxed) {
        return None;
    }
    let (Some(digest), Ok(after)) = (digest, opened.metadata()) else {
        return Some(unreadable);
    };
    let stamp = Stamp::of(&after);
    // Someone wrote into it meanwhile.
    (stamp == Stamp::of(&before)).then_some(Known {
        read: Some((digest, stamp)),
        ..unreadable
    })
}

/// A link counts as what it leads to. Opening a pipe must not wait for its
/// other end.
fn open(path: &Path) -> std::io::Result<File> {
    OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK)
        .open(path)
}

/// The files of both sides that nobody has read yet, and that have a
/// counterpart of the same size: the one with the same name, or, if that is
/// missing, one that is only on the other side and may be the same file with
/// another name. In the order of their paths, so that the results come from
/// top to bottom, and both files of a pair at about the same time.
fn files_to_read(sides: [&Side; 2], inside: &Inside, known: &Files) -> [Vec<ToRead>; 2] {
    let mut found: Vec<(String, [Option<ToRead>; 2])> = Vec::new();
    let options = Options {
        by: CompareBy::Contents(known),
        ..Default::default()
    };
    collect(sides, inside, &options, known, &mut found);
    found.sort_by(|(a, _), (b, _)| crate::natural::natural_cmp(a, b));
    let mut files = [Vec::new(), Vec::new()];
    for (_, pair) in found {
        for (files, file) in files.iter_mut().zip(pair) {
            files.extend(file);
        }
    }
    files
}

fn collect(
    [left, right]: [&Side; 2],
    inside: &Inside,
    options: &Options,
    known: &Files,
    found: &mut Vec<(String, [Option<ToRead>; 2])>,
) {
    let pairs = match_items(left, right, options);
    let to_read = |entry: &Entry| {
        let facts = Facts::of(entry).filter(|_| known.of(entry).is_none())?;
        let path = Arc::from(entry.path.as_path());
        Some(ToRead { path, facts })
    };
    for pair in &pairs {
        let l = pair.left.map(|ix| &left.entries[ix]);
        let r = pair.right.map(|ix| &right.entries[ix]);
        if is_folder_pair(pair, left, right) {
            let l = l.and_then(|folder| inside.get(0, &folder.path));
            let r = r.and_then(|folder| inside.get(1, &folder.path));
            if let (Some(l), Some(r)) = (l, r) {
                collect([l, r], inside, options, known, found);
            }
        } else if pair.status == Status::NotChecked && ![l, r].iter().flatten().any(|e| e.is_dir) {
            let name = l
                .or(r)
                .map(|entry| entry.path.to_string_lossy().into_owned());
            let files = [l.and_then(to_read), r.and_then(to_read)];
            found.push((name.unwrap_or_default(), files));
        }
    }
}

#[cfg(test)]
#[path = "contents_tests.rs"]
mod tests;
