//! Search hits as listing entries, for the "Search: q" results tab
//! (spec 40 F19).

use std::path::PathBuf;

use nf_core::Entry;
use rayon::prelude::*;

/// Split a path into its folder and file name: `Users/me/a.txt` gives
/// (`Users/me`, `a.txt`); a bare name has an empty folder.
pub fn split_folder_name(path: &str) -> (&str, &str) {
    match path.rfind('/') {
        Some(0) => ("/", &path[1..]),
        Some(i) => (&path[..i], &path[i + 1..]),
        None => ("", path),
    }
}

/// One entry per hit, named by its file name and keeping the full path,
/// with size and dates read now. Hits that no longer exist (a stale index)
/// are dropped; the order is kept. Blocks.
pub fn entries_for_paths(paths: &[PathBuf]) -> Vec<Entry> {
    paths
        .par_iter()
        .filter_map(|path| nf_core::listing::stat_entry(path).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splitting() {
        assert_eq!(split_folder_name("Users/me/a.txt"), ("Users/me", "a.txt"));
        assert_eq!(split_folder_name("a.txt"), ("", "a.txt"));
        assert_eq!(split_folder_name("/a.txt"), ("/", "a.txt"));
    }

    #[test]
    fn entries_keep_order_and_drop_vanished() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("b.txt"), b"hello").unwrap();
        std::fs::write(dir.path().join("a.txt"), b"hi").unwrap();
        let paths = vec![
            dir.path().join("b.txt"),
            dir.path().join("gone.txt"),
            dir.path().join("a.txt"),
        ];
        let entries = entries_for_paths(&paths);
        let names: Vec<_> = entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, vec!["b.txt", "a.txt"]);
        assert_eq!(entries[0].path, dir.path().join("b.txt"));
        assert_eq!(entries[0].size, Some(5));
        assert!(entries[0].modified.is_some());
    }
}
