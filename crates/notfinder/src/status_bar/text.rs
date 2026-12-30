//! The status bar's texts (spec 14 "Status bar", spec 40 F12 / F13). Pure.

use std::path::Path;

use nf_core::format::{format_count, format_size};
use nf_i18n::{tf, tr};

/// What is selected, for [`summary`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SelectionCounts {
    pub folders: usize,
    pub files: usize,
    pub file_bytes: u64,
}

/// "N items", or "2 folders, 3 files selected (1.2 MB) of 40" (spec 14).
pub fn summary(total: usize, selected: Option<SelectionCounts>) -> String {
    let Some(sel) = selected.filter(|s| s.folders + s.files > 0) else {
        return format_count(total, tr("item"), tr("items"));
    };
    let count = sel.folders + sel.files;
    if count > 5_000 {
        return tf!("{count} items selected of {total}");
    }
    let mut parts = Vec::new();
    if sel.folders > 0 {
        parts.push(format_count(sel.folders, tr("folder"), tr("folders")));
    }
    if sel.files > 0 {
        parts.push(format_count(sel.files, tr("file"), tr("files")));
    }
    let size = if sel.file_bytes > 0 {
        format!(" ({})", format_size(sel.file_bytes))
    } else {
        String::new()
    };
    tf!("{} selected{size} of {total}", parts.join(", "))
}

/// What follows the item count when nothing is selected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FolderExtra {
    /// Count only (size unknown, too large, remote, root not read yet).
    None,
    /// F12: the total size of everything below the folder.
    Total(u64),
    /// F13: at a drive's root, the space available and the capacity.
    Space { available: u64, total: u64 },
}

/// "12 items", "3 items, 2.5 MB", "16 items, 7.7 GB available of 494.4 GB".
pub fn folder_status(count: usize, extra: FolderExtra) -> String {
    let items = format_count(count, tr("item"), tr("items"));
    match extra {
        FolderExtra::None => items,
        FolderExtra::Total(bytes) => format!("{items}, {}", format_size(bytes)),
        FolderExtra::Space { available, total } => tf!(
            "{items}, {} available of {}",
            format_size(available),
            format_size(total)
        ),
    }
}

/// "✂ 3 items to move" (the cut indicator).
pub fn cut_pill(count: usize) -> String {
    tf!("✂ {} to move", format_count(count, tr("item"), tr("items")))
}

/// Folders that may be a drive's root (no I/O): `/` and the direct
/// children of `/Volumes`. Confirmed with `statfs` in the background.
pub fn is_root_candidate(path: &Path) -> bool {
    path == Path::new("/") || path.parent() == Some(Path::new("/Volumes"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summaries() {
        assert_eq!(summary(1, None), "1 item");
        assert_eq!(summary(40, None), "40 items");
        let sel = SelectionCounts {
            folders: 2,
            files: 3,
            file_bytes: 1_200_000,
        };
        assert_eq!(
            summary(40, Some(sel)),
            "2 folders, 3 files selected (1.2 MB) of 40"
        );
        let one = SelectionCounts {
            folders: 1,
            files: 0,
            file_bytes: 0,
        };
        assert_eq!(summary(12, Some(one)), "1 folder selected of 12");
        let files = SelectionCounts {
            folders: 0,
            files: 3,
            file_bytes: 12,
        };
        assert_eq!(summary(3, Some(files)), "3 files selected (12 B) of 3");
        let many = SelectionCounts {
            folders: 0,
            files: 6000,
            file_bytes: 0,
        };
        assert_eq!(summary(9000, Some(many)), "6000 items selected of 9000");
    }

    #[test]
    fn folder_totals_and_space() {
        assert_eq!(
            folder_status(3, FolderExtra::Total(2_500_000)),
            "3 items, 2.5 MB"
        );
        assert_eq!(folder_status(1, FolderExtra::None), "1 item");
        assert_eq!(folder_status(5, FolderExtra::None), "5 items");
        assert_eq!(
            folder_status(
                4,
                FolderExtra::Space {
                    available: 7_700_000_000,
                    total: 494_400_000_000
                }
            ),
            "4 items, 7.7 GB available of 494.4 GB"
        );
        assert_eq!(cut_pill(1), "✂ 1 item to move");
        assert_eq!(cut_pill(3), "✂ 3 items to move");
    }

    #[test]
    fn root_candidates() {
        assert!(is_root_candidate(Path::new("/")));
        assert!(is_root_candidate(Path::new("/Volumes/STICK")));
        assert!(!is_root_candidate(Path::new("/Volumes/STICK/photos")));
        assert!(!is_root_candidate(Path::new("/Users")));
        assert!(!is_root_candidate(Path::new("/Volumes")));
    }
}
