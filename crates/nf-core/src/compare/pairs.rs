//! The comparison of two folders: one [`Pair`] per row.

use std::collections::{HashMap, HashSet, VecDeque};
use std::time::Duration;

use super::contents::Files;
use super::names::pair_up;
use super::side::{is_system_file, Side};
use super::status::{of_pair, CompareBy, Status, DATE_TOLERANCE};
use crate::entry::Entry;
use crate::file_hash::Digest;
use crate::sort::{self, SortSpec};

#[derive(Clone, Copy, Debug)]
pub struct Options<'a> {
    pub by: CompareBy<'a>,
    /// How far apart equal dates may be.
    pub date_tolerance: Duration,
    /// The order of the rows. A pair sorts by its left item.
    pub sort: SortSpec,
    pub folders_first: bool,
}

impl Default for Options<'_> {
    fn default() -> Self {
        Options {
            by: CompareBy::default(),
            date_tolerance: DATE_TOLERANCE,
            sort: SortSpec::default(),
            folders_first: false,
        }
    }
}

/// One row: the positions of an item in the two sides' `entries`. A side
/// without one shows a gap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pair {
    pub left: Option<usize>,
    pub right: Option<usize>,
    pub status: Status,
    /// For a folder on both sides: how many of the items inside are known to
    /// be different or only on one side.
    pub inside: usize,
}

/// Both folders row by row. Every entry of both sides is in it once.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Comparison {
    pub pairs: Vec<Pair>,
    /// One of the folders wasn't read to its end ([`Side::unfinished`]).
    pub incomplete: bool,
}

/// Compare the items directly in two folders, in the order of `options`.
/// Reads nothing: the folders on both sides are [`Status::NotChecked`]. Use
/// [`super::lay_out`] with what was read of them.
pub fn compare(left: &Side, right: &Side, options: &Options) -> Comparison {
    let mut comparison = Comparison {
        pairs: match_items(left, right, options),
        incomplete: left.unfinished.is_some() || right.unfinished.is_some(),
    };
    comparison.sort(left, right, &options.sort, options.folders_first);
    comparison
}

/// Which items belong together and how they differ, in no order.
pub(super) fn match_items(left: &Side, right: &Side, options: &Options) -> Vec<Pair> {
    let case_sensitive = left.case_sensitive && right.case_sensitive;
    let system_left = system_files(&left.entries);
    let system_right = system_files(&right.entries);
    let mut pairs: Vec<Pair> = pair_up(&left.entries, &right.entries, case_sensitive)
        .into_iter()
        .map(|(l, r)| {
            let ignored =
                l.is_some_and(|ix| system_left[ix]) || r.is_some_and(|ix| system_right[ix]);
            let status = match (l, r) {
                _ if ignored => Status::Ignored,
                (Some(l), Some(r)) => of_pair(
                    &left.entries[l],
                    &right.entries[r],
                    options.by,
                    options.date_tolerance,
                ),
                (Some(_), None) if right.unfinished.is_none() => Status::OnlyLeft,
                (None, Some(_)) if left.unfinished.is_none() => Status::OnlyRight,
                // The other folder wasn't read to its end: it may be there.
                _ => Status::Unknown,
            };
            Pair {
                left: l,
                right: r,
                status,
                inside: 0,
            }
        })
        .collect();
    if let CompareBy::Contents(files) = options.by {
        join_renamed(&mut pairs, left, right, files);
    }
    pairs
}

/// A file with the same contents under another name isn't missing: both get
/// one row. Of several that are the same, the first ones belong together.
/// While nobody has read the files that it could be, a file isn't called
/// missing or extra yet.
fn join_renamed(pairs: &mut Vec<Pair>, left: &Side, right: &Side, files: &Files) {
    let mut alone = may_be_renamed(pairs, left, right);
    for alone in &mut alone {
        // Whatever couldn't be read isn't known to be anything else.
        alone.retain(|(_, entry)| !files.is_unreadable(entry));
        alone.sort_by(|(_, a), (_, b)| crate::natural::natural_cmp(&a.name, &b.name));
    }
    let mut open: HashMap<&Digest, VecDeque<usize>> = HashMap::new();
    for (ix, entry) in &alone[1] {
        if let Some(digest) = files.digest(entry) {
            open.entry(digest).or_default().push_back(*ix);
        }
    }
    let mut joined = HashSet::new();
    for (ix, entry) in &alone[0] {
        let same = files.digest(entry).and_then(|digest| open.get_mut(digest));
        if let Some(other) = same.and_then(VecDeque::pop_front) {
            (pairs[*ix].right, pairs[*ix].status) = (pairs[other].right, Status::Renamed);
            joined.insert(other);
        }
    }
    // The sizes of the others on each side, and whether nobody has read one
    // of that size.
    let sizes = alone.each_ref().map(|alone| {
        let mut sizes: HashMap<Option<u64>, bool> = HashMap::new();
        for (ix, entry) in alone {
            if pairs[*ix].status != Status::Renamed && !joined.contains(ix) {
                *sizes.entry(entry.size).or_default() |= files.digest(entry).is_none();
            }
        }
        sizes
    });
    for (side, alone) in alone.iter().enumerate() {
        for (ix, entry) in alone {
            let unread = files.digest(entry).is_none();
            let may_be_one = sizes[1 - side].get(&entry.size);
            if pairs[*ix].status != Status::Renamed
                && may_be_one.is_some_and(|other_unread| unread || *other_unread)
            {
                pairs[*ix].status = Status::NotChecked;
            }
        }
    }
    if !joined.is_empty() {
        let mut ix = 0..;
        pairs.retain(|_| !joined.contains(&ix.next().unwrap_or_default()));
    }
}

/// The files that are on one side only, with the position of their pair.
/// Each may be there under another name.
fn may_be_renamed<'a>(
    pairs: &[Pair],
    left: &'a Side,
    right: &'a Side,
) -> [Vec<(usize, &'a Entry)>; 2] {
    let alone = |status: Status, side: &'a Side, of: fn(&Pair) -> Option<usize>| {
        let pairs = pairs.iter().enumerate().filter(|(_, p)| p.status == status);
        let files = pairs.filter_map(|(ix, pair)| Some((ix, &side.entries[of(pair)?])));
        // Empty files are all the same, and a link is more than what it
        // leads to.
        let files = files.filter(|(_, entry)| {
            !entry.is_dir && !entry.is_symlink && entry.size.is_some_and(|size| size > 0)
        });
        files.collect::<Vec<_>>()
    };
    [
        alone(Status::OnlyLeft, left, |pair| pair.left),
        alone(Status::OnlyRight, right, |pair| pair.right),
    ]
}

impl Pair {
    /// Whether the lists have a row for the pair while hidden items are
    /// shown or not. System files have none. An item that is hidden on one
    /// side only, because the other drive doesn't keep that mark, is shown
    /// on both: it must not look missing.
    pub fn is_listed(&self, left: &Side, right: &Side, show_hidden: bool) -> bool {
        let hidden =
            |side: &Side, ix: Option<usize>| ix.is_none_or(|ix| side.entries[ix].is_hidden);
        self.status != Status::Ignored
            && (show_hidden || !(hidden(left, self.left) && hidden(right, self.right)))
    }
}

/// The entry a pair sorts by.
fn entry_of<'a>(pair: &Pair, left: &'a Side, right: &'a Side) -> &'a Entry {
    match (pair.left, pair.right) {
        (Some(ix), _) => &left.entries[ix],
        (None, Some(ix)) => &right.entries[ix],
        (None, None) => unreachable!("a pair has at least one side"),
    }
}

fn system_files(entries: &[Entry]) -> Vec<bool> {
    let names: HashSet<&str> = entries.iter().map(|e| e.name.as_str()).collect();
    entries
        .iter()
        .map(|e| is_system_file(&e.name, |name| names.contains(name)))
        .collect()
}

impl Comparison {
    /// Bring the rows into an order. `left` and `right` are the sides they
    /// belong to.
    pub fn sort(&mut self, left: &Side, right: &Side, by: &SortSpec, folders_first: bool) {
        self.pairs.sort_by(|a, b| {
            let (a, b) = (entry_of(a, left, right), entry_of(b, left, right));
            sort::compare(a, b, by, folders_first)
        });
    }

    /// The totals of all rows.
    pub fn summary(&self) -> Summary {
        self.summary_of(|_| true)
    }

    /// The totals of the rows that `counts` says yes to.
    pub fn summary_of(&self, counts: impl Fn(&Pair) -> bool) -> Summary {
        let mut summary = Summary {
            incomplete: self.incomplete,
            ..Default::default()
        };
        for pair in self.pairs.iter().filter(|pair| counts(pair)) {
            summary.add(pair.status);
        }
        summary
    }
}

/// How many rows are what. System files don't count.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    pub same: usize,
    pub only_left: usize,
    pub only_right: usize,
    /// Newer, another size, other contents, or a folder against a file.
    pub different: usize,
    /// Only the date differs.
    pub other_date: usize,
    /// The same contents under another name.
    pub renamed: usize,
    pub not_checked: usize,
    pub unknown: usize,
    /// There may be more than these ([`Comparison::incomplete`]).
    pub incomplete: bool,
}

impl Summary {
    pub(super) fn add(&mut self, status: Status) {
        let count = match status {
            Status::Same => &mut self.same,
            Status::OnlyLeft => &mut self.only_left,
            Status::OnlyRight => &mut self.only_right,
            Status::LeftNewer
            | Status::RightNewer
            | Status::SizeDiffers
            | Status::ContentsDiffer
            | Status::KindDiffers => &mut self.different,
            Status::DateDiffers => &mut self.other_date,
            Status::Renamed => &mut self.renamed,
            Status::NotChecked => &mut self.not_checked,
            Status::Unknown => &mut self.unknown,
            Status::Ignored => return,
        };
        *count += 1;
    }

    /// Rows that aren't the same, or may not be.
    pub fn not_same(&self) -> usize {
        self.only_left
            + self.only_right
            + self.different
            + self.other_date
            + self.renamed
            + self.not_checked
            + self.unknown
    }

    /// The status of a folder on both sides with these items in it. One
    /// difference is enough to know that the contents differ; "same" takes
    /// all of them.
    pub fn folder_status(&self) -> Status {
        if self.only_left + self.only_right + self.different + self.renamed > 0 {
            Status::ContentsDiffer
        } else if self.unknown > 0 || self.incomplete {
            Status::Unknown
        } else if self.not_checked > 0 {
            Status::NotChecked
        } else if self.other_date > 0 {
            Status::DateDiffers
        } else {
            Status::Same
        }
    }
}

#[cfg(test)]
#[path = "pairs_tests.rs"]
mod tests;
