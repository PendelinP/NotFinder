//! How an item differs from its counterpart.

use std::cmp::Ordering;
use std::time::{Duration, SystemTime};

use super::contents::{Compared, Files};
use crate::entry::Entry;

/// Dates this close are the same. FAT stores even seconds only, HFS+ and
/// many copying tools whole ones, and a network drive passes on whatever the
/// disk behind it can store.
pub const DATE_TOLERANCE: Duration = Duration::from_secs(2);

/// What decides whether two files are the same.
#[derive(Clone, Copy, Debug, Default)]
pub enum CompareBy<'a> {
    #[default]
    DateAndSize,
    /// With what was read of the files so far. Dates don't make a file
    /// different: some ways of copying give it a new one. They still tell
    /// which one of two different files is newer. Files of the same size are
    /// [`Status::NotChecked`] until both were read.
    Contents(&'a Files),
}

/// What the comparison says about one item. The sides are the panes; which
/// of them is the master is up to the UI.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Status {
    Same,
    OnlyLeft,
    OnlyRight,
    /// Another size or other contents, and the left one was changed later.
    LeftNewer,
    /// Another size or other contents, and the right one was changed later.
    RightNewer,
    /// Another size, but the dates don't tell which one is newer.
    SizeDiffers,
    /// The same size with another date. It may well be the same file, so it
    /// isn't called newer.
    DateDiffers,
    /// The contents were read and aren't the same, but the dates don't tell
    /// which file is newer; for a folder, something inside isn't.
    ContentsDiffer,
    /// The same contents under another name, in the same folder.
    Renamed,
    /// A folder on one side, a file on the other.
    KindDiffers,
    /// Nobody has looked yet: a folder, or a file to be compared by its
    /// contents. One that is on one side only may also be there under another
    /// name.
    NotChecked,
    /// It couldn't be found out, because something couldn't be read.
    Unknown,
    /// A system file such as `.DS_Store`. It doesn't count.
    Ignored,
}

impl Status {
    /// It was compared, and isn't the same.
    pub fn is_difference(self) -> bool {
        !matches!(
            self,
            Status::Same | Status::NotChecked | Status::Unknown | Status::Ignored
        )
    }
}

/// The status of two items with the same name.
///
/// A link counts as what it leads to, like in the listing. Don't follow
/// links when looking into folders: they can lead in circles.
pub(super) fn of_pair(left: &Entry, right: &Entry, by: CompareBy, tolerance: Duration) -> Status {
    match (left.is_dir, right.is_dir) {
        (true, true) => return Status::NotChecked,
        (false, false) => {}
        // What couldn't be read isn't known to be a file: it may be a link
        // to a folder.
        (true, false) if right.size.is_none() => return Status::Unknown,
        (false, true) if left.size.is_none() => return Status::Unknown,
        _ => return Status::KindDiffers,
    }
    let (Some(left_size), Some(right_size)) = (left.size, right.size) else {
        return Status::Unknown;
    };
    let same_size = left_size == right_size;
    let dates = left
        .modified
        .zip(right.modified)
        .map(|(l, r)| compare_dates(l, r, tolerance));
    let newer = |otherwise: Status| match dates {
        Some(Ordering::Greater) => Status::LeftNewer,
        Some(Ordering::Less) => Status::RightNewer,
        Some(Ordering::Equal) | None => otherwise,
    };
    if !same_size {
        return newer(Status::SizeDiffers);
    }
    if let CompareBy::Contents(files) = by {
        return match files.compare(left, right) {
            // Nothing to read.
            _ if left_size == 0 => Status::Same,
            Compared::Same => Status::Same,
            Compared::Different => newer(Status::ContentsDiffer),
            Compared::Unreadable => Status::Unknown,
            Compared::NotYet => Status::NotChecked,
        };
    }
    match dates {
        Some(Ordering::Equal) => Status::Same,
        Some(_) => Status::DateDiffers,
        None => Status::Unknown,
    }
}

fn compare_dates(left: SystemTime, right: SystemTime, tolerance: Duration) -> Ordering {
    let apart = left
        .duration_since(right)
        .unwrap_or_else(|later| later.duration());
    if apart <= tolerance {
        Ordering::Equal
    } else {
        left.cmp(&right)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file changed `date` milliseconds after some moment.
    fn file(size: u64, date: i64) -> Entry {
        let moment = SystemTime::UNIX_EPOCH + Duration::from_secs(1_790_000_000);
        let shift = Duration::from_millis(date.unsigned_abs());
        let mut entry = Entry::synthetic("a", false);
        entry.size = Some(size);
        entry.modified = Some(if date < 0 {
            moment - shift
        } else {
            moment + shift
        });
        entry
    }

    fn by_date(left: &Entry, right: &Entry) -> Status {
        of_pair(left, right, CompareBy::DateAndSize, DATE_TOLERANCE)
    }

    #[test]
    fn date_and_size() {
        let hour = 3_600_000;
        for (left, right, status) in [
            (file(5, 0), file(5, 0), Status::Same),
            (file(5, hour), file(5, 0), Status::DateDiffers),
            (file(5, 0), file(5, hour), Status::DateDiffers),
            (file(6, hour), file(5, 0), Status::LeftNewer),
            (file(5, 0), file(6, hour), Status::RightNewer),
            (file(6, 0), file(5, 0), Status::SizeDiffers),
        ] {
            assert_eq!(by_date(&left, &right), status);
        }
    }

    /// Measured on disk images: FAT cuts 1.8 s off this date, HFS+ 0.8 s
    /// and exFAT 7 ms.
    #[test]
    fn coarse_dates_are_the_same() {
        let original = file(5, 5_777);
        for stored in [4_000, 5_000, 5_770, 5_777, 7_777, 3_777] {
            assert_eq!(by_date(&original, &file(5, stored)), Status::Same);
            assert_eq!(by_date(&file(5, stored), &original), Status::Same);
            // Too close to call one of them newer.
            assert_eq!(by_date(&original, &file(6, stored)), Status::SizeDiffers);
        }
        for stored in [3_776, 7_778] {
            assert_eq!(by_date(&original, &file(5, stored)), Status::DateDiffers);
        }
        // Dates before 1970 work as well.
        let mut old = file(5, 0);
        old.modified = Some(SystemTime::UNIX_EPOCH - Duration::from_secs(10));
        assert_eq!(by_date(&old, &old), Status::Same);
        assert_eq!(by_date(&old, &original), Status::DateDiffers);
    }

    #[test]
    fn missing_facts_are_unknown() {
        let known = file(5, 0);
        let mut no_size = known.clone();
        no_size.size = None;
        let mut no_date = known.clone();
        no_date.modified = None;
        assert_eq!(by_date(&known, &no_size), Status::Unknown);
        assert_eq!(by_date(&no_date, &known), Status::Unknown);
        assert_eq!(by_date(&no_date, &no_date), Status::Unknown);
        // Another size is a difference, whatever the dates are.
        assert_eq!(by_date(&no_date, &file(6, 0)), Status::SizeDiffers);
    }

    #[test]
    fn folders() {
        let folder = Entry::synthetic("a", true);
        assert_eq!(by_date(&folder, &folder), Status::NotChecked);
        assert_eq!(by_date(&folder, &file(5, 0)), Status::KindDiffers);
        assert_eq!(by_date(&file(5, 0), &folder), Status::KindDiffers);
        // Something that couldn't be read may be a link to a folder.
        let mut unread = file(5, 0);
        (unread.size, unread.modified) = (None, None);
        assert_eq!(by_date(&folder, &unread), Status::Unknown);
        assert_eq!(by_date(&unread, &folder), Status::Unknown);
    }
}
