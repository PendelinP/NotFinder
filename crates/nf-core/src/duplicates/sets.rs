//! What a duplicate search finds (F29): sets of files with the same
//! contents, the rules of Select Duplicates, and what happens to the sets
//! when copies go to the Trash.

use std::cmp::Reverse;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// One copy in a set.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DupFile {
    pub path: PathBuf,
    /// Modification time, seconds since 1970 (0: unknown).
    pub modified: i64,
}

/// Files with the same contents: at least two copies, in path order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DuplicateSet {
    /// Each copy's length in bytes.
    pub len: u64,
    pub files: Vec<DupFile>,
}

impl DuplicateSet {
    /// What moving all copies but one to the Trash would free.
    pub fn wasted(&self) -> u64 {
        self.len
            .saturating_mul(self.files.len().saturating_sub(1) as u64)
    }

    /// The name the set goes by: the shortest of its copies' names
    /// ("photo.jpg" rather than "photo (1).jpg" or "photo copy.jpg").
    pub fn name(&self) -> String {
        self.files
            .iter()
            .map(|f| crate::entry::display_name(&f.path))
            .min_by_key(|name| name.chars().count())
            .unwrap_or_default()
    }
}

/// The sets that free the most space first; then larger files, then by
/// the first copy's path.
pub fn sort_sets(sets: &mut [DuplicateSet]) {
    sets.sort_by(|a, b| {
        b.wasted()
            .cmp(&a.wasted())
            .then(b.len.cmp(&a.len))
            .then_with(|| a.files[0].path.cmp(&b.files[0].path))
    });
}

/// What a search found, for its header.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Totals {
    pub sets: usize,
    pub files: usize,
    /// Bytes all copies but one of each set take.
    pub wasted: u64,
}

pub fn totals(sets: &[DuplicateSet]) -> Totals {
    Totals {
        sets: sets.len(),
        files: sets.iter().map(|s| s.files.len()).sum(),
        wasted: sets.iter().map(DuplicateSet::wasted).sum(),
    }
}

/// Which copy of each set Select Duplicates keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keep {
    /// The earliest modified copy (the original).
    Oldest,
    /// The latest modified copy.
    Newest,
    /// The copy nearest the searched folder: fewest folders deep, then the
    /// shortest name.
    ShortestPath,
}

/// Ties: fewest folders deep, then the shortest name, then the path that
/// sorts first.
fn nearness(file: &DupFile) -> (usize, usize, &Path) {
    let name = file
        .path
        .file_name()
        .map(|n| n.to_string_lossy().chars().count())
        .unwrap_or(0);
    (file.path.components().count(), name, &file.path)
}

/// The index of the copy `keep` keeps in `set`.
pub fn kept(set: &DuplicateSet, keep: Keep) -> usize {
    let files = set.files.iter().enumerate();
    let best = match keep {
        Keep::Oldest => {
            files.min_by(|(_, a), (_, b)| (a.modified, nearness(a)).cmp(&(b.modified, nearness(b))))
        }
        Keep::Newest => files.min_by(|(_, a), (_, b)| {
            (Reverse(a.modified), nearness(a)).cmp(&(Reverse(b.modified), nearness(b)))
        }),
        Keep::ShortestPath => files.min_by(|(_, a), (_, b)| nearness(a).cmp(&nearness(b))),
    };
    best.map(|(i, _)| i).unwrap_or(0)
}

/// Select Duplicates: every copy but the one `keep` keeps, set by set.
pub fn select_duplicates(sets: &[DuplicateSet], keep: Keep) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for set in sets {
        let kept = kept(set, keep);
        out.extend(
            set.files
                .iter()
                .enumerate()
                .filter(|(i, _)| *i != kept)
                .map(|(_, f)| f.path.clone()),
        );
    }
    out
}

/// Take `gone` out of the sets; a set left with one copy goes too. Returns
/// whether anything changed.
pub fn remove_paths(sets: &mut Vec<DuplicateSet>, gone: &HashSet<PathBuf>) -> bool {
    if gone.is_empty() {
        return false;
    }
    let mut changed = false;
    for set in sets.iter_mut() {
        let before = set.files.len();
        set.files.retain(|f| !gone.contains(&f.path));
        changed |= set.files.len() != before;
    }
    sets.retain(|s| s.files.len() >= 2);
    changed
}

/// How many sets have every copy in `selected` (moving them to the Trash
/// would leave nothing of those files).
pub fn whole_sets(sets: &[DuplicateSet], selected: &HashSet<PathBuf>) -> usize {
    if selected.is_empty() {
        return 0;
    }
    sets.iter()
        .filter(|s| s.files.iter().all(|f| selected.contains(&f.path)))
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(len: u64, files: &[(&str, i64)]) -> DuplicateSet {
        DuplicateSet {
            len,
            files: files
                .iter()
                .map(|(p, m)| DupFile {
                    path: PathBuf::from(p),
                    modified: *m,
                })
                .collect(),
        }
    }

    #[test]
    fn wasted_bytes_and_order() {
        let small_many = set(10, &[("/a/1", 0), ("/a/2", 0), ("/a/3", 0), ("/a/4", 0)]);
        let big_pair = set(100, &[("/b/1", 0), ("/b/2", 0)]);
        let tie = set(30, &[("/c/1", 0), ("/c/2", 0)]);
        assert_eq!(small_many.wasted(), 30);
        assert_eq!(big_pair.wasted(), 100);
        let mut sets = vec![small_many.clone(), tie.clone(), big_pair.clone()];
        sort_sets(&mut sets);
        // 100 first; 30 and 30 tie on wasted bytes, the larger files first.
        assert_eq!(sets, vec![big_pair, tie, small_many]);
        let t = totals(&sets);
        assert_eq!((t.sets, t.files, t.wasted), (3, 8, 160));
        assert_eq!(sets[0].name(), "1");
    }

    #[test]
    fn select_duplicates_keeps_one_per_set() {
        let photos = set(
            5,
            &[
                ("/u/Backup/old/photo copy.jpg", 300),
                ("/u/Pictures/photo.jpg", 200),
                ("/u/Downloads/photo (1).jpg", 100),
            ],
        );
        assert_eq!(kept(&photos, Keep::Oldest), 2);
        assert_eq!(kept(&photos, Keep::Newest), 0);
        assert_eq!(kept(&photos, Keep::ShortestPath), 1);
        assert_eq!(photos.name(), "photo.jpg");
        let selected = select_duplicates(std::slice::from_ref(&photos), Keep::ShortestPath);
        assert_eq!(
            selected,
            vec![
                PathBuf::from("/u/Backup/old/photo copy.jpg"),
                PathBuf::from("/u/Downloads/photo (1).jpg"),
            ]
        );
    }

    #[test]
    fn ties_go_to_the_shortest_path() {
        let same_time = set(
            5,
            &[("/u/a/b/x.pdf", 7), ("/u/x.pdf", 7), ("/u/a/x.pdf", 7)],
        );
        assert_eq!(kept(&same_time, Keep::Oldest), 1);
        assert_eq!(kept(&same_time, Keep::Newest), 1);
        let same_depth = set(5, &[("/u/b/report.pdf", 1), ("/u/a/report.pdf", 1)]);
        assert_eq!(kept(&same_depth, Keep::ShortestPath), 1);
    }

    #[test]
    fn removals_drop_lone_copies() {
        let mut sets = vec![
            set(5, &[("/a", 0), ("/b", 0), ("/c", 0)]),
            set(5, &[("/d", 0), ("/e", 0)]),
        ];
        let gone: HashSet<PathBuf> = [PathBuf::from("/a"), PathBuf::from("/d")].into();
        assert!(remove_paths(&mut sets, &gone));
        assert_eq!(sets, vec![set(5, &[("/b", 0), ("/c", 0)])]);
        assert!(!remove_paths(&mut sets, &gone));
        assert!(!remove_paths(&mut sets, &HashSet::new()));
    }

    #[test]
    fn whole_sets_are_counted() {
        let sets = vec![
            set(5, &[("/a", 0), ("/b", 0)]),
            set(5, &[("/c", 0), ("/d", 0), ("/e", 0)]),
        ];
        let some: HashSet<PathBuf> = ["/a", "/c", "/d"].iter().map(PathBuf::from).collect();
        assert_eq!(whole_sets(&sets, &some), 0);
        let all_of_one: HashSet<PathBuf> = ["/a", "/b", "/c"].iter().map(PathBuf::from).collect();
        assert_eq!(whole_sets(&sets, &all_of_one), 1);
        assert_eq!(whole_sets(&sets, &HashSet::new()), 0);
    }
}
