//! Watching a folder for changes (spec 17).
//!
//! * [`FolderWatch`] is what views use: it picks FSEvents, polling or both
//!   for a folder (network volumes are polled, cloud folders are watched
//!   and polled, everything else uses FSEvents) and calls you back on a
//!   change. One per on-screen folder (a pane's active tab, a Column-view
//!   column).
//! * [`DirWatcher`] is the plain FSEvents watcher underneath.
//! * [`TreeWatch`] watches a folder with everything below it.
//! * [`changes`] logs which folders changed, for cache invalidation.
//!
//! Callbacks run on a watcher or polling thread. Keep them cheap: typically
//! they only send a message to a channel that the UI drains and debounces.

pub mod changes;
pub mod poll;
mod tree;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};

pub use poll::{plan_for, signature, Signature, WatchPlan};
pub use tree::{TreeChange, TreeWatch};

/// How often polled folders are checked.
pub const POLL_INTERVAL: Duration = Duration::from_secs(1);

/// Watches one folder (not its subfolders) while alive. Drop it to stop.
pub struct DirWatcher {
    _watcher: RecommendedWatcher,
    path: PathBuf,
}

impl DirWatcher {
    /// Start watching `dir`. `on_change` is called for every relevant event
    /// (creation, removal, rename, content or metadata change).
    pub fn new(dir: &Path, on_change: impl Fn() + Send + 'static) -> notify::Result<Self> {
        let mut watcher =
            notify::recommended_watcher(move |res: notify::Result<notify::Event>| match res {
                Ok(event) if is_relevant(&event) => on_change(),
                Ok(_) => {}
                Err(err) => log::debug!("watch error: {err}"),
            })?;
        watcher.watch(dir, RecursiveMode::NonRecursive)?;
        Ok(DirWatcher {
            _watcher: watcher,
            path: dir.to_path_buf(),
        })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// Keeps one on-screen folder up to date while alive: FSEvents, polling
/// or both, as [`plan_for`] decides. Drop it to stop.
pub struct FolderWatch {
    _events: Option<DirWatcher>,
    stop: Arc<AtomicBool>,
    plan: WatchPlan,
}

impl FolderWatch {
    /// Start watching `dir` (spelled as the user navigated to it).
    /// `on_change` runs on a background thread for every change.
    ///
    /// Blocking (`statfs`, `canonicalize`, the first signature): call it off
    /// the UI thread. If FSEvents can't be started the folder is polled.
    pub fn new(dir: &Path, on_change: impl Fn() + Send + Sync + 'static) -> Self {
        let home = crate::places::home_dir();
        let canonical = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
        let mut plan = plan_for(dir, &home);
        if plan == WatchPlan::LOCAL && canonical != dir {
            plan = plan_for(&canonical, &home);
        }
        let (given, real) = (dir.to_path_buf(), canonical.clone());
        let notify: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
            changes::note_change(&given);
            if real != given {
                changes::note_change(&real);
            }
            on_change();
        });
        let events = if plan.events {
            let notify = notify.clone();
            // FSEvents reports canonical paths; watch the folder under that name.
            match DirWatcher::new(&canonical, move || notify()) {
                Ok(watcher) => Some(watcher),
                Err(e) => {
                    log::debug!("can't watch {}: {e}; polling instead", dir.display());
                    plan.poll = true;
                    None
                }
            }
        } else {
            None
        };
        let stop = Arc::new(AtomicBool::new(false));
        if plan.poll {
            spawn_poller(dir.to_path_buf(), plan.hash_names, stop.clone(), notify);
        }
        FolderWatch {
            _events: events,
            stop,
            plan,
        }
    }

    /// How the folder is watched.
    pub fn plan(&self) -> WatchPlan {
        self.plan
    }
}

impl Drop for FolderWatch {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Check `dir`'s signature every [`POLL_INTERVAL`] until `stop` is set.
fn spawn_poller(
    dir: PathBuf,
    hash_names: bool,
    stop: Arc<AtomicBool>,
    on_change: Arc<dyn Fn() + Send + Sync>,
) {
    let spawned = std::thread::Builder::new()
        .name("nf-folder-poll".into())
        .spawn(move || {
            let mut last = signature(&dir, hash_names);
            loop {
                std::thread::sleep(POLL_INTERVAL);
                if stop.load(Ordering::Relaxed) {
                    break;
                }
                let now = signature(&dir, hash_names);
                if now != last {
                    last = now;
                    if stop.load(Ordering::Relaxed) {
                        break;
                    }
                    on_change();
                }
            }
        });
    if let Err(e) = spawned {
        log::warn!("can't start the folder poller: {e}");
    }
}

/// Pure access events and `.DS_Store` churn don't change what is shown.
fn is_relevant(event: &notify::Event) -> bool {
    if matches!(event.kind, EventKind::Access(_)) {
        return false;
    }
    event.paths.is_empty()
        || event
            .paths
            .iter()
            .any(|p| p.file_name().is_none_or(|n| n != ".DS_Store"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use std::time::Duration;

    #[test]
    fn ds_store_and_access_events_are_ignored() {
        use notify::event::{AccessKind, CreateKind};
        let ds =
            notify::Event::new(EventKind::Create(CreateKind::File)).add_path("/x/.DS_Store".into());
        assert!(!is_relevant(&ds));
        let access = notify::Event::new(EventKind::Access(AccessKind::Any)).add_path("/x/a".into());
        assert!(!is_relevant(&access));
        let real =
            notify::Event::new(EventKind::Create(CreateKind::File)).add_path("/x/a.txt".into());
        assert!(is_relevant(&real));
    }

    #[test]
    fn folder_watch_reports_changes_and_logs_them() {
        let dir = tempfile::tempdir().unwrap();
        let start = changes::epoch();
        let (tx, rx) = mpsc::channel();
        let tx = std::sync::Mutex::new(tx);
        let watch = FolderWatch::new(dir.path(), move || {
            let _ = tx.lock().unwrap().send(());
        });
        assert_eq!(watch.plan(), WatchPlan::LOCAL);
        std::thread::sleep(Duration::from_millis(200));
        std::fs::write(dir.path().join("new.txt"), b"x").unwrap();
        assert!(rx.recv_timeout(Duration::from_secs(5)).is_ok());
        assert!(changes::changed_since(dir.path(), start));
    }

    #[test]
    fn poller_sees_new_entries() {
        let dir = tempfile::tempdir().unwrap();
        let (tx, rx) = mpsc::channel();
        let tx = std::sync::Mutex::new(tx);
        let stop = Arc::new(AtomicBool::new(false));
        spawn_poller(
            dir.path().to_path_buf(),
            true,
            stop.clone(),
            Arc::new(move || {
                let _ = tx.lock().unwrap().send(());
            }),
        );
        std::thread::sleep(Duration::from_millis(100));
        std::fs::write(dir.path().join("polled.txt"), b"x").unwrap();
        assert!(rx.recv_timeout(Duration::from_secs(4)).is_ok());
        stop.store(true, Ordering::Relaxed);
    }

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
        assert!(
            rx.recv_timeout(Duration::from_secs(5)).is_ok(),
            "no change reported"
        );
    }
}
