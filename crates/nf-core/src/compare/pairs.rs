//! The comparison of two folders: one [`Pair`] per row.

use std::collections::HashSet;
use std::time::Duration;

use super::names::pair_up;
use super::side::{is_system_file, Side};
use super::status::{of_pair, CompareBy, Status, DATE_TOLERANCE};
use crate::entry::Entry;
use crate::sort::{self, SortSpec};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    pub by: CompareBy,
    /// How far apart equal dates may be.
    pub date_tolerance: Duration,
    /// The order of the rows. A pair sorts by its left item.
    pub sort: SortSpec,
    pub folders_first: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            by: CompareBy::default(),
            date_tolerance: DATE_TOLERANCE,
            sort: SortSpec::default(),
            folders_first: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Which {
    Left,
    Right,
}

/// One row: the positions of an item in the two sides' `entries`. A side
/// without one shows a gap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pair {
    pub left: Option<usize>,
    pub right: Option<usize>,
    pub status: Status,
}

/// Both folders row by row. Every entry of both sides is in it once.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Comparison {
    pub pairs: Vec<Pair>,
    /// One of the folders wasn't read to its end ([`Side::error`]).
    pub incomplete: bool,
}

/// Compare the items directly in two folders. Reads nothing: whoever looks
/// into the folders and files that are [`Status::NotChecked`] puts what they
/// found into the pair's `status` (for a folder [`Summary::folder_status`]).
pub fn compare(left: &Side, right: &Side, options: &Options) -> Comparison {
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
                (Some(_), None) if right.error.is_none() => Status::OnlyLeft,
                (None, Some(_)) if left.error.is_none() => Status::OnlyRight,
                // The other folder wasn't read to its end: it may be there.
                _ => Status::Unknown,
            };
            Pair {
                left: l,
                right: r,
                status,
            }
        })
        .collect();
    pairs.sort_by(|a, b| {
        sort::compare(
            entry_of(a, left, right),
            entry_of(b, left, right),
            &options.sort,
            options.folders_first,
        )
    });
    Comparison {
        pairs,
        incomplete: left.error.is_some() || right.error.is_some(),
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
    /// Select New & Newer: the positions in `side`'s entries of what the
    /// other side lacks or has in an older version. Files that merely have
    /// another date or size aren't among them, nor is anything uncertain.
    pub fn new_and_newer(&self, side: Which) -> Vec<usize> {
        self.pairs
            .iter()
            .filter_map(|pair| match (side, pair.status) {
                (Which::Left, Status::OnlyLeft | Status::LeftNewer) => pair.left,
                (Which::Right, Status::OnlyRight | Status::RightNewer) => pair.right,
                _ => None,
            })
            .collect()
    }

    pub fn summary(&self) -> Summary {
        let mut summary = Summary {
            incomplete: self.incomplete,
            ..Default::default()
        };
        for pair in &self.pairs {
            let count = match pair.status {
                Status::Same => &mut summary.same,
                Status::OnlyLeft => &mut summary.only_left,
                Status::OnlyRight => &mut summary.only_right,
                Status::LeftNewer
                | Status::RightNewer
                | Status::SizeDiffers
                | Status::ContentsDiffer
                | Status::KindDiffers => &mut summary.different,
                Status::DateDiffers => &mut summary.other_date,
                Status::NotChecked => &mut summary.not_checked,
                Status::Unknown => &mut summary.unknown,
                Status::Ignored => continue,
            };
            *count += 1;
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
    pub not_checked: usize,
    pub unknown: usize,
    /// There may be more than these ([`Comparison::incomplete`]).
    pub incomplete: bool,
}

impl Summary {
    /// The status of a folder on both sides with these items in it. One
    /// difference is enough to know that the contents differ; "same" takes
    /// all of them.
    pub fn folder_status(&self) -> Status {
        if self.only_left + self.only_right + self.different > 0 {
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
