//! The app's file index (spec 30 §1): built on a background thread when
//! the main window opens, refreshed only when the palette opens or a results
//! tab searches, and the index is older than its maximum age. The previous index keeps answering
//! while a rebuild runs; only one build runs at a time.
//!
//! Other areas call [`note_file_operation`] after any operation that
//! creates an undo entry, which shortens the maximum age.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{App, BorrowAppContext, Global};
use nf_search::index::build::{build, BuildLimits};
use nf_search::Index;

#[derive(Default)]
pub struct IndexService {
    index: Option<Arc<Index>>,
    building: bool,
    /// When the current index finished building.
    finished_at: Option<Instant>,
    /// When the running or last build started.
    started_at: Option<Instant>,
    last_file_op: Option<Instant>,
}

impl Global for IndexService {}

/// What the palette footer says about the index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IndexStatus {
    /// No index yet: "Indexing…".
    Indexing,
    /// The last build hit a limit: "Partial index".
    Partial,
    Ready,
}

/// The folder the index covers: the home folder (or `NF_INDEX_ROOT`, a
/// developer aid for testing with a small tree).
pub fn index_root() -> PathBuf {
    std::env::var_os("NF_INDEX_ROOT")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(nf_core::places::home_dir)
}

/// Install the service and start the first build.
pub fn init(cx: &mut App) {
    if cx.has_global::<IndexService>() {
        return;
    }
    cx.set_global(IndexService::default());
    start_build(cx);
}

pub fn current(cx: &App) -> Option<Arc<Index>> {
    cx.try_global::<IndexService>()
        .and_then(|s| s.index.clone())
}

pub fn is_building(cx: &App) -> bool {
    cx.try_global::<IndexService>().is_some_and(|s| s.building)
}

pub fn status(cx: &App) -> IndexStatus {
    match cx
        .try_global::<IndexService>()
        .and_then(|s| s.index.as_ref())
    {
        None => IndexStatus::Indexing,
        Some(index) if index.is_partial() => IndexStatus::Partial,
        Some(_) => IndexStatus::Ready,
    }
}

/// Record an in-app file operation (copy, move, rename, trash, new
/// folder, …): the next palette open rebuilds sooner.
pub fn note_file_operation(cx: &mut App) {
    if cx.has_global::<IndexService>() {
        cx.global_mut::<IndexService>().last_file_op = Some(Instant::now());
    }
}

/// The maximum age of an index (spec 30 §1 "When the index is refreshed").
pub fn max_age(last_build: Duration, file_op_since_build: bool) -> Duration {
    if file_op_since_build {
        Duration::from_secs(10).max(last_build * 2)
    } else {
        Duration::from_secs(60).max(last_build * 10)
    }
}

/// On palette open and for a results tab: rebuild in the background if the index is stale.
pub fn ensure_fresh(cx: &mut App) {
    let Some(service) = cx.try_global::<IndexService>() else {
        return;
    };
    if service.building {
        return;
    }
    let stale = match (&service.index, service.finished_at) {
        (Some(index), Some(finished)) => {
            let op_since = service
                .last_file_op
                .zip(service.started_at)
                .is_some_and(|(op, started)| op > started);
            finished.elapsed() > max_age(index.build_time(), op_since)
        }
        _ => true,
    };
    if stale {
        start_build(cx);
    }
}

fn start_build(cx: &mut App) {
    {
        let service = cx.global_mut::<IndexService>();
        if service.building {
            return;
        }
        service.building = true;
        service.started_at = Some(Instant::now());
    }
    let root = index_root();
    let (tx, rx) = futures::channel::oneshot::channel();
    let spawned = std::thread::Builder::new()
        .name("nf-index-build".into())
        .spawn(move || {
            let _ = tx.send(build(&root, BuildLimits::default()));
        });
    if let Err(e) = spawned {
        log::error!("can't start the index build: {e}");
        cx.global_mut::<IndexService>().building = false;
        return;
    }
    cx.spawn(async move |cx| {
        let index = rx.await.ok();
        cx.update(|cx| {
            cx.update_global::<IndexService, _>(|service, _| {
                service.building = false;
                if let Some(index) = index {
                    service.index = Some(Arc::new(index));
                    service.finished_at = Some(Instant::now());
                }
            });
        })
        .ok();
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn max_ages() {
        assert_eq!(
            max_age(Duration::from_secs(1), false),
            Duration::from_secs(60)
        );
        assert_eq!(
            max_age(Duration::from_secs(20), false),
            Duration::from_secs(200)
        );
        assert_eq!(
            max_age(Duration::from_secs(1), true),
            Duration::from_secs(10)
        );
        assert_eq!(
            max_age(Duration::from_secs(20), true),
            Duration::from_secs(40)
        );
    }
}
