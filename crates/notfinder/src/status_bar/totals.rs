//! Background facts for the status bar: a folder's total size (spec 40
//! F12, cached, dropped when the folder or something watched below it
//! changes) and the free / total space at a drive's root (F13, re-read
//! every 5 s while shown). Nothing here runs on the main thread.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{Context, Task};
use nf_core::dir_size::{dir_size, DirSize, DEFAULT_WALK_CAP};
use nf_core::watch::changes;

use super::text::{is_root_candidate, FolderExtra};
use super::StatusBar;

/// A computed total is recomputed when older than this while shown
/// (changes deep below a folder aren't watched).
const TOTAL_MAX_AGE: Duration = Duration::from_secs(120);
/// Drive space is re-read this often while shown.
const SPACE_REFRESH: Duration = Duration::from_secs(5);

struct Total {
    /// `None` while the walk runs; `Some(None)` when the tree was larger than
    /// the cap (no total).
    bytes: Option<Option<u64>>,
    epoch: u64,
    at: Instant,
}

/// What the status bar knows about folder sizes and drive space.
#[derive(Default)]
pub(super) struct Totals {
    totals: HashMap<PathBuf, Total>,
    walk: Option<(PathBuf, Arc<AtomicBool>, Task<()>)>,
    /// The drive root being shown and its space, once read.
    space: Option<(PathBuf, Option<Space>)>,
    space_task: Option<Task<()>>,
}

#[derive(Clone, Copy, Debug)]
struct Space {
    is_root: bool,
    available: u64,
    total: u64,
}

impl StatusBar {
    /// What to show after the item count for the local folder `path`
    /// (F13 at a drive root, otherwise F12). Starts background work when
    /// something is missing or out of date.
    pub(super) fn folder_extra(&mut self, path: &Path, cx: &mut Context<Self>) -> FolderExtra {
        if is_root_candidate(path) {
            self.ensure_space(path, cx);
            match self.totals.space.as_ref() {
                Some((p, Some(space))) if p == path && space.is_root => {
                    return FolderExtra::Space {
                        available: space.available,
                        total: space.total,
                    }
                }
                // Not read yet: count only.
                Some((p, None)) if p == path => return FolderExtra::None,
                // Turned out not to be a mount point: F12.
                _ => {}
            }
        } else {
            self.totals.space = None;
            self.totals.space_task = None;
        }
        self.ensure_total(path, cx);
        match self.totals.totals.get(path).and_then(|t| t.bytes) {
            Some(Some(bytes)) => FolderExtra::Total(bytes),
            _ => FolderExtra::None,
        }
    }

    fn ensure_total(&mut self, path: &Path, cx: &mut Context<Self>) {
        let fresh = self.totals.totals.get(path).is_some_and(|t| {
            t.bytes.is_none() // walking
                || (!changes::changed_since(path, t.epoch) && t.at.elapsed() < TOTAL_MAX_AGE)
        });
        if fresh {
            return;
        }
        // One walk at a time: a walk for another folder is cancelled.
        if let Some((old, cancel, _)) = self.totals.walk.take() {
            cancel.store(true, Ordering::Relaxed);
            if old != path {
                self.totals.totals.remove(&old);
            }
        }
        let epoch = changes::epoch();
        log::debug!("folder total for {}", path.display());
        self.totals.totals.insert(
            path.to_path_buf(),
            Total {
                bytes: None,
                epoch,
                at: Instant::now(),
            },
        );
        let cancel = Arc::new(AtomicBool::new(false));
        let (root, flag) = (path.to_path_buf(), cancel.clone());
        let walk = cx
            .background_executor()
            .spawn(async move { dir_size(&root, DEFAULT_WALK_CAP, &flag) });
        let key = path.to_path_buf();
        let task = cx.spawn(async move |this, cx| {
            let result = walk.await;
            log::debug!("folder total: {result:?}");
            this.update(cx, |this, cx| {
                let bytes = match result {
                    Ok(DirSize::Exact { bytes, .. }) => Some(bytes),
                    Ok(DirSize::TooLarge) | Err(_) => None,
                    Ok(DirSize::Cancelled) => return,
                };
                // (The finished task stays in `walk` until the next walk:
                // dropping it here would cancel this very update.)
                this.totals.totals.insert(
                    key,
                    Total {
                        bytes: Some(bytes),
                        epoch,
                        at: Instant::now(),
                    },
                );
                cx.notify();
            })
            .ok();
        });
        self.totals.walk = Some((path.to_path_buf(), cancel, task));
    }

    /// Read the drive's space now and every 5 s while it is shown.
    fn ensure_space(&mut self, path: &Path, cx: &mut Context<Self>) {
        if self.totals.space.as_ref().is_some_and(|(p, _)| p == path) {
            return;
        }
        self.totals.space = Some((path.to_path_buf(), None));
        let root = path.to_path_buf();
        self.totals.space_task = Some(cx.spawn(async move |this, cx| loop {
            let probe = root.clone();
            let space = cx
                .background_executor()
                .spawn(async move { read_space(&probe) })
                .await;
            let shown = this.update(cx, |this, cx| match this.totals.space.as_mut() {
                Some((p, slot)) if *p == root => {
                    *slot = space;
                    cx.notify();
                    true
                }
                _ => false,
            });
            if !matches!(shown, Ok(true)) {
                break;
            }
            cx.background_executor().timer(SPACE_REFRESH).await;
        }));
    }
}

/// `statfs` for a root candidate: it is a drive root when its canonical
/// path is the mount point. `None` when it can't be read.
fn read_space(path: &Path) -> Option<Space> {
    let info = nf_core::space::space_info(path).ok()?;
    let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    Some(Space {
        is_root: canonical == info.mount_point,
        available: info.available,
        total: info.total,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_boot_volume_is_a_root() {
        let space = read_space(Path::new("/")).unwrap();
        assert!(space.is_root);
        assert!(space.total > 0 && space.available <= space.total);
        let usr = read_space(Path::new("/usr")).unwrap();
        assert!(!usr.is_root);
        assert!(read_space(Path::new("/does/not/exist/nf")).is_none());
    }
}
