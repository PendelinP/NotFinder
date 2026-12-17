//! Folder totals in the List view's Size column (spec 12 "Cell contents ›
//! Size", spec 40 F23 for packages, 00-decisions #14 for sorting).
//!
//! * A folder's total is computed in the background, only for local folders,
//!   only in List view, and only once its row is drawn (so only visible rows
//!   cause work). The newest requests run first, a few at a time.
//! * The walk uses `nf_core::dir_size` (hidden files included, symlinks not
//!   followed, capped at 400,000 entries; a capped walk shows `--`).
//! * Totals are cached app-wide for up to 4,096 folders together with the
//!   folder's modification time and the change epoch of
//!   `nf_core::watch::changes`. A total is dropped when the folder's date
//!   changed or a watched folder inside it changed since the walk started;
//!   a total older than two minutes is still shown but recomputed in place
//!   (unwatched changes deep inside don't change the folder's own date).
//! * Known totals are written into the entries, so sorting by Size uses them.
//! * Leaving the folder cancels the walks still running for it.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use gpui::{App, Context, Global, Task};
use nf_core::dir_size::{dir_size, DirSize, DEFAULT_WALK_CAP};
use nf_core::watch::changes;
use nf_core::{Entry, SortKey};

use super::Listing;
use crate::pane::TabLocation;

/// Totals kept app-wide.
const CACHE_CAPACITY: usize = 4096;
/// Walks running at once per listing.
const MAX_WALKS: usize = 3;
/// A cached total older than this is recomputed when its row is drawn.
const STALE_AFTER: Duration = Duration::from_secs(120);
/// Results arriving within this window are applied together.
const FLUSH_DELAY: Duration = Duration::from_millis(60);

/// What the cache knows about a folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lookup {
    /// Up to date. `None` means the walk hit the cap (`--`).
    Fresh(Option<u64>),
    /// Probably right, but due for a recompute.
    Stale(Option<u64>),
    Missing,
}

struct Cached {
    modified: SystemTime,
    /// Change epoch when the walk started.
    epoch: u64,
    total: Option<u64>,
    computed: Instant,
    used: u64,
}

/// Folder totals with the folder's modification time, least recently used
/// evicted first.
#[derive(Default)]
pub struct SizeCache {
    map: HashMap<PathBuf, Cached>,
    clock: u64,
}

impl Global for SizeCache {}

impl SizeCache {
    pub fn get(&mut self, path: &Path, modified: SystemTime, now: Instant) -> Lookup {
        self.clock += 1;
        let clock = self.clock;
        match self.map.get_mut(path) {
            Some(c) if c.modified == modified && !changes::changed_since(path, c.epoch) => {
                c.used = clock;
                if now.saturating_duration_since(c.computed) > STALE_AFTER {
                    Lookup::Stale(c.total)
                } else {
                    Lookup::Fresh(c.total)
                }
            }
            Some(_) => {
                self.map.remove(path);
                Lookup::Missing
            }
            None => Lookup::Missing,
        }
    }

    pub fn insert(
        &mut self,
        path: PathBuf,
        modified: SystemTime,
        epoch: u64,
        total: Option<u64>,
        now: Instant,
    ) {
        self.clock += 1;
        self.map.insert(
            path,
            Cached {
                modified,
                epoch,
                total,
                computed: now,
                used: self.clock,
            },
        );
        if self.map.len() > CACHE_CAPACITY {
            // Drop the least recently used eighth in one go.
            let mut by_use: Vec<(u64, PathBuf)> =
                self.map.iter().map(|(p, c)| (c.used, p.clone())).collect();
            by_use.sort_unstable_by_key(|(used, _)| *used);
            for (_, path) in by_use.into_iter().take(CACHE_CAPACITY / 8) {
                self.map.remove(&path);
            }
        }
    }

    /// Forget `path` and every folder above it (a change was seen there).
    pub fn invalidate_with_ancestors(&mut self, path: &Path) {
        for ancestor in path.ancestors() {
            self.map.remove(ancestor);
        }
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.map.len()
    }
}

fn cache(cx: &mut App) -> &mut SizeCache {
    cx.default_global::<SizeCache>()
}

/// A folder whose total is wanted.
struct Request {
    path: PathBuf,
    modified: SystemTime,
    /// Change epoch when the walk was asked for.
    epoch: u64,
    /// Index into the listing's entries when requested.
    index: usize,
}

/// The walks of one listing.
#[derive(Default)]
pub(super) struct FolderSizes {
    generation: u64,
    /// Newest last; served from the end.
    queue: Vec<Request>,
    /// Queued or running.
    requested: HashSet<PathBuf>,
    running: Vec<Arc<AtomicBool>>,
    /// Results not yet written into the entries: (index, path, total).
    results: Vec<(usize, PathBuf, Option<u64>)>,
    flush_task: Option<Task<()>>,
}

impl FolderSizes {
    /// Stop everything (the listing shows another folder).
    pub fn cancel_all(&mut self) {
        self.generation += 1;
        for flag in self.running.drain(..) {
            flag.store(true, Ordering::Relaxed);
        }
        self.queue.clear();
        self.requested.clear();
        self.results.clear();
        self.flush_task = None;
    }
}

impl Listing {
    /// Folder sizes are worked out for the folders of a local folder and of
    /// the Trash (spec 40 F33).
    fn shows_folder_totals(&self) -> bool {
        matches!(self.location, TabLocation::Local(_) | TabLocation::Trash)
    }

    /// The Size cell of a folder or package row in List view: the known
    /// total, or `None` (`--`) while it is computed. Starts the walk when
    /// needed. `ix` is the display index.
    pub(super) fn folder_total(&mut self, ix: usize, cx: &mut Context<Self>) -> Option<u64> {
        let raw = *self.order.get(ix)? as usize;
        let entry = &self.entries[raw];
        if let Some(size) = entry.size {
            return Some(size);
        }
        if !self.shows_folder_totals() {
            return None;
        }
        // Without a date (cheap first pass, or a failed stat) the total
        // couldn't be matched to the folder's state: wait for the full pass.
        let modified = entry.modified?;
        let path = entry.path.clone();
        let (shown, walk) = match cache(cx).get(&path, modified, Instant::now()) {
            Lookup::Fresh(total) => (total, false),
            Lookup::Stale(total) => (total, true),
            Lookup::Missing => (None, true),
        };
        if walk {
            self.request_total(path, modified, raw, cx);
        }
        shown
    }

    fn request_total(
        &mut self,
        path: PathBuf,
        modified: SystemTime,
        index: usize,
        cx: &mut Context<Self>,
    ) {
        let sizes = &mut self.views.sizes;
        if !sizes.requested.insert(path.clone()) {
            return;
        }
        sizes.queue.push(Request {
            path,
            modified,
            epoch: changes::epoch(),
            index,
        });
        self.pump_walks(cx);
    }

    fn pump_walks(&mut self, cx: &mut Context<Self>) {
        while self.views.sizes.running.len() < MAX_WALKS {
            let Some(request) = self.views.sizes.queue.pop() else {
                break;
            };
            let cancel = Arc::new(AtomicBool::new(false));
            self.views.sizes.running.push(cancel.clone());
            let generation = self.views.sizes.generation;
            let path = request.path.clone();
            let walk = cx.background_executor().spawn(async move {
                match dir_size(&path, DEFAULT_WALK_CAP, &cancel) {
                    Ok(DirSize::Exact { bytes, .. }) => Some(Some(bytes)),
                    Ok(DirSize::TooLarge) | Err(_) => Some(None),
                    Ok(DirSize::Cancelled) => None,
                }
            });
            cx.spawn(async move |this, cx| {
                let result = walk.await;
                this.update(cx, |this, cx| {
                    this.on_total(generation, request, result, cx)
                })
                .ok();
            })
            .detach();
        }
    }

    fn on_total(
        &mut self,
        generation: u64,
        request: Request,
        result: Option<Option<u64>>,
        cx: &mut Context<Self>,
    ) {
        let sizes = &mut self.views.sizes;
        if generation != sizes.generation {
            return; // The listing moved on; the walk was cancelled.
        }
        sizes.requested.remove(&request.path);
        sizes.running.retain(|flag| Arc::strong_count(flag) > 1);
        log::debug!("folder total of {}: {result:?}", request.path.display());
        let Some(total) = result else {
            self.pump_walks(cx);
            return;
        };
        cache(cx).insert(
            request.path.clone(),
            request.modified,
            request.epoch,
            total,
            Instant::now(),
        );
        let sizes = &mut self.views.sizes;
        sizes.results.push((request.index, request.path, total));
        if sizes.flush_task.is_none() {
            sizes.flush_task = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(FLUSH_DELAY).await;
                this.update(cx, |this, cx| this.flush_totals(cx)).ok();
            }));
        }
        self.pump_walks(cx);
    }

    /// Write the totals that arrived into the entries; re-sort if the
    /// listing is sorted by size.
    fn flush_totals(&mut self, cx: &mut Context<Self>) {
        self.views.sizes.flush_task = None;
        let results = std::mem::take(&mut self.views.sizes.results);
        let mut changed = false;
        let entries = Arc::make_mut(&mut self.entries);
        for (index, path, total) in results {
            let Some(total) = total else { continue };
            let slot = match entries.get(index) {
                Some(e) if e.path == path => Some(index),
                _ => entries.iter().position(|e| e.path == path),
            };
            if let Some(i) = slot {
                entries[i].size = Some(total);
                changed = true;
            }
        }
        if changed && self.sort.key == SortKey::Size {
            self.rearrange(cx);
        }
        cx.notify();
    }

    /// Fill in the totals already known for the folders of a fresh listing,
    /// so cells don't blank to `--` and size sorts don't jump on a re-list.
    pub(super) fn with_known_totals(
        &self,
        mut entries: Arc<Vec<Entry>>,
        cx: &mut App,
    ) -> Arc<Vec<Entry>> {
        if !self.shows_folder_totals() {
            return entries;
        }
        let now = Instant::now();
        let cache = cache(cx);
        let hits: Vec<(usize, u64)> = entries
            .iter()
            .enumerate()
            .filter(|(_, e)| e.is_dir && e.size.is_none())
            .filter_map(|(i, e)| match cache.get(&e.path, e.modified?, now) {
                Lookup::Fresh(Some(total)) => Some((i, total)),
                _ => None,
            })
            .collect();
        if !hits.is_empty() {
            let list = Arc::make_mut(&mut entries);
            for (i, total) in hits {
                list[i].size = Some(total);
            }
        }
        entries
    }

    /// The current folder changed: its own total and those of the folders
    /// above it are out of date (spec 17).
    pub(super) fn invalidate_totals_above(&self, cx: &mut App) {
        if let TabLocation::Local(path) = &self.location {
            cache(cx).invalidate_with_ancestors(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(secs: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(secs)
    }

    #[test]
    fn totals_follow_the_folder_date() {
        let mut cache = SizeCache::default();
        let now = Instant::now();
        let path = Path::new("/a/b");
        assert_eq!(cache.get(path, t(1), now), Lookup::Missing);
        cache.insert(path.into(), t(1), 0, Some(42), now);
        assert_eq!(cache.get(path, t(1), now), Lookup::Fresh(Some(42)));
        // The folder changed: the total is dropped.
        assert_eq!(cache.get(path, t(2), now), Lookup::Missing);
        assert_eq!(cache.get(path, t(1), now), Lookup::Missing);
    }

    #[test]
    fn old_totals_are_stale() {
        let mut cache = SizeCache::default();
        let then = Instant::now();
        cache.insert("/x".into(), t(1), 0, None, then);
        let later = then + STALE_AFTER + Duration::from_secs(1);
        assert_eq!(cache.get(Path::new("/x"), t(1), later), Lookup::Stale(None));
    }

    #[test]
    fn a_watched_change_inside_drops_the_total() {
        let mut cache = SizeCache::default();
        let now = Instant::now();
        let root = Path::new("/nf-size-epoch-test/a");
        cache.insert(root.into(), t(1), changes::epoch(), Some(5), now);
        cache.insert(
            "/nf-size-epoch-test/other".into(),
            t(1),
            changes::epoch(),
            Some(5),
            now,
        );
        changes::note_change(Path::new("/nf-size-epoch-test/a/b/c"));
        assert_eq!(cache.get(root, t(1), now), Lookup::Missing);
        assert_eq!(
            cache.get(Path::new("/nf-size-epoch-test/other"), t(1), now),
            Lookup::Fresh(Some(5))
        );
    }

    #[test]
    fn ancestors_are_invalidated() {
        let mut cache = SizeCache::default();
        let now = Instant::now();
        for p in ["/a", "/a/b", "/a/b/c", "/a/other"] {
            cache.insert(p.into(), t(1), 0, Some(1), now);
        }
        cache.invalidate_with_ancestors(Path::new("/a/b"));
        assert_eq!(cache.get(Path::new("/a"), t(1), now), Lookup::Missing);
        assert_eq!(cache.get(Path::new("/a/b"), t(1), now), Lookup::Missing);
        assert_eq!(
            cache.get(Path::new("/a/b/c"), t(1), now),
            Lookup::Fresh(Some(1))
        );
        assert_eq!(
            cache.get(Path::new("/a/other"), t(1), now),
            Lookup::Fresh(Some(1))
        );
    }

    #[test]
    fn least_recently_used_are_evicted() {
        let mut cache = SizeCache::default();
        let now = Instant::now();
        for i in 0..CACHE_CAPACITY {
            cache.insert(PathBuf::from(format!("/f{i}")), t(1), 0, Some(1), now);
        }
        // Touch the first one so it survives.
        assert!(matches!(
            cache.get(Path::new("/f0"), t(1), now),
            Lookup::Fresh(_)
        ));
        cache.insert("/new".into(), t(1), 0, Some(1), now);
        assert!(cache.len() <= CACHE_CAPACITY);
        assert!(matches!(
            cache.get(Path::new("/f0"), t(1), now),
            Lookup::Fresh(_)
        ));
        assert_eq!(cache.get(Path::new("/f1"), t(1), now), Lookup::Missing);
    }
}
