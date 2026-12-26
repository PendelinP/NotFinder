//! One of the two folders, and what couldn't be read of it.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use rayon::prelude::*;

use crate::entry::Entry;
use crate::listing::{stat_entry, ListError, MAX_ENTRIES};

/// What a folder holds, as far as it could be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Side {
    /// Hidden items included. An item whose size and date couldn't be read
    /// has neither.
    pub entries: Vec<Entry>,
    /// Why `entries` isn't everything, for example because the connection
    /// dropped. `None`: the folder was read to its end.
    pub error: Option<ListError>,
    /// The drive tells names apart by case.
    pub case_sensitive: bool,
}

impl Side {
    /// A folder that was read to its end.
    pub fn complete(entries: Vec<Entry>) -> Self {
        Side {
            entries,
            error: None,
            case_sensitive: false,
        }
    }

    /// A folder that couldn't be read. It is not the same as an empty one.
    pub fn failed(error: ListError) -> Self {
        Side {
            entries: Vec::new(),
            error: Some(error),
            case_sensitive: false,
        }
    }

    /// Read a folder of this Mac or a mounted drive. Unlike
    /// [`crate::list_dir`] it leaves nothing out silently: a listing that
    /// breaks off is reported in `error`, and an item that can't be read
    /// stays in the list without size and date.
    ///
    /// Blocking: call it off the UI thread.
    pub fn read(dir: &Path) -> Self {
        let read = match fs::read_dir(dir) {
            Ok(read) => read,
            Err(err) => return Side::failed(ListError::from_io(&err)),
        };
        let mut found: Vec<(PathBuf, bool)> = Vec::new();
        let mut error = None;
        for item in read {
            match item {
                Ok(_) if found.len() == MAX_ENTRIES => {
                    error = Some(ListError::Other(format!("more than {MAX_ENTRIES} items")));
                    break;
                }
                Ok(item) => {
                    let is_dir = item.file_type().is_ok_and(|t| t.is_dir());
                    found.push((item.path(), is_dir));
                }
                Err(err) => {
                    error = Some(ListError::from_io(&err));
                    break;
                }
            }
        }
        let entries = found
            .into_par_iter()
            .filter_map(|(path, is_dir)| match stat_entry(&path) {
                Ok(entry) => Some(entry),
                // Deleted since the folder was listed.
                Err(err) if err.kind() == io::ErrorKind::NotFound => None,
                Err(_) => Some(unread_entry(path, is_dir)),
            })
            .collect();
        Side {
            entries,
            error,
            case_sensitive: crate::ops::sys::case_sensitive(dir),
        }
    }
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
        let side = Side::read(dir.path());
        assert_eq!(side.error, None);
        assert_eq!(names(&side), [".hidden", "Sub", "a.txt"]);
        let file = side.entries.iter().find(|e| e.name == "a.txt").unwrap();
        assert_eq!(file.size, Some(5));
        assert!(file.modified.is_some());
    }

    #[test]
    fn a_folder_that_is_gone_is_an_error_and_not_empty() {
        let dir = tempfile::tempdir().unwrap();
        let side = Side::read(&dir.path().join("ejected"));
        assert_eq!(side.error, Some(ListError::NotFound));
        assert_eq!(Side::read(dir.path()).error, None);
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
        let side = Side::read(&locked);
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
