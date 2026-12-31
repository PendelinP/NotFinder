//! One of the two folders, and what couldn't be read of it.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use nf_i18n::tf;
use rayon::prelude::*;

use crate::entry::Entry;
use crate::format::group_thousands;
use crate::listing::{stat_entry, ListError, MAX_ENTRIES};
use crate::ops::sys::{case_sensitive, Identity};

/// What a folder holds, as far as it could be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Side {
    /// Hidden items included. An item whose size and date couldn't be read
    /// has neither.
    pub entries: Vec<Entry>,
    /// Why `entries` isn't everything. `None`: the folder was read to its
    /// end.
    pub unfinished: Option<Unfinished>,
    /// The drive tells names apart by case.
    pub case_sensitive: bool,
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

    fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::Relaxed)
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
            entries,
            unfinished: None,
            case_sensitive: false,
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

    /// Read a folder of this Mac or a mounted drive. Unlike
    /// [`crate::list_dir`] it leaves nothing out silently: a listing that
    /// breaks off is reported in `unfinished`, and an item that can't be
    /// read stays in the list without size and date.
    ///
    /// Blocking: call it off the UI thread.
    pub fn read(dir: &Path, reading: &Reading) -> Self {
        match names_in(dir, reading) {
            Ok(names) => with_details(dir, names, reading),
            Err(err) => Side::failed(ListError::from_io(&err)),
        }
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
    let entries = names
        .found
        .into_par_iter()
        .filter_map(|(path, is_dir)| {
            if reading.is_stopped() {
                return Some(unread_entry(path, is_dir));
            }
            let entry = stat_entry(&path);
            reading.read.fetch_add(1, Ordering::Relaxed);
            match entry {
                Ok(entry) => Some(entry),
                // Deleted since the folder was listed.
                Err(err) if err.kind() == io::ErrorKind::NotFound => None,
                Err(_) => Some(unread_entry(path, is_dir)),
            }
        })
        .collect();
    let mut unfinished = names.unfinished;
    if reading.is_stopped() {
        unfinished = Some(Unfinished::Stopped);
    }
    // When a drive goes away, its files are "not found", too: they weren't
    // deleted, and the other folder's aren't missing here.
    if names.folder.is_none() || folder_identity(dir) != names.folder {
        unfinished.get_or_insert(Unfinished::Failed(ListError::NotFound));
    }
    Side {
        entries,
        unfinished,
        case_sensitive: case_sensitive(dir),
    }
}

/// Which folder is at `dir` now. A link counts as what it leads to.
fn folder_identity(dir: &Path) -> Option<Identity> {
    fs::metadata(dir).ok().map(|m| Identity::from_meta(&m))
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

/// Whether `name` is one of [`SYSTEM_NAMES`], or the "._" companion in which
/// macOS keeps the attributes of a file on exFAT, FAT and many network
/// drives. `exists` tells whether the same folder has an item of a name: a
/// "._" file without its file is an ordinary one.
pub(super) fn is_system_file(name: &str, exists: impl Fn(&str) -> bool) -> bool {
    SYSTEM_NAMES.iter().any(|n| n.eq_ignore_ascii_case(name))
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
        for entry in &side.entries {
            assert_eq!((entry.size, entry.modified), (None, None));
            assert_eq!(entry.is_dir, entry.name == "Sub");
            assert_eq!(entry.path, locked.join(&entry.name));
        }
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
}
