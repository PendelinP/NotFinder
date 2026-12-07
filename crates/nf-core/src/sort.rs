//! Sorting and filtering a listing into the order shown on screen.

use std::cmp::Ordering;

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

use crate::entry::Entry;
use crate::natural::natural_cmp;

/// What a listing is sorted by. Add a variant here and a comparison arm in
/// [`compare_key`] to support a new column.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SortKey {
    #[default]
    Name,
    DateModified,
    DateCreated,
    Size,
    Kind,
}

impl SortKey {
    /// The direction a column starts in when first clicked (Finder sorts
    /// dates and sizes newest/largest first).
    pub fn natural_direction(self) -> SortDirection {
        match self {
            SortKey::Name | SortKey::Kind => SortDirection::Ascending,
            SortKey::DateModified | SortKey::DateCreated | SortKey::Size => SortDirection::Descending,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            SortKey::Name => "Name",
            SortKey::DateModified => "Date Modified",
            SortKey::DateCreated => "Date Created",
            SortKey::Size => "Size",
            SortKey::Kind => "Kind",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SortDirection {
    #[default]
    Ascending,
    Descending,
}

impl SortDirection {
    pub fn reversed(self) -> Self {
        match self {
            SortDirection::Ascending => SortDirection::Descending,
            SortDirection::Descending => SortDirection::Ascending,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default)]
pub struct SortSpec {
    pub key: SortKey,
    pub direction: SortDirection,
    /// Keep folders above files regardless of key and direction.
    pub folders_first: bool,
}

impl Default for SortSpec {
    fn default() -> Self {
        SortSpec { key: SortKey::Name, direction: SortDirection::Ascending, folders_first: true }
    }
}

impl SortSpec {
    /// The spec after clicking a column header: the same column flips the
    /// direction, another column starts in its natural direction.
    pub fn clicked(self, key: SortKey) -> Self {
        let direction = if self.key == key { self.direction.reversed() } else { key.natural_direction() };
        SortSpec { key, direction, ..self }
    }
}

/// Compare two entries under `spec`.
pub fn compare(a: &Entry, b: &Entry, spec: &SortSpec) -> Ordering {
    if spec.folders_first {
        let group = b.is_navigable_dir().cmp(&a.is_navigable_dir());
        if group != Ordering::Equal {
            return group;
        }
    }
    let ord = compare_key(a, b, spec.key).then_with(|| natural_cmp(&a.name, &b.name));
    match spec.direction {
        SortDirection::Ascending => ord,
        SortDirection::Descending => ord.reverse(),
    }
}

fn compare_key(a: &Entry, b: &Entry, key: SortKey) -> Ordering {
    match key {
        SortKey::Name => Ordering::Equal,
        SortKey::DateModified => a.modified.cmp(&b.modified),
        SortKey::DateCreated => a.created.cmp(&b.created),
        // Folders have no size: they count as smaller than any file.
        SortKey::Size => a.size.cmp(&b.size),
        SortKey::Kind => natural_cmp(&a.kind, &b.kind),
    }
}

/// How to turn raw entries into the visible rows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Arrangement {
    pub sort: SortSpec,
    pub show_hidden: bool,
}

/// Filter and sort `entries`, returning indices into `entries` in display
/// order. `extra` can filter further (for example the filter bar).
pub fn arrange(
    entries: &[Entry],
    arrangement: &Arrangement,
    extra: Option<&(dyn Fn(&Entry) -> bool + Sync)>,
) -> Vec<u32> {
    let mut order: Vec<u32> = (0..entries.len() as u32)
        .filter(|&i| {
            let e = &entries[i as usize];
            (arrangement.show_hidden || !e.is_hidden) && extra.is_none_or(|f| f(e))
        })
        .collect();
    let cmp = |a: &u32, b: &u32| compare(&entries[*a as usize], &entries[*b as usize], &arrangement.sort);
    if order.len() > 20_000 {
        order.par_sort_by(cmp);
    } else {
        order.sort_by(cmp);
    }
    order
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, SystemTime};

    fn file(name: &str, size: u64, age_secs: u64) -> Entry {
        let mut e = Entry::synthetic(name, false);
        e.size = Some(size);
        e.modified = Some(SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000 - age_secs));
        e
    }

    fn dir(name: &str) -> Entry {
        Entry::synthetic(name, true)
    }

    fn names(entries: &[Entry], order: &[u32]) -> Vec<String> {
        order.iter().map(|&i| entries[i as usize].name.clone()).collect()
    }

    fn arranged(entries: &[Entry], sort: SortSpec) -> Vec<String> {
        let order = arrange(entries, &Arrangement { sort, show_hidden: true }, None);
        names(entries, &order)
    }

    #[test]
    fn name_sort_is_natural_with_folders_first() {
        let entries = vec![file("b10", 1, 1), dir("zeta"), file("b2", 1, 1), dir("Alpha")];
        assert_eq!(arranged(&entries, SortSpec::default()), vec!["Alpha", "zeta", "b2", "b10"]);
    }

    #[test]
    fn folders_first_holds_when_descending() {
        let entries = vec![file("a", 1, 1), dir("d"), file("c", 1, 1)];
        let spec = SortSpec { direction: SortDirection::Descending, ..SortSpec::default() };
        assert_eq!(arranged(&entries, spec), vec!["d", "c", "a"]);
    }

    #[test]
    fn folders_mixed_in_when_disabled() {
        let entries = vec![file("a", 1, 1), dir("b"), file("c", 1, 1)];
        let spec = SortSpec { folders_first: false, ..SortSpec::default() };
        assert_eq!(arranged(&entries, spec), vec!["a", "b", "c"]);
    }

    #[test]
    fn size_and_date() {
        let entries = vec![file("small", 10, 5), file("big", 1000, 50), file("mid", 100, 1)];
        let by_size = SortSpec { key: SortKey::Size, direction: SortDirection::Descending, folders_first: true };
        assert_eq!(arranged(&entries, by_size), vec!["big", "mid", "small"]);
        let by_date = SortSpec { key: SortKey::DateModified, direction: SortDirection::Descending, folders_first: true };
        assert_eq!(arranged(&entries, by_date), vec!["mid", "small", "big"]);
    }

    #[test]
    fn kind_then_name() {
        let mut a = file("z.png", 1, 1);
        a.kind = "PNG image".into();
        let mut b = file("a.txt", 1, 1);
        b.kind = "Plain Text".into();
        let mut c = file("b.png", 1, 1);
        c.kind = "PNG image".into();
        let spec = SortSpec { key: SortKey::Kind, ..SortSpec::default() };
        // "Plain Text" sorts before "PNG image" (case-insensitive).
        assert_eq!(arranged(&[a, b, c], spec), vec!["a.txt", "b.png", "z.png"]);
    }

    #[test]
    fn hidden_files_are_filtered() {
        let entries = vec![file(".secret", 1, 1), file("visible", 1, 1)];
        let order = arrange(&entries, &Arrangement { sort: SortSpec::default(), show_hidden: false }, None);
        assert_eq!(names(&entries, &order), vec!["visible"]);
    }

    #[test]
    fn extra_filter() {
        let entries = vec![file("apple", 1, 1), file("banana", 1, 1)];
        let only_b = |e: &Entry| e.name.starts_with('b');
        let order = arrange(&entries, &Arrangement::default(), Some(&only_b));
        assert_eq!(names(&entries, &order), vec!["banana"]);
    }

    #[test]
    fn header_clicks() {
        let spec = SortSpec::default();
        let again = spec.clicked(SortKey::Name);
        assert_eq!(again.direction, SortDirection::Descending);
        let date = again.clicked(SortKey::DateModified);
        assert_eq!(date.key, SortKey::DateModified);
        assert_eq!(date.direction, SortDirection::Descending);
        assert!(date.folders_first);
    }

    #[test]
    fn large_listing_sorts_in_parallel() {
        let entries: Vec<Entry> = (0..50_000).rev().map(|i| file(&format!("f{i}"), i, 0)).collect();
        let order = arrange(&entries, &Arrangement { sort: SortSpec::default(), show_hidden: true }, None);
        assert_eq!(entries[order[0] as usize].name, "f0");
        assert_eq!(entries[order[49_999] as usize].name, "f49999");
    }
}
