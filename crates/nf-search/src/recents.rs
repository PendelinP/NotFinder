//! Recents (docs/specs/40-extended-features.md F27): the files Finder
//! lists under Recents.
//!
//! Finder's own definition (`Finder.app/Contents/Resources/MyLibraries/
//! myDocuments.cannedSearch`) is a saved Spotlight query: every file that
//! has a "last used" date and is a document, an Office file or an archive,
//! in the user's own files (the home folder, iCloud Drive included).
//! Folders and apps never match. macOS sets the date when a file is opened
//! through LaunchServices (a double-click, `open`, an app's Open dialog).
//!
//! Every function that runs `mdfind` blocks: call it on a background
//! thread.

use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use chrono::DateTime;
use nf_core::Entry;
use rayon::prelude::*;

use crate::spotlight;

/// Finder's Recents query, word for word.
pub const QUERY: &str = r#"(kMDItemLastUsedDate = "*") && ((kMDItemContentTypeTree = public.content) || (kMDItemContentTypeTree = "com.microsoft.*"cdw) || (kMDItemContentTypeTree = public.archive))"#;

/// Recents lists at most this many files: the most recently opened ones.
pub const LIMIT: usize = 5_000;

/// Records read from one `mdfind` run before the newest are picked.
const MAX_RECORDS: usize = 200_000;

const ATTRIBUTE: &str = "kMDItemLastUsedDate";
/// What `mdfind -attr` puts between a path and the attribute's value.
const MARKER: &[u8] = b"kMDItemLastUsedDate = ";

/// A file Spotlight reports as opened, and when.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecentFile {
    pub path: PathBuf,
    pub last_opened: SystemTime,
}

/// Parse one record of `mdfind -0 -attr kMDItemLastUsedDate`:
/// `<path>   kMDItemLastUsedDate = 2026-12-08 13:06:03 +0000`. Records
/// without a readable date (`(null)`) give `None`.
pub fn parse_record(record: &[u8]) -> Option<RecentFile> {
    let at = record
        .windows(MARKER.len())
        .rposition(|window| window == MARKER)?;
    let path = &record[..at];
    // mdfind separates the path from the attribute with three spaces.
    let path = path.strip_suffix(b"   ").unwrap_or(path);
    if path.is_empty() {
        return None;
    }
    let value = std::str::from_utf8(&record[at + MARKER.len()..]).ok()?;
    let time = DateTime::parse_from_str(value.trim(), "%Y-%m-%d %H:%M:%S %z").ok()?;
    Some(RecentFile {
        path: spotlight::path_from_bytes(path.to_vec()),
        last_opened: time.into(),
    })
}

/// Keep the `limit` most recently opened files, newest first.
pub fn keep_newest(files: &mut Vec<RecentFile>, limit: usize) {
    files.sort_by(|a, b| {
        b.last_opened
            .cmp(&a.last_opened)
            .then_with(|| a.path.cmp(&b.path))
    });
    files.truncate(limit);
}

/// The `limit` most recently opened files under `home`, newest first.
pub fn recent_files(home: &Path, limit: usize) -> io::Result<Vec<RecentFile>> {
    let args: [&std::ffi::OsStr; 6] = [
        "-0".as_ref(),
        "-onlyin".as_ref(),
        home.as_os_str(),
        "-attr".as_ref(),
        ATTRIBUTE.as_ref(),
        QUERY.as_ref(),
    ];
    let records = spotlight::run_mdfind_records(&args, MAX_RECORDS, 0)?;
    let mut files: Vec<RecentFile> = records.iter().filter_map(|r| parse_record(r)).collect();
    keep_newest(&mut files, limit);
    Ok(files)
}

/// Listing entries for `files`, in their order, each with its
/// last-opened date. Files that are gone (or turned into folders) are
/// dropped.
pub fn entries_for(files: &[RecentFile]) -> Vec<Entry> {
    files
        .par_iter()
        .filter_map(|file| {
            let mut entry = nf_core::listing::stat_entry(&file.path).ok()?;
            if entry.is_navigable_dir() {
                return None;
            }
            entry.last_opened = Some(file.last_opened);
            Some(entry)
        })
        .collect()
}

/// Recents as listing entries, newest first.
pub fn recent_entries(home: &Path) -> io::Result<Vec<Entry>> {
    Ok(entries_for(&recent_files(home, LIMIT)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn at(secs: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(secs)
    }

    #[test]
    fn records_give_path_and_date() {
        let record =
            b"/Users/me/Desktop/Shot 1.png   kMDItemLastUsedDate = 2026-12-08 13:06:03 +0000";
        let file = parse_record(record).unwrap();
        assert_eq!(file.path, PathBuf::from("/Users/me/Desktop/Shot 1.png"));
        assert_eq!(file.last_opened, at(1_796_735_163));
        // Offsets other than UTC are honoured.
        let record = b"/a.txt   kMDItemLastUsedDate = 2026-12-08 14:06:03 +0100";
        assert_eq!(parse_record(record).unwrap().last_opened, at(1_796_735_163));
    }

    #[test]
    fn broken_records_are_skipped() {
        assert_eq!(parse_record(b"/a.txt   kMDItemLastUsedDate = (null)"), None);
        assert_eq!(parse_record(b"/a.txt"), None);
        assert_eq!(
            parse_record(b"   kMDItemLastUsedDate = 2026-12-08 13:06:03 +0000"),
            None
        );
    }

    #[test]
    fn the_newest_are_kept() {
        let file = |name: &str, secs| RecentFile {
            path: PathBuf::from(name),
            last_opened: at(secs),
        };
        let mut files = vec![file("/old", 1), file("/new", 3), file("/mid", 2)];
        keep_newest(&mut files, 2);
        let paths: Vec<_> = files.iter().map(|f| f.path.to_str().unwrap()).collect();
        assert_eq!(paths, vec!["/new", "/mid"]);
    }

    #[test]
    fn entries_carry_the_date_and_drop_folders_and_vanished_files() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.txt"), b"hello").unwrap();
        std::fs::create_dir(dir.path().join("Folder")).unwrap();
        let files = vec![
            RecentFile {
                path: dir.path().join("a.txt"),
                last_opened: at(42),
            },
            RecentFile {
                path: dir.path().join("Folder"),
                last_opened: at(41),
            },
            RecentFile {
                path: dir.path().join("gone.txt"),
                last_opened: at(40),
            },
        ];
        let entries = entries_for(&files);
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].name, "a.txt");
        assert_eq!(entries[0].last_opened, Some(at(42)));
        assert_eq!(entries[0].size, Some(5));
    }
}
