//! A process-wide log of which watched folders changed, so caches (folder
//! totals, file info) can tell whether what they computed is still valid
//! (spec 17 "Event handling": a change drops the cached size of the path
//! and all its ancestors).
//!
//! Usage: remember [`epoch`] when you start computing something about a
//! folder; later, [`changed_since`]`(folder, that_epoch)` says whether the
//! folder or anything watched below it changed meanwhile.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

struct Log {
    epoch: u64,
    /// Folder → epoch of its latest change.
    changed: HashMap<PathBuf, u64>,
}

fn log() -> &'static Mutex<Log> {
    static LOG: OnceLock<Mutex<Log>> = OnceLock::new();
    LOG.get_or_init(|| {
        Mutex::new(Log {
            epoch: 0,
            changed: HashMap::new(),
        })
    })
}

/// The current epoch. Take it before you start reading a folder.
pub fn epoch() -> u64 {
    log().lock().map(|l| l.epoch).unwrap_or(0)
}

/// Record that `folder`'s direct entries changed (called by the watchers;
/// call it after your own file operations too).
pub fn note_change(folder: &Path) {
    if let Ok(mut log) = log().lock() {
        log.epoch += 1;
        let epoch = log.epoch;
        log.changed.insert(folder.to_path_buf(), epoch);
    }
}

/// Whether `root` or a recorded folder below it changed after `since`.
pub fn changed_since(root: &Path, since: u64) -> bool {
    let Ok(log) = log().lock() else {
        return false;
    };
    log.epoch > since
        && log
            .changed
            .iter()
            .any(|(path, &at)| at > since && path.starts_with(root))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_reach_ancestors_only() {
        let start = epoch();
        let root = Path::new("/nf-test-changes/a");
        assert!(!changed_since(root, start));
        note_change(Path::new("/nf-test-changes/a/b/c"));
        assert!(changed_since(root, start));
        assert!(changed_since(Path::new("/nf-test-changes/a/b"), start));
        assert!(!changed_since(Path::new("/nf-test-changes/a/b/c/d"), start));
        assert!(!changed_since(Path::new("/nf-test-changes/x"), start));
        let later = epoch();
        assert!(!changed_since(root, later));
    }
}
