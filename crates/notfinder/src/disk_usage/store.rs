//! The scans of this session (F28 "Scans"): kept in memory while the app
//! runs and shared by every disk usage tab, so zooming, going back and a
//! second tab on the same folder never scan again. Nothing goes to disk.
//!
//! File operations report here: items moved to the Trash or deleted leave
//! the totals at once; other changes (an undone Trash) mark the scan as
//! out of date, which the view says next to its Rescan button.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::{App, BorrowAppContext, Global};
use nf_core::disk_usage::{Phase, Removal, Scan};

/// Finished scans kept for later tabs; the oldest go first.
const KEEP_SCANS: usize = 4;

#[derive(Default)]
pub struct Scans {
    scans: Vec<Arc<Scan>>,
    /// Roots of scans whose totals may be off since something changed.
    changed: HashSet<PathBuf>,
}

impl Global for Scans {}

fn usable(scan: &Scan) -> bool {
    matches!(scan.phase(), Phase::Running | Phase::Done)
}

/// The scan to show `root` from: one of `root` itself or of a folder
/// above it (the closest), else a new scan of `root`.
pub fn scan_for(root: &Path, cx: &mut App) -> Arc<Scan> {
    let existing = cx
        .default_global::<Scans>()
        .scans
        .iter()
        .filter(|s| usable(s) && root.starts_with(s.root()))
        .max_by_key(|s| s.root().components().count())
        .cloned();
    match existing {
        Some(scan) => scan,
        None => start(root.to_path_buf(), cx),
    }
}

/// Scan `root` again (a running scan of it is stopped).
pub fn rescan(root: &Path, cx: &mut App) -> Arc<Scan> {
    cx.update_global::<Scans, _>(|scans, _| {
        scans.scans.retain(|s| {
            let replaced = s.root().starts_with(root);
            if replaced {
                s.cancel();
            }
            !replaced
        });
        scans.changed.retain(|r| !r.starts_with(root));
    });
    start(root.to_path_buf(), cx)
}

fn start(root: PathBuf, cx: &mut App) -> Arc<Scan> {
    log::info!("disk usage: scanning {}", root.display());
    let scan = Scan::start(root);
    cx.update_global::<Scans, _>(|scans, _| {
        scans.scans.push(scan.clone());
        while scans.scans.len() > KEEP_SCANS {
            let Some(oldest) = scans.scans.iter().position(|s| !s.is_running()) else {
                break;
            };
            scans.scans.remove(oldest);
        }
    });
    scan
}

/// Whether the totals of the scan of `root` may be off.
pub fn is_changed(root: &Path, cx: &App) -> bool {
    cx.try_global::<Scans>()
        .is_some_and(|s| s.changed.contains(root))
}

/// `paths` went to the Trash or were deleted: take them out of every scan
/// that holds them.
pub fn note_removed(paths: &[PathBuf], cx: &mut App) {
    if cx.try_global::<Scans>().is_none() {
        return;
    }
    cx.update_global::<Scans, _>(|scans, _| {
        for scan in &scans.scans {
            for path in paths.iter().filter(|p| p.starts_with(scan.root())) {
                let removal = if scan.is_running() {
                    Removal::Unknown
                } else {
                    scan.tree_mut().remove(path)
                };
                if removal == Removal::Unknown {
                    scans.changed.insert(scan.root().to_path_buf());
                }
            }
        }
    });
}

/// Something changed at `paths` that the scans can't follow (an undo put
/// items back): mark the scans that hold them as out of date.
pub fn note_changed(paths: &[PathBuf], cx: &mut App) {
    if cx.try_global::<Scans>().is_none() {
        return;
    }
    cx.update_global::<Scans, _>(|scans, _| {
        let roots: Vec<PathBuf> = scans
            .scans
            .iter()
            .filter(|s| paths.iter().any(|p| p.starts_with(s.root())))
            .map(|s| s.root().to_path_buf())
            .collect();
        scans.changed.extend(roots);
    });
}
