//! Where NotFinder keeps its files: `~/Library/Application Support/NotFinder/`.
//!
//! Set `NOTFINDER_SUPPORT_DIR` to use another folder (handy for testing).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// The support folder. It is created lazily by whoever writes to it.
pub fn support_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("NOTFINDER_SUPPORT_DIR").filter(|d| !d.is_empty()) {
        return PathBuf::from(dir);
    }
    nf_core::places::home_dir().join("Library/Application Support/NotFinder")
}

pub fn prefs_file() -> PathBuf {
    support_dir().join("prefs.json")
}

pub fn theme_file() -> PathBuf {
    support_dir().join("theme.json")
}

pub fn keymap_file() -> PathBuf {
    support_dir().join("keymap.json")
}

#[allow(dead_code)] // used by session restore (spec 11)
pub fn session_file() -> PathBuf {
    support_dir().join("session.json")
}

/// Write `contents` to `path` atomically (temp file + rename), creating the
/// folder if needed. Blocks: call it from a background task.
pub fn write_atomic(path: &std::path::Path, contents: &[u8]) -> std::io::Result<()> {
    let lock = write_lock(path);
    let _one = lock.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, contents)?;
    std::fs::rename(&tmp, path)
}

/// One write of `path` at a time: two would share its temp file. Other files
/// don't wait for it, as it may lead to a slow share (linked bookmarks).
fn write_lock(path: &std::path::Path) -> Arc<Mutex<()>> {
    static LOCKS: Mutex<BTreeMap<PathBuf, Arc<Mutex<()>>>> = Mutex::new(BTreeMap::new());
    let mut locks = LOCKS.lock().unwrap_or_else(|e| e.into_inner());
    locks.entry(path.to_path_buf()).or_default().clone()
}

/// Read and parse a JSON file. A missing file gives `None`; a broken one is
/// logged and also gives `None`, so callers fall back to their defaults.
pub fn read_json<T: serde::de::DeserializeOwned>(path: &std::path::Path) -> Option<T> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        Err(e) => {
            log::warn!("can't read {}: {e}; using defaults", path.display());
            return None;
        }
    };
    match serde_json::from_str(&text) {
        Ok(value) => Some(value),
        Err(e) => {
            log::warn!("broken {}: {e}; using defaults", path.display());
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_file_can_be_written_from_several_threads() {
        let dir = crate::scripts::testdir::TestDir::new("write-atomic");
        let file = dir.path().join("visits.txt");
        std::thread::scope(|scope| {
            for n in 0..8 {
                let file = &file;
                scope.spawn(move || {
                    for _ in 0..50 {
                        write_atomic(file, format!("{n}").repeat(100).as_bytes()).unwrap();
                    }
                });
            }
        });
        let text = std::fs::read_to_string(&file).unwrap();
        assert_eq!(text, text[..1].repeat(100));
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
