//! One of the two folders, and what couldn't be read of it.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

use nf_i18n::tf;
use rayon::iter::Either;
use rayon::prelude::*;
use rayon::ThreadPool;

use crate::entry::Entry;
use crate::format::group_thousands;
use crate::listing::{stat_entry, ListError, MAX_ENTRIES};
use crate::ops::naming;
use crate::ops::sys::{case_sensitive, Identity};

/// Items read at once in each of the two folders.
pub(super) const THREADS: usize = 8;

/// What a folder holds, as far as it could be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Side {
    /// Hidden items included. An item whose size and date couldn't be read
    /// has neither.
    pub entries: Arc<Vec<Entry>>,
    /// Why `entries` isn't everything. `None`: the folder was read to its
    /// end.
    pub unfinished: Option<Unfinished>,
    /// The drive tells names apart by case.
    pub case_sensitive: bool,
    /// Which folder it is, whatever path or link led there.
    pub folder: Option<Identity>,
}

/// Why a folder wasn't read to its end.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unfinished {
    /// The user stopped it ([`Reading::stop`]).
    Stopped,
    /// For example because the connection dropped.
    Failed(ListError),
}

/// How far reading a folder has come, and the way to stop it. Shared with
/// the thread that reads.
#[derive(Debug, Default)]
pub struct Reading {
    found: AtomicUsize,
    read: AtomicUsize,
    /// Folders being read right now.
    open: AtomicUsize,
    stopped: AtomicBool,
}

impl Reading {
    /// Items found and items read so far. Both only grow; when neither
    /// does, the drive isn't answering.
    pub fn progress(&self) -> (usize, usize) {
        let read = self.read.load(Ordering::Relaxed);
        (self.found.load(Ordering::Relaxed), read)
    }

    /// Stop after the item being read. A drive that doesn't answer keeps
    /// its thread waiting: don't wait for it.
    pub fn stop(&self) {
        self.stopped.store(true, Ordering::Relaxed);
    }

    pub(super) fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::Relaxed)
    }

    /// Whether a folder is being read right now. Without progress, that is
    /// the drive that doesn't answer.
    pub fn is_waiting(&self) -> bool {
        self.open.load(Ordering::Relaxed) > 0
    }
}

/// The items of a folder, before their sizes and dates are known.
struct Names {
    /// Each with whether it is a folder.
    found: Vec<(PathBuf, bool)>,
    unfinished: Option<Unfinished>,
    /// The folder they were found in.
    folder: Option<Identity>,
}

impl Side {
    /// A folder that was read to its end.
    pub fn complete(entries: Vec<Entry>) -> Self {
        Side {
            entries: Arc::new(entries),
            unfinished: None,
            case_sensitive: false,
            folder: None,
        }
    }

    /// A folder that couldn't be read. It is not the same as an empty one.
    pub fn failed(error: ListError) -> Self {
        Side::unread(Unfinished::Failed(error))
    }

    /// A folder nobody has read.
    pub fn unread(why: Unfinished) -> Self {
        Side {
            unfinished: Some(why),
            ..Side::complete(Vec::new())
        }
    }

    /// Both are one folder, reached over two paths. There is nothing to
    /// compare then.
    pub fn is_same_folder(&self, other: &Side) -> bool {
        self.folder.is_some() && self.folder == other.folder
    }

    /// Read a folder of this Mac or a mounted drive. Unlike
    /// [`crate::list_dir`] it leaves nothing out silently: a listing that
    /// breaks off is reported in `unfinished`, and an item that can't be
    /// read stays in the list without size and date.
    ///
    /// Blocking: call it off the UI thread.
    pub fn read(dir: &Path, reading: &Reading) -> Self {
        // Threads of its own: a drive that doesn't answer takes them all, and
        // the other folder must not wait for that.
        match threads() {
            Some(threads) => threads.install(|| Side::read_here(dir, reading)),
            None => Side::read_here(dir, reading),
        }
    }

    /// The same on the threads this is called on.
    pub(super) fn read_here(dir: &Path, reading: &Reading) -> Self {
        reading.open.fetch_add(1, Ordering::Relaxed);
        let side = match names_in(dir, reading) {
            Ok(names) => with_details(dir, names, reading),
            Err(err) => Side {
                folder: folder_identity(dir),
                ..Side::failed(ListError::from_io(&err))
            },
        };
        reading.open.fetch_sub(1, Ordering::Relaxed);
        side
    }

    /// Whether something in the folder couldn't be read, or it wasn't read
    /// to its end.
    pub fn has_unread(&self) -> bool {
        self.unfinished.is_some() || self.entries.iter().any(is_unread)
    }

    /// Whether `dir`, which was read, is on another drive by now: on none
    /// since it was unplugged, or on the one that came back. macOS doesn't
    /// report that as a change of the folder.
    ///
    /// Blocking: call it off the UI thread.
    pub fn drive_changed(&self, dir: &Path) -> bool {
        folder_identity(dir).map(|f| f.dev) != self.folder.map(|f| f.dev)
    }
}

fn names_in(dir: &Path, reading: &Reading) -> io::Result<Names> {
    let mut names = Names {
        found: Vec::new(),
        unfinished: None,
        folder: folder_identity(dir),
    };
    for item in fs::read_dir(dir)? {
        if reading.is_stopped() {
            names.unfinished = Some(Unfinished::Stopped);
            break;
        }
        match item {
            Ok(_) if names.found.len() == MAX_ENTRIES => {
                let limit = group_thousands(MAX_ENTRIES as u64);
                let error = ListError::Other(tf!("it has more than {limit} items"));
                names.unfinished = Some(Unfinished::Failed(error));
                break;
            }
            Ok(item) => {
                let is_dir = item.file_type().is_ok_and(|t| t.is_dir());
                names.found.push((item.path(), is_dir));
                reading.found.fetch_add(1, Ordering::Relaxed);
            }
            Err(err) => {
                names.unfinished = Some(Unfinished::Failed(ListError::from_io(&err)));
                break;
            }
        }
    }
    Ok(names)
}

fn with_details(dir: &Path, names: Names, reading: &Reading) -> Side {
    let details = |(path, is_dir): (PathBuf, bool)| {
        if reading.is_stopped() {
            return Either::Left(unread_entry(path, is_dir));
        }
        let entry = stat_entry(&path);
        reading.read.fetch_add(1, Ordering::Relaxed);
        match entry {
            Ok(entry) => Either::Left(entry),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Either::Right((path, is_dir)),
            Err(_) => Either::Left(unread_entry(path, is_dir)),
        }
    };
    let (mut entries, not_found): (Vec<Entry>, Vec<_>) =
        names.found.into_par_iter().partition_map(details);
    let mut unfinished = names.unfinished;
    match still_listed(dir, not_found) {
        Ok(there) => entries.extend(there),
        Err(err) => {
            unfinished.get_or_insert(Unfinished::Failed(ListError::from_io(&err)));
        }
    }
    if reading.is_stopped() {
        unfinished = Some(Unfinished::Stopped);
    }
    // When a drive goes away, its files are "not found", too: they weren't
    // deleted, and the other folder's aren't missing here.
    if names.folder.is_none() || folder_identity(dir) != names.folder {
        unfinished.get_or_insert(Unfinished::Failed(ListError::NotFound));
    }
    Side {
        entries: Arc::new(entries),
        unfinished,
        case_sensitive: case_sensitive(dir),
        folder: names.folder,
    }
}

/// Items of `dir` that were "not found" after it had listed them. Most were
/// deleted in between. But a network drive can list a name that it then
/// can't find, such as one with accents in the other Unicode form: such an
/// item is there, and must not be called missing.
fn still_listed(dir: &Path, not_found: Vec<(PathBuf, bool)>) -> io::Result<Vec<Entry>> {
    if not_found.is_empty() {
        return Ok(Vec::new());
    }
    let listed = fs::read_dir(dir)?
        .map(|item| item.map(|item| item.path()))
        .collect::<io::Result<HashSet<_>>>()?;
    let there = not_found.into_iter().filter(|(p, _)| listed.contains(p));
    // One that was replaced in between can be read now.
    let read = |(path, is_dir): (PathBuf, bool)| {
        stat_entry(&path).unwrap_or_else(|_| unread_entry(path, is_dir))
    };
    Ok(there.map(read).collect())
}

/// Which folder is at `dir` now. A link counts as what it leads to.
fn folder_identity(dir: &Path) -> Option<Identity> {
    fs::metadata(dir).ok().map(|m| Identity::from_meta(&m))
}

/// Threads for reading one side.
pub(super) fn threads() -> Option<ThreadPool> {
    let threads = rayon::ThreadPoolBuilder::new().num_threads(THREADS).build();
    threads.ok()
}

/// See [`unread_entry`].
fn is_unread(entry: &Entry) -> bool {
    entry.mode == 0 && entry.modified.is_none() && entry.size.is_none()
}

/// An item that is there but can't be read.
fn unread_entry(path: PathBuf, is_dir: bool) -> Entry {
    let mut entry = Entry::synthetic(&crate::entry::display_name(&path), is_dir);
    entry.path = path;
    entry.size = None;
    entry.mode = 0;
    entry
}

/// Files and folders that macOS, Windows and network drives keep for
/// themselves. A copy without them is still complete.
const SYSTEM_NAMES: &[&str] = &[
    ".DS_Store",
    ".localized",
    ".apdisk",
    ".Spotlight-V100",
    ".Trashes",
    ".fseventsd",
    ".TemporaryItems",
    ".DocumentRevisions-V100",
    "Thumbs.db",
    "desktop.ini",
    "$RECYCLE.BIN",
    "System Volume Information",
    // Synology and QNAP.
    "@eaDir",
    "#recycle",
    "@Recycle",
    ".@__thumb",
];

/// Whether `name` is one of [`SYSTEM_NAMES`], a copy that NotFinder hasn't
/// finished (or couldn't: the drive was gone), or the "._" companion in which
/// macOS keeps the attributes of a file on exFAT, FAT and many network
/// drives. `exists` tells whether the same folder has an item of a name: a
/// "._" file without its file is an ordinary one.
pub(super) fn is_system_file(name: &str, exists: impl Fn(&str) -> bool) -> bool {
    SYSTEM_NAMES.iter().any(|n| n.eq_ignore_ascii_case(name))
        || naming::staging_pid(name).is_some()
        || name.strip_prefix("._").is_some_and(exists)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    fn names(side: &Side) -> Vec<&str> {
        let mut names: Vec<_> = side.entries.iter().map(|e| e.name.as_str()).collect();
        names.sort();
        names
    }

    #[test]
    fn reads_a_folder_completely() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("a.txt"), "hello").unwrap();
        fs::write(dir.path().join(".hidden"), "").unwrap();
        fs::create_dir(dir.path().join("Sub")).unwrap();
        let reading = Reading::default();
        let side = Side::read(dir.path(), &reading);
        assert_eq!(side.unfinished, None);
        assert_eq!(reading.progress(), (3, 3));
        assert_eq!(names(&side), [".hidden", "Sub", "a.txt"]);
        let file = side.entries.iter().find(|e| e.name == "a.txt").unwrap();
        assert_eq!(file.size, Some(5));
        assert!(file.modified.is_some());
    }

    #[test]
    fn a_folder_that_is_gone_is_an_error_and_not_empty() {
        let dir = tempfile::tempdir().unwrap();
        let read = |dir: &Path| Side::read(dir, &Reading::default());
        let gone = Some(Unfinished::Failed(ListError::NotFound));
        assert_eq!(read(&dir.path().join("ejected")).unfinished, gone);
        assert_eq!(read(dir.path()).unfinished, None);
    }

    /// The drive is unplugged after its names were read: every file is "not
    /// found" then, which must not look like an empty folder.
    #[test]
    fn a_folder_that_goes_away_halfway_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let (drive, other) = (dir.path().join("drive"), dir.path().join("other"));
        let gone = Some(Unfinished::Failed(ListError::NotFound));
        for replaced in [false, true] {
            fs::create_dir(&drive).unwrap();
            fs::write(drive.join("a.txt"), "hello").unwrap();
            let reading = Reading::default();
            let found = names_in(&drive, &reading).unwrap();
            fs::rename(&drive, &other).unwrap();
            if replaced {
                // An empty folder is left where the drive was mounted.
                fs::create_dir(&drive).unwrap();
            }
            let side = with_details(&drive, found, &reading);
            assert_eq!((side.entries.len(), &side.unfinished), (0, &gone));
            fs::remove_dir_all(&other).unwrap();
        }
    }

    /// Deleted after the folder was listed: it isn't there any more. Still
    /// listed: it is, even if it can't be found.
    #[test]
    fn only_what_is_not_listed_any_more_was_deleted() {
        let dir = tempfile::tempdir().unwrap();
        let [kept, deleted] = ["kept.txt", "deleted.txt"].map(|name| dir.path().join(name));
        fs::write(&kept, "hello").unwrap();
        fs::write(&deleted, "hello").unwrap();
        let reading = Reading::default();
        let found = names_in(dir.path(), &reading).unwrap();
        fs::remove_file(&deleted).unwrap();
        let side = with_details(dir.path(), found, &reading);
        assert_eq!((names(&side), &side.unfinished), (vec!["kept.txt"], &None));

        let not_found = vec![(kept, false), (deleted.clone(), false)];
        let there = still_listed(dir.path(), not_found).unwrap();
        assert_eq!(there.len(), 1);
        assert_eq!(there[0].name, "kept.txt");
        assert!(still_listed(&dir.path().join("gone"), vec![(deleted, false)]).is_err());
    }

    #[test]
    fn a_drive_that_goes_and_comes_back_is_noticed() {
        let dir = tempfile::tempdir().unwrap();
        let (drive, away) = (dir.path().join("drive"), dir.path().join("away"));
        fs::create_dir(&drive).unwrap();
        let read = || Side::read(&drive, &Reading::default());
        let there = read();
        assert!(!there.drive_changed(&drive));
        fs::rename(&drive, &away).unwrap();
        assert!(there.drive_changed(&drive));
        // Read again, there is nothing new until it is back.
        let gone = read();
        assert!(!gone.drive_changed(&drive));
        fs::rename(&away, &drive).unwrap();
        assert!(gone.drive_changed(&drive));
        assert!(!read().drive_changed(&drive));
    }

    /// Otherwise it would be read again and again.
    #[test]
    fn a_folder_that_cannot_be_read_is_not_a_new_drive() {
        let dir = tempfile::tempdir().unwrap();
        let private = dir.path().join("private");
        fs::create_dir(&private).unwrap();
        fs::set_permissions(&private, fs::Permissions::from_mode(0o000)).unwrap();
        let side = Side::read(&private, &Reading::default());
        fs::set_permissions(&private, fs::Permissions::from_mode(0o700)).unwrap();
        assert!(side.unfinished.is_some());
        assert!(!side.drive_changed(&private));
    }

    #[test]
    fn stopping_keeps_the_names_and_says_so() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("a.txt"), "hello").unwrap();
        let reading = Reading::default();
        let found = names_in(dir.path(), &reading).unwrap();
        reading.stop();
        let side = with_details(dir.path(), found, &reading);
        assert_eq!(side.unfinished, Some(Unfinished::Stopped));
        assert_eq!(names(&side), ["a.txt"]);
        assert_eq!(
            (side.entries[0].size, side.entries[0].modified),
            (None, None)
        );

        // Stopped before the first name.
        let side = Side::read(dir.path(), &reading);
        assert_eq!(side.unfinished, Some(Unfinished::Stopped));
        assert!(side.entries.is_empty());
    }

    /// Without the x permission a folder tells its names but nothing about
    /// the items, which `list_dir` then leaves out.
    #[test]
    fn items_that_cannot_be_read_stay_in_the_list() {
        let dir = tempfile::tempdir().unwrap();
        let locked = dir.path().join("locked");
        fs::create_dir(&locked).unwrap();
        fs::write(locked.join("a.txt"), "hello").unwrap();
        fs::create_dir(locked.join("Sub")).unwrap();
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o444)).unwrap();
        let side = Side::read(&locked, &Reading::default());
        let listed = crate::list_dir(&locked).unwrap();
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();

        assert!(listed.is_empty());
        assert_eq!(names(&side), ["Sub", "a.txt"]);
        for entry in side.entries.iter() {
            assert_eq!((entry.size, entry.modified), (None, None));
            assert_eq!(entry.is_dir, entry.name == "Sub");
            assert_eq!(entry.path, locked.join(&entry.name));
        }
    }

    #[test]
    fn a_link_leads_to_the_same_folder() {
        let dir = tempfile::tempdir().unwrap();
        let (folder, link) = (dir.path().join("Trip"), dir.path().join("Link"));
        fs::create_dir(&folder).unwrap();
        std::os::unix::fs::symlink(&folder, &link).unwrap();
        let read = |dir: &Path| Side::read(dir, &Reading::default());
        assert!(read(&folder).is_same_folder(&read(&link)));
        assert!(!read(&folder).is_same_folder(&read(dir.path())));
        let gone = dir.path().join("Gone");
        assert!(!read(&gone).is_same_folder(&read(&gone)));
    }

    #[test]
    fn system_files() {
        let folder = |name: &str| name == "photo.jpg";
        for name in [".DS_Store", "thumbs.db", "@eaDir", "._photo.jpg"] {
            assert!(is_system_file(name, folder), "{name}");
        }
        for name in ["photo.jpg", ".zshrc", "._other.jpg", "._", "recycle"] {
            assert!(!is_system_file(name, folder), "{name}");
        }
    }

    /// Issue #52: a copy that was cut short by quitting NotFinder showed up
    /// as "Extra", and could have been copied back.
    #[test]
    fn unfinished_copies_are_system_files() {
        let none = |_: &str| false;
        assert!(is_system_file(".nf-staging-77698-1-Old HDD", none));
        assert!(is_system_file(&naming::staging_name("Old HDD"), none));
        // The user's own file, caught in the middle of a rename.
        assert!(!is_system_file(&naming::temp_name(), none));
        assert!(!is_system_file(".nf-staging-notes.txt", none));
    }
}
