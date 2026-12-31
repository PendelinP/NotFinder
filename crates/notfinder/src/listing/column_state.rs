//! Column view data (spec 12 "Column view", spec 17): the first column is
//! the listing itself; every further column is a listing of its own, with
//! its own cheap (names-only) reader, watcher, selection and scroll. Folders
//! listed recently are cached so reopening a column is instant; a cached
//! column stays visible while it is read again.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use futures::StreamExt;
use gpui::{App, Context, ScrollHandle, Task, UniformListScrollHandle};
use nf_core::{arrange, Arrangement, Entry, ListError};

use super::column_resize::ColumnDrag;
use super::column_widths::{ColumnViewWidths, FitCache};
use super::selection::Selection;
use super::{Listing, ListingEvent, ViewMode};

/// Folders whose listings are kept for reopening.
const CACHE_LIMIT: usize = 64;
/// Coalescing window for file-system events.
const EVENT_BATCH: Duration = Duration::from_millis(100);

#[derive(Default)]
pub(super) struct Columns {
    /// The columns after the first: `list[0]` is column 1.
    pub list: Vec<DeepColumn>,
    /// The column with the keyboard focus (0 = the listing's own column).
    pub focus: usize,
    /// Horizontal scroll of the row of columns.
    pub hscroll: ScrollHandle,
    /// Recently listed folders, newest last.
    cache: Vec<(PathBuf, Arc<Vec<Entry>>)>,
    next_id: u64,
    /// The first column's order when the chain of columns was last checked.
    checked: Option<Arc<Vec<u32>>>,
    /// Whether hidden items were shown when the columns were arranged.
    show_hidden: bool,
    /// The columns' widths (spec 40 F35); kept when the columns restart.
    pub widths: ColumnViewWidths,
    /// The widths in the last frame, first column first.
    pub on_screen: Vec<f32>,
    /// A column edge being dragged.
    pub drag: Option<ColumnDrag>,
    /// The first column's fitted width.
    pub first_fit: Option<FitCache>,
}

pub(super) enum ColumnLoad {
    Loading,
    Ready,
    Failed(ListError),
}

/// One column after the first.
pub(super) struct DeepColumn {
    id: u64,
    pub path: PathBuf,
    entries: Arc<Vec<Entry>>,
    order: Arc<Vec<u32>>,
    pub selection: Selection,
    pub scroll: UniformListScrollHandle,
    pub state: ColumnLoad,
    loading: bool,
    reload_queued: bool,
    load_task: Option<Task<()>>,
    watch_task: Option<Task<()>>,
    /// A name to select once a listing contains it (after a rename).
    pending_select: Option<String>,
    /// The column's fitted width (spec 40 F35).
    pub fit: Option<FitCache>,
}

impl DeepColumn {
    pub fn len(&self) -> usize {
        self.order.len()
    }

    /// The display order, for the fitted width's cache.
    pub fn order(&self) -> &Arc<Vec<u32>> {
        &self.order
    }

    /// Whether the column is still being read for the first time.
    pub fn is_loading_empty(&self) -> bool {
        matches!(self.state, ColumnLoad::Loading) && self.order.is_empty()
    }

    pub fn entry(&self, ix: usize) -> Option<&Entry> {
        self.order.get(ix).map(|&i| &self.entries[i as usize])
    }

    pub fn focused_entry(&self) -> Option<&Entry> {
        self.selection.focused().and_then(|ix| self.entry(ix))
    }

    pub fn selected_entries(&self) -> Vec<&Entry> {
        self.selection
            .sorted()
            .into_iter()
            .filter_map(|ix| self.entry(ix))
            .collect()
    }

    /// Every item in the column's folder, hidden ones included.
    pub fn entries(&self) -> impl Iterator<Item = &Entry> {
        self.entries.iter()
    }

    /// Every name in the column's folder, hidden ones included.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|e| e.name.as_str())
    }

    fn index_of(&self, name: &str) -> Option<usize> {
        self.order
            .iter()
            .position(|&i| self.entries[i as usize].name == name)
    }

    /// Show what the tag picker changed until the column is read again.
    pub fn apply_tag_edit(&mut self, edit: &super::TagEdit) {
        edit.apply_to(&mut self.entries);
    }

    /// Select the pending name if the column lists it now.
    fn apply_pending_select(&mut self) {
        let Some(name) = self.pending_select.take() else {
            return;
        };
        match self.index_of(&name) {
            Some(ix) => self.selection.click(ix),
            None => self.pending_select = Some(name),
        }
    }
}

impl Columns {
    /// Columns whose default width is `width` (the last ⌥-drag anywhere).
    pub fn with_default_width(width: f32) -> Self {
        Columns {
            widths: ColumnViewWidths::new(width),
            ..Default::default()
        }
    }

    /// Drop every column after the first (another folder, another view).
    pub fn clear(&mut self) {
        self.list.clear();
        self.focus = 0;
        self.checked = None;
    }

    fn position(&self, id: u64) -> Option<usize> {
        self.list.iter().position(|c| c.id == id)
    }

    fn cached(&mut self, path: &Path) -> Option<Arc<Vec<Entry>>> {
        let i = self.cache.iter().position(|(p, _)| p == path)?;
        let hit = self.cache.remove(i);
        let entries = hit.1.clone();
        self.cache.push(hit);
        Some(entries)
    }

    fn remember(&mut self, path: PathBuf, entries: Arc<Vec<Entry>>) {
        self.cache.retain(|(p, _)| *p != path);
        self.cache.push((path, entries));
        if self.cache.len() > CACHE_LIMIT {
            self.cache.remove(0);
        }
    }

    /// Forget cached listings (refresh).
    fn invalidate_cache(&mut self) {
        self.cache.clear();
    }
}

/// A column's entries and their display order.
type ColumnListing = (Arc<Vec<Entry>>, Arc<Vec<u32>>);

/// Folders first by natural name, hidden items per preference.
fn column_arrangement(show_hidden: bool) -> Arrangement {
    Arrangement {
        show_hidden,
        ..Default::default()
    }
}

/// Carry a column's selection over to a new listing of the same folder.
fn remap(old: &DeepColumn, entries: &[Entry], order: &[u32]) -> Selection {
    let names: std::collections::HashMap<&str, usize> = order
        .iter()
        .enumerate()
        .map(|(ix, &i)| (entries[i as usize].name.as_str(), ix))
        .collect();
    old.selection.remap(old.order.len(), |ix| {
        old.entry(ix)
            .and_then(|e| names.get(e.name.as_str()).copied())
    })
}

impl Listing {
    /// The focused column after the first, in Column view.
    pub(super) fn focused_deep_column(&self) -> Option<&DeepColumn> {
        let columns = &self.views.columns;
        if self.view_mode != ViewMode::Columns || columns.focus == 0 {
            return None;
        }
        columns.list.get(columns.focus - 1)
    }

    /// Items in column `col` (0 = the listing).
    pub(super) fn column_len(&self, col: usize) -> usize {
        match col {
            0 => self.order.len(),
            _ => self.views.columns.list.get(col - 1).map_or(0, |c| c.len()),
        }
    }

    pub(super) fn column_entry(&self, col: usize, ix: usize) -> Option<&Entry> {
        match col {
            0 => self.entry(ix),
            _ => self.views.columns.list.get(col - 1)?.entry(ix),
        }
    }

    pub(super) fn column_selection(&self, col: usize) -> Option<&Selection> {
        match col {
            0 => Some(&self.selection),
            _ => self.views.columns.list.get(col - 1).map(|c| &c.selection),
        }
    }

    pub(super) fn column_selection_mut(&mut self, col: usize) -> Option<&mut Selection> {
        match col {
            0 => Some(&mut self.selection),
            _ => self
                .views
                .columns
                .list
                .get_mut(col - 1)
                .map(|c| &mut c.selection),
        }
    }

    /// Select `name` in the column that lists `folder` once it is listed
    /// there (after a rename; the column's watcher re-lists it). False
    /// when no column lists `folder`.
    pub(super) fn select_in_column(
        &mut self,
        folder: &Path,
        name: String,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(column) = self
            .views
            .columns
            .list
            .iter_mut()
            .find(|c| c.path == folder)
        else {
            return false;
        };
        column.pending_select = Some(name);
        column.apply_pending_select();
        cx.notify();
        true
    }

    /// The folder a column lists.
    pub fn column_folder(&self, col: usize) -> Option<PathBuf> {
        match col {
            0 => self.location.local_path().map(Path::to_path_buf),
            _ => self.views.columns.list.get(col - 1).map(|c| c.path.clone()),
        }
    }

    /// The folder new items go to: in Column view the focused column's
    /// folder, else the listing's folder (spec 12 "Paste targets the folder
    /// of the focused column").
    pub fn target_folder(&self) -> Option<PathBuf> {
        match self.view_mode {
            ViewMode::Columns => self.column_folder(self.views.columns.focus),
            _ => self.location.local_path().map(Path::to_path_buf),
        }
    }

    /// Close the columns right of column `col`.
    pub(super) fn close_columns_after(&mut self, col: usize) {
        let columns = &mut self.views.columns;
        columns.list.truncate(col);
        columns.focus = columns.focus.min(col);
    }

    /// Show the column of the focused item of column `col` if it is a
    /// folder; otherwise just close the columns after `col`.
    pub(super) fn open_column_for_focus(&mut self, col: usize, cx: &mut Context<Self>) {
        let folder = self
            .column_selection(col)
            .and_then(|s| s.focused().filter(|&f| s.is_selected(f)))
            .and_then(|ix| self.column_entry(col, ix))
            .filter(|e| e.is_navigable_dir())
            .map(|e| crate::sidebar::direct_path(&e.path, cx).into_owned());
        match folder {
            Some(path) if self.location.local_path().is_some() => self.open_column(col, path, cx),
            _ => self.close_columns_after(col),
        }
    }

    /// Open a column listing `folder` right of column `col`.
    fn open_column(&mut self, col: usize, folder: PathBuf, cx: &mut Context<Self>) {
        if self
            .views
            .columns
            .list
            .get(col)
            .is_some_and(|c| c.path == folder)
        {
            // Already open: keep it (and the columns after it).
            return;
        }
        self.close_columns_after(col);
        let columns = &mut self.views.columns;
        columns.next_id += 1;
        let id = columns.next_id;
        let show_hidden = crate::prefs::prefs(cx).listing.show_hidden_files;
        self.views.columns.show_hidden = show_hidden;
        let (entries, order, state) = match self.views.columns.cached(&folder) {
            Some(entries) => {
                let order = arrange(&entries, &column_arrangement(show_hidden), None);
                (entries, Arc::new(order), ColumnLoad::Ready)
            }
            None => (Arc::default(), Arc::default(), ColumnLoad::Loading),
        };
        self.views.columns.list.push(DeepColumn {
            id,
            path: folder,
            entries,
            order,
            selection: Selection::default(),
            scroll: UniformListScrollHandle::new(),
            state,
            loading: false,
            reload_queued: false,
            load_task: None,
            watch_task: None,
            pending_select: None,
            fit: None,
        });
        // Bring the new column into view (spec 12, recommended).
        let last = self.views.columns.list.len();
        self.views.columns.hscroll.scroll_to_item(last);
        self.load_column(id, cx);
        self.watch_column(id, cx);
    }

    /// Read a column's folder off the main thread: the names, then what
    /// Finder keeps on the items (tags, custom icons). A new column shows
    /// the names while the rest is read; a refresh changes both at once.
    fn load_column(&mut self, id: u64, cx: &mut Context<Self>) {
        let show_hidden = crate::prefs::prefs(cx).listing.show_hidden_files;
        let Some(column) = self
            .views
            .columns
            .position(id)
            .map(|i| &mut self.views.columns.list[i])
        else {
            return;
        };
        if column.loading {
            column.reload_queued = true;
            return;
        }
        column.loading = true;
        let is_new = !matches!(column.state, ColumnLoad::Ready);
        let path = column.path.clone();
        let read = cx.background_executor().spawn(async move {
            nf_core::list_names(&path).map(|entries| {
                let order = arrange(&entries, &column_arrangement(show_hidden), None);
                (Arc::new(entries), Arc::new(order))
            })
        });
        column.load_task = Some(cx.spawn(async move |this, cx| {
            let mut result = read.await;
            if let Ok((names, order)) = &result {
                let names = names.clone();
                if is_new {
                    let first = Ok((names.clone(), order.clone()));
                    this.update(cx, |this, cx| this.install_column(id, first, false, cx))
                        .ok();
                }
                let complete = cx
                    .background_executor()
                    .spawn(async move { nf_core::listing::with_finder_attributes(&names) })
                    .await;
                if let Some(entries) = complete {
                    // A new order, for what is cached by it (fitted widths).
                    let order = Arc::new(order.to_vec());
                    result = Ok((Arc::new(entries), order));
                }
            }
            this.update(cx, |this, cx| this.install_column(id, result, true, cx))
                .ok();
        }));
    }

    /// Show what was read. `last` is false while more follows.
    fn install_column(
        &mut self,
        id: u64,
        result: Result<ColumnListing, ListError>,
        last: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(index) = self.views.columns.position(id) else {
            return;
        };
        let column = &mut self.views.columns.list[index];
        column.loading = !last;
        match result {
            Ok((entries, order)) => {
                column.selection = remap(column, &entries, &order);
                column.entries = entries.clone();
                column.order = order;
                column.state = ColumnLoad::Ready;
                column.apply_pending_select();
                let path = column.path.clone();
                self.views.columns.remember(path, entries);
                // A folder whose column was open may have gone.
                self.check_column_after(index + 1, cx);
                // A new folder or file waiting for its inline rename.
                self.apply_pending_column_rename(cx);
            }
            Err(error) => {
                column.state = ColumnLoad::Failed(error);
                column.entries = Arc::default();
                column.order = Arc::default();
                column.selection.reset();
                self.close_columns_after(index + 1);
            }
        }
        let queued = last
            && self
                .views
                .columns
                .position(id)
                .is_some_and(|i| std::mem::take(&mut self.views.columns.list[i].reload_queued));
        if queued {
            self.load_column(id, cx);
        }
        cx.emit(ListingEvent::Changed);
        cx.notify();
    }

    /// Close column `col + 1` and the ones after it if column `col` no
    /// longer lists the folder that opened it.
    fn check_column_after(&mut self, col: usize, cx: &App) {
        let Some(next) = self.views.columns.list.get(col) else {
            return;
        };
        let present = (0..self.column_len(col)).any(|ix| {
            self.column_entry(col, ix)
                .is_some_and(|e| crate::sidebar::direct_path(&e.path, cx) == next.path)
        });
        if !present {
            self.close_columns_after(col);
        }
    }

    /// After the first column was re-listed: drop columns whose folder
    /// vanished. After ⇧⌘.: show or hide hidden items in every column.
    /// Cheap when nothing changed.
    pub(super) fn validate_columns(&mut self, cx: &mut Context<Self>) {
        if self.views.columns.list.is_empty() {
            return;
        }
        let show_hidden = crate::prefs::prefs(cx).listing.show_hidden_files;
        if show_hidden != self.views.columns.show_hidden {
            self.views.columns.show_hidden = show_hidden;
            for column in &mut self.views.columns.list {
                let order = Arc::new(arrange(
                    &column.entries,
                    &column_arrangement(show_hidden),
                    None,
                ));
                column.selection = remap(column, &column.entries, &order);
                column.order = order;
            }
        }
        if let Some(checked) = &self.views.columns.checked {
            if Arc::ptr_eq(checked, &self.order) {
                return;
            }
        }
        self.views.columns.checked = Some(self.order.clone());
        self.check_column_after(0, cx);
    }

    /// Refresh (⌘R, or the first column changed): forget the cached
    /// listings and read the open columns again, keeping their rows on
    /// screen meanwhile.
    pub(super) fn reload_columns(&mut self, cx: &mut Context<Self>) {
        self.views.columns.invalidate_cache();
        let ids: Vec<u64> = self.views.columns.list.iter().map(|c| c.id).collect();
        for id in ids {
            self.load_column(id, cx);
        }
    }

    /// Watch every open column while the listing is active (spec 17).
    pub(super) fn restart_column_watches(&mut self, cx: &mut Context<Self>) {
        let ids: Vec<u64> = self.views.columns.list.iter().map(|c| c.id).collect();
        for id in ids {
            self.watch_column(id, cx);
        }
    }

    fn watch_column(&mut self, id: u64, cx: &mut Context<Self>) {
        let active = self.active;
        let Some(index) = self.views.columns.position(id) else {
            return;
        };
        let column = &mut self.views.columns.list[index];
        column.watch_task = None;
        if !active {
            return;
        }
        let path = column.path.clone();
        let (tx, mut rx) = futures::channel::mpsc::unbounded::<()>();
        // FSEvents, or polling for network and cloud folders (spec 17).
        // Starting it blocks (statfs, canonicalize), so it runs off-thread.
        let create = cx.background_executor().spawn(async move {
            nf_core::watch::FolderWatch::new(&path, move || {
                let _ = tx.unbounded_send(());
            })
        });
        column.watch_task = Some(cx.spawn(async move |this, cx| {
            let _watcher = create.await;
            while rx.next().await.is_some() {
                cx.background_executor().timer(EVENT_BATCH).await;
                while rx.try_recv().is_ok() {}
                if this
                    .update(cx, |this, cx| this.load_column(id, cx))
                    .is_err()
                {
                    break;
                }
            }
        }));
    }

    /// The item a right-click at index `ix` refers to and whether it is
    /// selected: in Column view an item of the focused column (`true` in
    /// the third place when that is a further column), else the listing's
    /// item at display index `ix`.
    pub fn context_item(&self, ix: usize) -> Option<(&Entry, bool, bool)> {
        match self.focused_deep_column() {
            Some(column) => column
                .entry(ix)
                .map(|e| (e, column.selection.is_selected(ix), true)),
            None => self
                .entry(ix)
                .map(|e| (e, self.selection.is_selected(ix), false)),
        }
    }

    /// The focused item's index for the keyboard context menu (⇧F10): in
    /// Column view, of the focused column.
    pub fn context_focus(&self) -> Option<usize> {
        match self.focused_deep_column() {
            Some(column) => column.selection.focused(),
            None => self.selection.focused(),
        }
    }
}
