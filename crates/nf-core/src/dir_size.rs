//! Total size of a folder tree, walked with a cap so a huge tree (or a whole
//! disk) can't keep a worker busy forever.
//!
//! Used for folder totals in the listing's Size column, the status bar's
//! folder size, and package sizes. Blocking: call it off the UI thread.

use std::fs;
use std::io;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

/// The default cap on the number of entries one walk visits.
pub const DEFAULT_WALK_CAP: usize = 400_000;

/// Result of [`dir_size`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DirSize {
    /// Sum of the logical sizes of every file in the tree.
    Exact { bytes: u64, entries: usize },
    /// The tree has more entries than the cap allowed; no total is known.
    TooLarge,
    /// The walk was cancelled.
    Cancelled,
}

impl DirSize {
    /// The byte total, if one is known.
    pub fn bytes(self) -> Option<u64> {
        match self {
            DirSize::Exact { bytes, .. } => Some(bytes),
            _ => None,
        }
    }
}

/// Sum the sizes of all files below `root` (recursively, not following
/// symlinks; a symlink counts as its own small size). Folders that can't be
/// read are skipped. Stops early with [`DirSize::TooLarge`] after `cap`
/// entries and with [`DirSize::Cancelled`] once `cancel` becomes true.
///
/// `root` itself must be a readable folder, otherwise its error is returned.
pub fn dir_size(root: &Path, cap: usize, cancel: &AtomicBool) -> io::Result<DirSize> {
    let mut bytes = 0u64;
    let mut entries = 0usize;
    let mut stack = vec![root.to_path_buf()];
    let mut first = true;
    while let Some(dir) = stack.pop() {
        if cancel.load(Ordering::Relaxed) {
            return Ok(DirSize::Cancelled);
        }
        let read = match fs::read_dir(&dir) {
            Ok(read) => read,
            Err(err) if first => return Err(err),
            Err(_) => continue,
        };
        first = false;
        for entry in read.flatten() {
            entries += 1;
            if entries > cap {
                return Ok(DirSize::TooLarge);
            }
            let Ok(meta) = entry.metadata() else { continue };
            if meta.is_dir() {
                stack.push(entry.path());
            } else {
                bytes = bytes.saturating_add(meta.len());
            }
        }
    }
    Ok(DirSize::Exact { bytes, entries })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("nf-dir-size-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn sums_nested_files() {
        let root = tmp("sum");
        fs::write(root.join("a"), vec![0u8; 100]).unwrap();
        fs::create_dir(root.join("sub")).unwrap();
        fs::write(root.join("sub/b"), vec![0u8; 50]).unwrap();
        let never = AtomicBool::new(false);
        assert_eq!(
            dir_size(&root, 100, &never).unwrap(),
            DirSize::Exact {
                bytes: 150,
                entries: 3
            }
        );
        assert_eq!(dir_size(&root, 2, &never).unwrap(), DirSize::TooLarge);
        let cancelled = AtomicBool::new(true);
        assert_eq!(
            dir_size(&root, 100, &cancelled).unwrap(),
            DirSize::Cancelled
        );
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn missing_root_is_an_error() {
        let never = AtomicBool::new(false);
        assert!(dir_size(Path::new("/does/not/exist/nf"), 10, &never).is_err());
    }
}
