//! What the duplicates list shows (F29 "The list"), as plain data: a header
//! row per set followed by a row per copy, the texts of those rows, which
//! columns fit, and the question asked before every copy of a file would
//! go to the Trash.

use std::path::Path;

use nf_core::duplicates::DuplicateSet;
use nf_core::format::{format_count, format_size};
use nf_i18n::{tf, tr};

/// One row of the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    /// The header of set `0`.
    Set(usize),
    /// Copy `file` of set `set`.
    Copy { set: usize, file: usize },
}

/// The rows for `sets`, in their order.
pub fn lines_for(sets: &[DuplicateSet]) -> Vec<Line> {
    let mut lines = Vec::with_capacity(sets.iter().map(|s| s.files.len() + 1).sum());
    for (set, s) in sets.iter().enumerate() {
        lines.push(Line::Set(set));
        lines.extend((0..s.files.len()).map(|file| Line::Copy { set, file }));
    }
    lines
}

/// "3 copies · 12.4 MB each · 24.8 MB to free".
pub fn set_summary(set: &DuplicateSet) -> String {
    tf!(
        "{} · {} each · {} to free",
        format_count(set.files.len(), tr("copy"), tr("copies")),
        format_size(set.len),
        format_size(set.wasted())
    )
}

/// Where a copy is: its folder relative to the searched `root`, or the
/// searched folder's own name for copies directly in it.
pub fn place(path: &Path, root: &Path, root_name: &str) -> String {
    match path.parent().and_then(|p| p.strip_prefix(root).ok()) {
        Some(rel) if !rel.as_os_str().is_empty() => rel.to_string_lossy().into_owned(),
        Some(_) => root_name.to_string(),
        None => path
            .parent()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default(),
    }
}

/// Which columns a list `width` px wide shows (0 = not measured: all):
/// `(where, date modified)`.
pub fn columns_for(width: f32) -> (bool, bool) {
    if width <= 0.0 {
        return (true, true);
    }
    (width >= 420.0, width >= 600.0)
}

/// Padding at each end of a row.
pub const PADDING: f32 = 10.0;
/// Between two columns.
pub const GAP: f32 = 10.0;
/// How far a copy's row is indented under its set's header.
pub const INDENT: f32 = 18.0;
pub const DATE_W: f32 = 140.0;

/// How wide Where is in a list `width` px wide, which shares with Name what
/// the date leaves; 0 while the list isn't measured.
pub fn where_width(width: f32) -> f32 {
    if width <= 0.0 {
        return 0.0;
    }
    let date = if columns_for(width).1 {
        GAP + DATE_W
    } else {
        0.0
    };
    (width - 2.0 * PADDING - GAP - INDENT - date) / 2.0
}

/// The question before moving every copy of `count` sets to the Trash;
/// `name` names the set when there is one.
pub fn whole_sets_question(count: usize, name: Option<&str>) -> String {
    match (count, name) {
        (1, Some(name)) => tf!("Move every copy of “{name}” to the Trash?"),
        _ => tf!(
            "Move every copy of {} to the Trash?",
            format_count(count, tr("file"), tr("files"))
        ),
    }
}

/// The line under that question.
pub const WHOLE_SETS_HINT: &str = "No copy would be left outside the Trash. Undo puts them back.";

#[cfg(test)]
mod tests {
    use super::*;
    use nf_core::duplicates::DupFile;
    use std::path::PathBuf;

    fn set(len: u64, paths: &[&str]) -> DuplicateSet {
        DuplicateSet {
            len,
            files: paths
                .iter()
                .map(|p| DupFile {
                    path: PathBuf::from(p),
                    modified: 0,
                })
                .collect(),
        }
    }

    #[test]
    fn a_header_then_the_copies() {
        let sets = vec![set(10, &["/a", "/b", "/c"]), set(5, &["/d", "/e"])];
        assert_eq!(
            lines_for(&sets),
            vec![
                Line::Set(0),
                Line::Copy { set: 0, file: 0 },
                Line::Copy { set: 0, file: 1 },
                Line::Copy { set: 0, file: 2 },
                Line::Set(1),
                Line::Copy { set: 1, file: 0 },
                Line::Copy { set: 1, file: 1 },
            ]
        );
        assert!(lines_for(&[]).is_empty());
    }

    #[test]
    fn row_texts() {
        let s = set(2_000_000, &["/u/a.mov", "/u/x/a.mov", "/u/y/a.mov"]);
        assert_eq!(set_summary(&s), "3 copies · 2.0 MB each · 4.0 MB to free");
        let root = Path::new("/u/me");
        assert_eq!(place(Path::new("/u/me/a.jpg"), root, "me"), "me");
        assert_eq!(
            place(Path::new("/u/me/Pictures/2024/a.jpg"), root, "me"),
            "Pictures/2024"
        );
        assert_eq!(
            place(Path::new("/elsewhere/a.jpg"), root, "me"),
            "/elsewhere"
        );
    }

    #[test]
    fn narrow_lists_drop_columns() {
        assert_eq!(columns_for(0.0), (true, true));
        assert_eq!(columns_for(700.0), (true, true));
        assert_eq!(columns_for(500.0), (true, false));
        assert_eq!(columns_for(300.0), (false, false));
    }

    #[test]
    fn where_shares_the_room_with_name() {
        assert_eq!(where_width(0.0), 0.0);
        // Name (with its indent), Where, and the date with it.
        assert_eq!(where_width(500.0), (500.0 - 48.0) / 2.0);
        assert_eq!(where_width(700.0), (700.0 - 48.0 - 150.0) / 2.0);
    }

    #[test]
    fn whole_set_questions() {
        assert_eq!(
            whole_sets_question(1, Some("IMG_1.jpg")),
            "Move every copy of “IMG_1.jpg” to the Trash?"
        );
        assert_eq!(
            whole_sets_question(3, None),
            "Move every copy of 3 files to the Trash?"
        );
    }
}
