//! Watching a folder for changes (FSEvents on macOS, via `notify`).
//!
//! The callback runs on the watcher's own thread. Keep it cheap: typically it
//! only sends a message to a channel that the UI drains and debounces.

use std::path::{Path, PathBuf};

use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};

/// Watches one folder (not its subfolders) while alive. Drop it to stop.
pub struct DirWatcher {
    _watcher: RecommendedWatcher,
    path: PathBuf,
}

impl DirWatcher {
    /// Start watching `dir`. `on_change` is called for every relevant event
    /// (creation, removal, rename, content or metadata change).
    pub fn new(dir: &Path, on_change: impl Fn() + Send + 'static) -> notify::Result<Self> {
        let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| match res {
            Ok(event) if is_relevant(&event.kind) => on_change(),
            Ok(_) => {}
            Err(err) => log::debug!("watch error: {err}"),
        })?;
        watcher.watch(dir, RecursiveMode::NonRecursive)?;
        Ok(DirWatcher { _watcher: watcher, path: dir.to_path_buf() })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

fn is_relevant(kind: &EventKind) -> bool {
    !matches!(kind, EventKind::Access(_))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;

    #[test]
    fn reports_new_files() {
        let dir = tempfile::tempdir().unwrap();
        // FSEvents reports canonical paths (/private/var/...).
        let path = dir.path().canonicalize().unwrap();
        let (tx, rx) = mpsc::channel();
        let _w = DirWatcher::new(&path, move || {
            let _ = tx.send(());
        })
        .unwrap();
        std::thread::sleep(Duration::from_millis(200));
        std::fs::write(path.join("new.txt"), b"x").unwrap();
        assert!(rx.recv_timeout(Duration::from_secs(5)).is_ok(), "no change reported");
    }
}
