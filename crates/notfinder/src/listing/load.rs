//! Reading folders off the main thread, arranging entries, keeping the
//! selection across re-lists, and live refresh (specs 12 and 17).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use futures::StreamExt;
use gpui::{point, px, Context, Task};
use nf_core::{arrange, Entry, ListError};

use super::selection::Selection;
use super::{CompareRequest, Listing, ListingEvent, LoadState};
use crate::pane::TabLocation;

/// Lists at most this many entries synchronously when arranging; larger
/// listings are sorted on a background thread.
const SYNC_ARRANGE_LIMIT: usize = 5_000;
/// How long navigation waits for a local folder before showing it empty.
const NAVIGATION_WAIT: Duration = Duration::from_millis(12);
/// Coalescing window for file-system events.
const EVENT_BATCH: Duration = Duration::from_millis(100);

#[derive(Default)]
pub(super) struct Loader {
    generation: u64,
    loading: bool,
    reload_queued: bool,
    load_task: Option<Task<()>>,
    arrange_generation: u64,
    arrange_task: Option<Task<()>>,
    watch_task: Option<Task<()>>,
    hint_task: Option<Task<()>>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum LoadKind {
    /// A different folder: start empty, show the cheap pass (names only),
    /// then complete it with the full pass.
    Navigate,
    /// The full pass after `Navigate`'s cheap pass.
    Complete,
    /// The same folder again: keep rows, selection and scroll until the
    /// full listing arrives.
    Refresh,
}

/// The selection with the listing it refers to, so it can be carried over.
pub(super) struct Snapshot {
    selection: Selection,
    entries: Arc<Vec<Entry>>,
    order: Arc<Vec<u32>>,
}

pub(super) type ListResult = Result<Vec<Entry>, ListError>;

/// What a load found.
struct Listed {
    entries: Vec<Entry>,
    /// The folder itself, if it is one on this Mac.
    folder: Option<Entry>,
}

type LoadResult = Result<Listed, ListError>;

/// The blocking read for a location, to run on a background thread.
/// `cheap` asks for names only (local folders).
fn reader(location: &TabLocation, cheap: bool) -> Option<Box<dyn FnOnce() -> ListResult + Send>> {
    match location {
        TabLocation::Local(path) if cheap => {
            let path = path.clone();
            Some(Box::new(move || nf_core::list_names(&path)))
        }
        TabLocation::Local(path) => {
            let path = path.clone();
            Some(Box::new(move || nf_core::list_dir(&path)))
        }
        // One listing per navigation: remote calls are slow and phones
        // handle one at a time.
        TabLocation::Remote(_) if cheap => None,
        TabLocation::Remote(remote) => {
            let (vfs, dir) = (remote.vfs.clone(), remote.path.clone());
            Some(Box::new(move || {
                let items = vfs.list(&dir).map_err(|e| crate::remote::list_error(&e))?;
                Ok(items.iter().map(|item| remote_entry(&dir, item)).collect())
            }))
        }
        // One Spotlight query per load (spec 40 F27).
        TabLocation::Recents if cheap => None,
        TabLocation::Recents => Some(Box::new(super::recents::read)),
        // The Trash of every drive, joined (spec 40 F33).
        TabLocation::Trash if cheap => None,
        TabLocation::Trash => Some(Box::new(super::trash::read)),
        TabLocation::SearchResults(_)
        | TabLocation::SmartFolder(_)
        | TabLocation::Settings
        | TabLocation::DiskUsage(_)
        | TabLocation::Duplicates(_) => None,
    }
}

fn remote_entry(dir: &str, item: &nf_core::vfs::VfsEntry) -> Entry {
    let mut entry = Entry::synthetic(&item.name, item.is_dir);
    // Under /dev/null: never a Mac file (remote/guard.rs).
    entry.path = crate::remote::guard::entry_path(dir, &item.name);
    entry.size = if item.is_dir { None } else { item.size };
    entry.modified = item.modified;
    entry.is_hidden = item.name.starts_with('.');
    entry.kind = nf_core::kind::describe(&item.name, item.is_dir, false).into();
    entry
}

fn spawn_read(
    read: Box<dyn FnOnce() -> ListResult + Send>,
    folder: Option<PathBuf>,
    pass: &'static str,
    cx: &mut Context<Listing>,
) -> Task<LoadResult> {
    cx.background_executor()
        .spawn(async move { load(read, folder.as_deref(), pass) })
}

/// What `read` lists, and `folder` itself. Blocking.
fn load(
    read: impl FnOnce() -> ListResult,
    folder: Option<&Path>,
    pass: &'static str,
) -> LoadResult {
    let started = Instant::now();
    let entries = read()?;
    log::debug!(
        "{pass} pass: {} entries in {:?}",
        entries.len(),
        started.elapsed()
    );
    let folder = folder.and_then(|path| nf_core::listing::stat_entry(path).ok());
    Ok(Listed { entries, folder })
}

impl Loader {
    pub(super) fn is_loading(&self) -> bool {
        self.loading
    }

    /// Forget what is being read and arranged: the comparison brings the
    /// rows now (spec 44).
    pub(super) fn abandon(&mut self) {
        self.generation += 1;
        self.arrange_generation += 1;
        self.loading = false;
        self.reload_queued = false;
    }

    /// Whether anything was read yet: not in a new tab.
    pub(super) fn has_started(&self) -> bool {
        self.generation > 0
    }
}

impl Listing {
    /// Show another location. Clears selection and scroll; `reveal` selects
    /// an item once the folder is listed.
    pub fn navigate(
        &mut self,
        location: TabLocation,
        reveal: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let view_before = self.view_mode;
        self.drop_comparison();
        self.leave_folder_view(cx);
        self.location = location;
        self.selection.reset();
        self.on_navigate_search(cx);
        self.enter_folder_view(view_before, cx);
        self.pending_reveal = reveal;
        self.trash = Default::default();
        self.smart_folder_places = Default::default();
        self.on_view_navigate();
        self.entries = Arc::default();
        self.folder = None;
        self.order = Arc::default();
        self.scroll
            .0
            .borrow()
            .base_handle
            .set_offset(point(px(0.), px(0.)));
        self.start_load(LoadKind::Navigate, cx);
        self.restart_watch(cx);
        cx.emit(ListingEvent::Changed);
        cx.notify();
    }

    /// Re-list the current folder, keeping rows, selection and scroll. If a
    /// load is running, one follow-up re-list is queued.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        self.refresh_index(cx);
        self.relist(cx);
    }

    /// The Refresh command: a comparison looks into all subfolders again.
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.refresh_index(cx);
        self.relist_for(CompareRequest::Refresh, cx);
    }

    /// The folder's watcher noticed a change (spec 17).
    fn on_folder_changed(&mut self, cx: &mut Context<Self>) {
        self.refresh_index(cx);
        self.relist_for(CompareRequest::Changed, cx);
    }

    pub(super) fn relist(&mut self, cx: &mut Context<Self>) {
        self.relist_for(CompareRequest::Read, cx);
    }

    /// `why`: what to tell the comparison, if there is one.
    fn relist_for(&mut self, why: CompareRequest, cx: &mut Context<Self>) {
        self.on_view_reload(cx);
        // Without results yet, the list goes on by itself, too.
        if self.ask_comparison(why, cx) && self.aligned_rows().is_some() {
            return;
        }
        if self.loader.loading {
            self.loader.reload_queued = true;
        } else {
            self.start_load(LoadKind::Refresh, cx);
        }
    }

    /// Reveal `name` (select it and scroll to it) now if it is listed, or as
    /// soon as a listing containing it arrives.
    #[allow(dead_code)] // new folder, paste, external open
    pub fn reveal(&mut self, name: String, cx: &mut Context<Self>) {
        match self.index_of(&name) {
            Some(ix) => {
                self.select_and_reveal(ix, cx);
                self.selection_changed(cx);
            }
            None => self.pending_reveal = Some(name),
        }
    }

    fn index_of(&self, name: &str) -> Option<usize> {
        self.order
            .iter()
            .position(|&i| self.entries[i as usize].name == name)
    }

    fn start_load(&mut self, kind: LoadKind, cx: &mut Context<Self>) {
        self.loader.generation += 1;
        let generation = self.loader.generation;
        let full = self
            .search_reader(cx)
            .or_else(|| reader(&self.location, false));
        let Some(full) = full else {
            self.loader.loading = false;
            self.state = LoadState::Ready;
            return;
        };
        self.loader.loading = true;
        let folder = self.location.local_path().map(Path::to_path_buf);
        let full = spawn_read(full, folder.clone(), "full", cx);
        if kind != LoadKind::Navigate {
            self.await_load(None, full, generation, kind, cx);
            return;
        }
        self.state = LoadState::Loading {
            since: Instant::now(),
        };
        // Both passes run at once. Small local folders finish the full pass
        // within the wait and appear complete in the same frame (spec 12);
        // otherwise the cheap pass is shown first.
        let cheap = reader(&self.location, true).map(|read| spawn_read(read, folder, "cheap", cx));
        match cx
            .background_executor()
            .block_with_timeout(NAVIGATION_WAIT, full)
        {
            Ok(result) => self.finish_load(generation, LoadKind::Navigate, result, true, cx),
            Err(full) => {
                self.await_load(cheap, full, generation, kind, cx);
                self.hint_at_loading(cx);
            }
        }
    }

    /// Show "Loading…" if it takes a while.
    fn hint_at_loading(&mut self, cx: &mut Context<Self>) {
        self.loader.hint_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(320))
                .await;
            this.update(cx, |_, cx| cx.notify()).ok();
        }));
    }

    /// Read the folder once more, because the list may lack some of it. An
    /// empty one says "Loading…" meanwhile: the folder may not be empty.
    pub(super) fn complete(&mut self, cx: &mut Context<Self>) {
        self.relist(cx);
        if self.entries.is_empty() && self.loader.loading {
            self.state = LoadState::Loading {
                since: Instant::now(),
            };
            self.hint_at_loading(cx);
        }
    }

    /// Wait for the optional cheap pass, then the full pass.
    fn await_load(
        &mut self,
        cheap: Option<Task<LoadResult>>,
        full: impl std::future::Future<Output = LoadResult> + 'static,
        generation: u64,
        kind: LoadKind,
        cx: &mut Context<Self>,
    ) {
        self.loader.load_task = Some(cx.spawn(async move |this, cx| {
            let mut kind = kind;
            if let Some(cheap) = cheap {
                let result = cheap.await;
                if result.is_ok() {
                    this.update(cx, |this, cx| {
                        this.finish_load(generation, kind, result, false, cx)
                    })
                    .ok();
                    kind = LoadKind::Complete;
                }
            }
            let result = full.await;
            this.update(cx, |this, cx| {
                this.finish_load(generation, kind, result, true, cx)
            })
            .ok();
        }));
    }

    /// Install a listing result. `last` is false for the cheap pass.
    fn finish_load(
        &mut self,
        generation: u64,
        kind: LoadKind,
        result: LoadResult,
        last: bool,
        cx: &mut Context<Self>,
    ) {
        if generation != self.loader.generation {
            return; // The user navigated away meanwhile.
        }
        if last {
            self.loader.loading = false;
            self.loader.hint_task = None;
            crate::remote::listing_finished(&self.location, result.as_ref().err(), cx);
        }
        match result {
            Ok(Listed { entries, folder }) => {
                self.state = LoadState::Ready;
                self.folder = folder;
                self.folder_read = None;
                let snapshot = (kind != LoadKind::Navigate).then(|| self.snapshot());
                let entries = Arc::new(entries);
                self.measure_trash(&entries, cx);
                self.arrange_and_install(entries, snapshot, cx);
            }
            Err(error) => {
                log::debug!("can't list {:?}: {error:?}", self.location);
                self.state = LoadState::Failed(error);
                self.entries = Arc::default();
                self.folder = None;
                self.order = Arc::default();
                self.selection.reset();
                cx.emit(ListingEvent::Changed);
            }
        }
        if !self.loader.loading && std::mem::take(&mut self.loader.reload_queued) {
            self.start_load(LoadKind::Refresh, cx);
        }
        cx.notify();
    }

    pub(super) fn snapshot(&self) -> Snapshot {
        Snapshot {
            selection: self.selection.clone(),
            entries: self.entries.clone(),
            order: self.order.clone(),
        }
    }

    /// Re-apply sort and filters to the current entries.
    pub(super) fn rearrange(&mut self, cx: &mut Context<Self>) {
        if self.ask_comparison(CompareRequest::Arrange, cx) && self.aligned_rows().is_some() {
            return;
        }
        self.arrange_again(self.entries.clone(), cx);
    }

    /// Show `entries` of the same folder. Selection and position stay.
    pub(super) fn arrange_again(&mut self, entries: Arc<Vec<Entry>>, cx: &mut Context<Self>) {
        let snapshot = Some(self.snapshot());
        self.arrange_and_install(entries, snapshot, cx);
    }

    fn arrange_and_install(
        &mut self,
        entries: Arc<Vec<Entry>>,
        snapshot: Option<Snapshot>,
        cx: &mut Context<Self>,
    ) {
        let entries = self.with_known_totals(entries, cx);
        let entries = self.with_known_media(entries, cx);
        let arrangement = self.arrangement(cx);
        let filter = self.filter.spec.clone();
        self.loader.arrange_generation += 1;
        if entries.len() <= SYNC_ARRANGE_LIMIT {
            let order = arrange(&entries, &arrangement, None);
            self.filter.unfiltered_len = order.len();
            let order = filter.apply(&entries, order, arrangement.sort.key);
            self.install(entries, order, arrangement, snapshot, cx);
            return;
        }
        let generation = self.loader.arrange_generation;
        let task = cx.background_executor().spawn(async move {
            let started = Instant::now();
            let order = arrange(&entries, &arrangement, None);
            let unfiltered = order.len();
            let order = filter.apply(&entries, order, arrangement.sort.key);
            log::debug!(
                "arranged {} entries in {:?}",
                entries.len(),
                started.elapsed()
            );
            (entries, order, unfiltered)
        });
        self.loader.arrange_task = Some(cx.spawn(async move |this, cx| {
            let (entries, order, unfiltered) = task.await;
            this.update(cx, |this, cx| {
                if this.loader.arrange_generation == generation {
                    this.filter.unfiltered_len = unfiltered;
                    this.install(entries, order, arrangement, snapshot, cx);
                }
            })
            .ok();
        }));
    }

    pub(super) fn install(
        &mut self,
        entries: Arc<Vec<Entry>>,
        order: Vec<u32>,
        arrangement: nf_core::Arrangement,
        snapshot: Option<Snapshot>,
        cx: &mut Context<Self>,
    ) {
        let order = Arc::new(order);
        let menu_target = self.file_ops.menu_target.and_then(|ix| self.entry(ix));
        let menu_target = menu_target.map(|entry| entry.path.clone());
        self.selection = match snapshot {
            Some(snapshot) => remap_selection(&snapshot, &entries, &order),
            None => Selection::default(),
        };
        self.entries = entries;
        self.order = order;
        self.arranged_with = arrangement;
        let menu_target = menu_target.and_then(|path| self.find_item(&path));
        self.file_ops.menu_target = menu_target.filter(|item| item.col == 0).map(|item| item.ix);
        if let Some(name) = self.pending_reveal.take() {
            // An item in a subfolder is listed once the comparison goes on,
            // but by then the user can have selected something else.
            let inside = name.contains('/');
            match self.index_of(&name) {
                _ if inside && !self.selection.is_empty() => {}
                Some(ix) => self.select_and_reveal(ix, cx),
                None if self.loader.loading || inside => self.pending_reveal = Some(name),
                None => {}
            }
        }
        self.apply_pending_file_ops(cx);
        self.focus_first_in_gallery(cx);
        self.media_after_install(cx);
        cx.emit(ListingEvent::Changed);
        cx.notify();
    }

    /// Watch the current folder while this listing is active (spec 17).
    pub(super) fn restart_watch(&mut self, cx: &mut Context<Self>) {
        self.restart_column_watches(cx);
        self.loader.watch_task = self.recents_poll(cx);
        let path = self.location.local_path().map(|p| p.to_path_buf());
        let (smart_folder, path) = match self.smart_folder_watched() {
            Some((file, folder)) => (Some(file), Some(folder)),
            None => (None, path),
        };
        if !self.active || (path.is_none() && !self.is_trash()) {
            return;
        }
        let (tx, mut rx) = futures::channel::mpsc::unbounded::<()>();
        // FSEvents, or 1 s polling for network and cloud folders (spec 17).
        let create = cx.background_executor().spawn(async move {
            let folders = match path {
                Some(path) => vec![path],
                None => super::trash::watched_folders(),
            };
            let watch = |folder: &std::path::PathBuf| {
                let tx = tx.clone();
                nf_core::watch::FolderWatch::new(folder, move || {
                    let _ = tx.unbounded_send(());
                })
            };
            folders.iter().map(watch).collect::<Vec<_>>()
        });
        self.loader.watch_task = Some(cx.spawn(async move |this, cx| {
            // Of a Smart Folder only its own file counts, not its neighbours.
            let changed = async |cx: &gpui::AsyncApp| {
                let file = smart_folder.clone()?;
                let read = async move { super::smart_folder::changed(&file) };
                Some(cx.background_executor().spawn(read).await)
            };
            let mut last = changed(cx).await;
            let _watchers = create.await;
            while rx.next().await.is_some() {
                // One batch per window, however many events arrive.
                cx.background_executor().timer(EVENT_BATCH).await;
                while rx.try_recv().is_ok() {}
                let now = changed(cx).await;
                if now.is_some() && now == last {
                    continue;
                }
                last = now;
                if this
                    .update(cx, |this, cx| this.on_folder_changed(cx))
                    .is_err()
                {
                    break;
                }
            }
        }));
    }
}

/// Carry a selection over to a new listing by item path (search results
/// and Recents can list several items of the same name).
fn remap_selection(snapshot: &Snapshot, entries: &[Entry], order: &[u32]) -> Selection {
    if snapshot.selection == Selection::default() {
        return Selection::default();
    }
    let index: HashMap<&Path, usize> = order
        .iter()
        .enumerate()
        .map(|(ix, &e)| (entries[e as usize].path.as_path(), ix))
        .collect();
    let old_path = |old_ix: usize| -> Option<&Path> {
        let e = *snapshot.order.get(old_ix)?;
        Some(snapshot.entries[e as usize].path.as_path())
    };
    snapshot.selection.remap(snapshot.order.len(), |old_ix| {
        old_path(old_ix).and_then(|p| index.get(p).copied())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use nf_core::tags::{self, Stored, Tag};

    #[test]
    fn both_passes_read_the_folder_itself() {
        let dir = tempfile::tempdir().unwrap();
        let garden = dir.path().join("Garden");
        std::fs::create_dir(&garden).unwrap();
        std::fs::write(garden.join("Plan.txt"), "x").unwrap();
        let red = Tag::new("Red", 6);
        tags::save(&garden, &Stored::from_tags(std::slice::from_ref(&red))).unwrap();

        let here = TabLocation::local(&garden);
        for cheap in [true, false] {
            let read = reader(&here, cheap).unwrap();
            let listed = load(read, here.local_path(), "test").unwrap();
            assert_eq!(listed.entries.len(), 1);
            let folder = listed.folder.unwrap();
            assert_eq!((folder.name.as_str(), &folder.path), ("Garden", &garden));
            assert!(folder.is_navigable_dir() && folder.modified.is_some());
            assert_eq!(folder.tags, std::slice::from_ref(&red));
        }

        std::fs::remove_dir_all(&garden).unwrap();
        let read = reader(&here, false).unwrap();
        assert!(load(read, here.local_path(), "test").is_err());
    }
}
