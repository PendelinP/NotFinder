//! Progress counters and cancellation shared between a running job and
//! the progress panel (spec 20 "Progress and cancellation").

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

/// Bytes done and the (growing) total of a job. Cheap to update from
/// worker threads; the UI reads [`Progress::snapshot`] a few times a
/// second.
#[derive(Debug, Default)]
pub struct Progress {
    done: AtomicU64,
    total: AtomicU64,
    total_known: AtomicBool,
}

/// One reading of a [`Progress`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ProgressSnapshot {
    pub done: u64,
    pub total: u64,
    /// The size walk finished, so `total` won't grow any more.
    pub total_known: bool,
}

impl ProgressSnapshot {
    /// Fraction done, 0.0–1.0 (0 while nothing is known).
    pub fn fraction(&self) -> f32 {
        if self.total == 0 {
            0.0
        } else {
            (self.done as f64 / self.total as f64).clamp(0.0, 1.0) as f32
        }
    }
}

impl Progress {
    pub fn add_done(&self, bytes: u64) {
        self.done.fetch_add(bytes, Ordering::Relaxed);
    }

    pub fn add_total(&self, bytes: u64) {
        self.total.fetch_add(bytes, Ordering::Relaxed);
    }

    pub fn set_total_known(&self) {
        self.total_known.store(true, Ordering::Relaxed);
    }

    pub fn snapshot(&self) -> ProgressSnapshot {
        let done = self.done.load(Ordering::Relaxed);
        let total = self.total.load(Ordering::Relaxed);
        ProgressSnapshot {
            done,
            // The walk may lag behind the copy; never show more done than total.
            total: total.max(done),
            total_known: self.total_known.load(Ordering::Relaxed),
        }
    }
}

/// A cancel flag shared by a job and its Stop button.
#[derive(Clone, Debug, Default)]
pub struct CancelToken(Arc<AtomicBool>);

impl CancelToken {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// Bytes of regular files under `path` (not following symlinks), added to
/// `progress` as they are found. Stops early when `stop` returns true.
pub fn walk_size(path: &std::path::Path, progress: &Progress, stop: &dyn Fn() -> bool) {
    if stop() {
        return;
    }
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return;
    };
    if meta.is_file() {
        progress.add_total(meta.len());
        return;
    }
    if !meta.is_dir() {
        return;
    }
    if let Ok(children) = std::fs::read_dir(path) {
        for child in children.flatten() {
            walk_size(&child.path(), progress, stop);
        }
    }
}

/// Bytes of regular files under `path`, not following symlinks.
pub fn tree_bytes(path: &std::path::Path) -> u64 {
    let progress = Progress::default();
    walk_size(path, &progress, &|| false);
    progress.snapshot().total
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_never_exceeds_total() {
        let p = Progress::default();
        p.add_done(10);
        assert_eq!(p.snapshot().total, 10);
        p.add_total(40);
        assert_eq!(p.snapshot().fraction(), 0.25);
    }

    #[test]
    fn walks_sizes() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("a")).unwrap();
        std::fs::write(dir.path().join("a/f"), vec![0u8; 100]).unwrap();
        std::fs::write(dir.path().join("g"), vec![0u8; 20]).unwrap();
        assert_eq!(tree_bytes(dir.path()), 120);
    }

    #[test]
    fn cancel_tokens_are_shared() {
        let a = CancelToken::default();
        let b = a.clone();
        b.cancel();
        assert!(a.is_cancelled());
    }
}
