//! The disk usage tab's view (spec 40 F28): header, map, legend, and the
//! list of the largest items, for one folder of a scan.
//!
//! The view is the tab's content for every `TabLocation::DiskUsage`: zooming
//! into a folder is a navigation of the tab (so Back, Forward, Up and the
//! breadcrumb work), and the view is reused across them. The selection is
//! one path; the workspace reads it for its file commands (Move to Trash,
//! Reveal, Copy Path) and the inspector shows it.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use gpui::{
    div, prelude::*, px, App, Context, DragMoveEvent, EventEmitter, FocusHandle, Focusable,
    IntoElement, KeyDownEvent, Pixels, Point, Render, ScrollHandle, SharedString, Subscription,
    Task, Window,
};
use nf_core::disk_usage::{Category, DirId, Item, Scan, Tree};
use nf_core::space::SpaceInfo;
use nf_core::Entry;

use super::map::MapCache;
use super::store;
use crate::actions::disk_usage::{OpenUsageInNewTab, ShowInEnclosingFolder, ZoomInto};
use crate::actions::file_ops::{Command, FileCommand};
use crate::pane::{TabLocation, UsagePlace};
use crate::theme::ActiveTheme;
use crate::ui::MenuEntry;

/// Rows in the list.
const LIST_ROWS: usize = 100;
/// Progress is redrawn this often while a scan runs.
const POLL: Duration = Duration::from_millis(250);
pub(super) const LIST_HEIGHT: f32 = 240.0;
pub(super) const LIST_MIN: f32 = 90.0;
pub(super) const MAP_MIN: f32 = 140.0;

pub enum DiskUsageEvent {
    /// Show `location` in the tab (zoom in or out, a folder in a listing).
    Navigate {
        location: TabLocation,
        reveal: Option<String>,
    },
    OpenInNewTab(TabLocation),
    /// Another item is selected.
    SelectionChanged,
    /// Show this menu at `position` (window coordinates). The entries are
    /// taken by whoever shows it.
    ShowMenu {
        entries: Rc<RefCell<Option<Vec<MenuEntry>>>>,
        position: Point<Pixels>,
    },
}

/// What the list shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ListMode {
    #[default]
    Files,
    Folders,
}

/// A row of the list.
#[derive(Clone)]
pub(super) struct Row {
    pub path: PathBuf,
    pub name: SharedString,
    /// The folder that holds it, relative to the folder shown.
    pub place: SharedString,
    pub bytes: u64,
    pub category: Category,
    /// Last access of a file (what Get Info calls "Last opened").
    pub last_opened: Option<SystemTime>,
    /// A folder to zoom into (not a package).
    pub folder: bool,
    pub entry: Entry,
}

/// Payload of the divider drag.
pub(super) struct SplitDrag;

pub(super) struct EmptyDragView;

impl Render for EmptyDragView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

pub struct DiskUsageView {
    pub(super) place: UsagePlace,
    pub(super) scan: Arc<Scan>,
    focus_handle: FocusHandle,
    /// The scan's version the rows were made from.
    seen_version: u64,
    /// The folder shown, once the scan has it.
    pub(super) dir: Option<DirId>,
    pub(super) selected: Option<PathBuf>,
    /// The tile under the mouse.
    pub(super) hovered: Option<usize>,
    pub(super) list_mode: ListMode,
    pub(super) rows: Vec<Row>,
    pub(super) list_scroll: ScrollHandle,
    pub(super) map: Rc<RefCell<MapCache>>,
    pub(super) list_height: f32,
    /// The list's width in the last frame (which columns fit).
    pub(super) list_width: Rc<Cell<f32>>,
    /// The volume, when the scan is of a volume's root.
    pub(super) space: Option<SpaceInfo>,
    poll: Option<Task<()>>,
    _observe: Subscription,
}

impl EventEmitter<DiskUsageEvent> for DiskUsageView {}

impl Focusable for DiskUsageView {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl DiskUsageView {
    pub fn new(place: UsagePlace, cx: &mut Context<Self>) -> Self {
        let scan = store::scan_for(&place.root, cx);
        let observe = cx.observe_global::<store::Scans>(|this, cx| this.sync(cx));
        let mut view = DiskUsageView {
            place,
            scan,
            focus_handle: cx.focus_handle(),
            seen_version: u64::MAX,
            dir: None,
            selected: None,
            hovered: None,
            list_mode: ListMode::default(),
            rows: Vec::new(),
            list_scroll: ScrollHandle::new(),
            map: Rc::default(),
            list_height: LIST_HEIGHT,
            list_width: Rc::default(),
            space: None,
            poll: None,
            _observe: observe,
        };
        view.load_space(cx);
        view.sync(cx);
        view.start_polling(cx);
        view
    }

    /// Show another folder (the tab navigated).
    pub fn set_place(&mut self, place: UsagePlace, cx: &mut Context<Self>) {
        let root_changed = place.root != self.place.root;
        let covered = place.root.starts_with(self.scan.root())
            && matches!(
                self.scan.phase(),
                nf_core::disk_usage::Phase::Running | nf_core::disk_usage::Phase::Done
            );
        if !covered {
            self.scan = store::scan_for(&place.root, cx);
            self.start_polling(cx);
        }
        if root_changed {
            self.space = None;
        }
        self.place = place;
        if root_changed {
            self.load_space(cx);
        }
        self.hovered = None;
        self.seen_version = u64::MAX;
        self.list_scroll.set_offset(gpui::point(px(0.), px(0.)));
        self.sync(cx);
    }

    /// Statfs of the scanned volume, for its "System and other" tile.
    fn load_space(&mut self, cx: &mut Context<Self>) {
        let root = self.place.root.clone();
        let task = cx.background_executor().spawn(async move {
            nf_core::space::is_volume_root(&root)
                .then(|| nf_core::space::space_info(&root).ok())
                .flatten()
        });
        cx.spawn(async move |this, cx| {
            let space = task.await;
            this.update(cx, |this, cx| {
                this.space = space;
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Redraw now and then while the scan runs.
    fn start_polling(&mut self, cx: &mut Context<Self>) {
        let scan = self.scan.clone();
        if !scan.is_running() {
            self.poll = None;
            return;
        }
        self.poll = Some(cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(POLL).await;
            let running = scan.is_running();
            let current = this
                .update(cx, |this, cx| {
                    let current = Arc::ptr_eq(&this.scan, &scan);
                    if current {
                        this.sync(cx);
                        cx.notify();
                    }
                    current
                })
                .unwrap_or(false);
            if !current || !running {
                break;
            }
        }));
    }

    /// Catch up with the scan: the folder, the rows, the selection.
    fn sync(&mut self, cx: &mut Context<Self>) {
        let version = self.scan.version();
        if version == self.seen_version {
            return;
        }
        self.seen_version = version;
        let tree = self.scan.tree();
        self.dir = tree.find(&self.place.path);
        self.rows = match self.dir {
            Some(dir) => rows(&tree, dir, self.list_mode),
            None => Vec::new(),
        };
        let selection_gone = self
            .selected
            .as_ref()
            .is_some_and(|p| tree.find_item(p).is_none());
        drop(tree);
        if selection_gone && !self.scan.is_running() {
            self.selected = None;
            cx.emit(DiskUsageEvent::SelectionChanged);
        }
        cx.notify();
    }

    pub(super) fn set_list_mode(&mut self, mode: ListMode, cx: &mut Context<Self>) {
        if self.list_mode != mode {
            self.list_mode = mode;
            self.seen_version = u64::MAX;
            self.list_scroll.set_offset(gpui::point(px(0.), px(0.)));
            self.sync(cx);
        }
    }

    pub(super) fn select(&mut self, path: Option<PathBuf>, cx: &mut Context<Self>) {
        if self.selected != path {
            self.selected = path;
            cx.emit(DiskUsageEvent::SelectionChanged);
            cx.notify();
        }
    }

    /// The selected item's path (the workspace's file commands act on it).
    pub fn selected_paths(&self) -> Vec<PathBuf> {
        self.selected.iter().cloned().collect()
    }

    /// The selected item as a listing entry, for the inspector.
    pub fn selected_entry(&self) -> Option<Entry> {
        let path = self.selected.as_ref()?;
        let tree = self.scan.tree();
        let item = tree.find_item(path)?;
        Some(entry_for(&tree, item, path.clone()))
    }

    /// Double-click or Return: zoom into a folder, open anything else.
    pub(super) fn activate(
        &mut self,
        path: PathBuf,
        folder: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if folder {
            self.zoom(path, cx);
        } else {
            window.dispatch_action(
                Box::new(FileCommand {
                    command: Command::Open,
                    targets: vec![path],
                    anchor: None,
                }),
                cx,
            );
        }
    }

    /// Show the folder at `path` (inside the scan).
    pub(super) fn zoom(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if !path.starts_with(&self.place.root) || path == self.place.path {
            return;
        }
        let location = TabLocation::DiskUsage(UsagePlace {
            root: self.place.root.clone(),
            path,
        });
        cx.emit(DiskUsageEvent::Navigate {
            location,
            reveal: None,
        });
    }

    /// The scan of `root` instead (the Home / Macintosh HD switch).
    pub(super) fn show_root(&mut self, root: PathBuf, cx: &mut Context<Self>) {
        if root != self.place.root {
            cx.emit(DiskUsageEvent::Navigate {
                location: TabLocation::disk_usage(root),
                reveal: None,
            });
        }
    }

    pub(super) fn rescan(&mut self, cx: &mut Context<Self>) {
        self.scan = store::rescan(&self.place.root, cx);
        self.seen_version = u64::MAX;
        self.sync(cx);
        self.start_polling(cx);
    }

    pub(super) fn stop(&mut self, cx: &mut Context<Self>) {
        self.scan.cancel();
        cx.notify();
    }

    /// The right-click menu of the item at `path`.
    pub(super) fn show_menu(
        &mut self,
        path: PathBuf,
        folder: bool,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        self.select(Some(path.clone()), cx);
        let entries = super::menu::item_menu(&self.place, &path, folder);
        cx.emit(DiskUsageEvent::ShowMenu {
            entries: Rc::new(RefCell::new(Some(entries))),
            position,
        });
    }

    /// The selection's menu, from the keyboard (Show Context Menu).
    pub fn show_selection_menu(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(path) = self.selected.clone() else {
            return;
        };
        let folder = {
            let tree = self.scan.tree();
            matches!(tree.find_item(&path), Some(Item::Dir(d)) if !tree.dir(d).is_package())
        };
        self.show_menu(path, folder, position, cx);
    }

    pub(super) fn show_in_folder(&mut self, path: &Path, cx: &mut Context<Self>) {
        if let Some(parent) = path.parent() {
            cx.emit(DiskUsageEvent::Navigate {
                location: TabLocation::local(parent),
                reveal: path.file_name().map(|n| n.to_string_lossy().into_owned()),
            });
        }
    }

    pub(super) fn open_in_new_tab(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        cx.emit(DiskUsageEvent::OpenInNewTab(TabLocation::DiskUsage(
            UsagePlace {
                root: self.place.root.clone(),
                path,
            },
        )));
    }

    /// ↑ / ↓ in the list, Return to open.
    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keys = &event.keystroke;
        if keys.modifiers.modified() {
            return;
        }
        let index = self
            .selected
            .as_ref()
            .and_then(|p| self.rows.iter().position(|r| &r.path == p));
        match keys.key.as_str() {
            "down" | "up" if !self.rows.is_empty() => {
                let next = match (index, keys.key.as_str()) {
                    (None, _) => 0,
                    (Some(i), "down") => (i + 1).min(self.rows.len() - 1),
                    (Some(i), _) => i.saturating_sub(1),
                };
                let path = self.rows[next].path.clone();
                self.select(Some(path), cx);
                self.list_scroll.scroll_to_item(next);
                cx.stop_propagation();
            }
            "enter" => {
                if let Some(path) = self.selected.clone() {
                    let folder = {
                        let tree = self.scan.tree();
                        matches!(tree.find_item(&path), Some(Item::Dir(d)) if !tree.dir(d).is_package())
                    };
                    self.activate(path, folder, window, cx);
                    cx.stop_propagation();
                }
            }
            "escape" if self.selected.is_some() => {
                self.select(None, cx);
                cx.stop_propagation();
            }
            _ => {}
        }
    }

    fn on_split_drag(&mut self, event: &DragMoveEvent<SplitDrag>, cx: &mut Context<Self>) {
        let bottom = f32::from(event.bounds.bottom());
        let top = f32::from(event.bounds.top());
        let y = f32::from(event.event.position.y);
        let max = (bottom - top - MAP_MIN - 80.0).max(LIST_MIN);
        let height = (bottom - y).clamp(LIST_MIN, max);
        if (height - self.list_height).abs() >= 0.5 {
            self.list_height = height;
            cx.notify();
        }
    }
}

/// The list's rows for folder `dir`.
fn rows(tree: &Tree, dir: DirId, mode: ListMode) -> Vec<Row> {
    let base = tree.path_of(dir);
    let items: Vec<Item> = match mode {
        ListMode::Files => tree.largest_files(dir, LIST_ROWS),
        ListMode::Folders => tree
            .largest_folders(dir, LIST_ROWS)
            .into_iter()
            .map(Item::Dir)
            .collect(),
    };
    items
        .into_iter()
        .map(|item| {
            let path = tree.item_path(item);
            let place = path
                .parent()
                .and_then(|p| p.strip_prefix(&base).ok())
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default();
            let entry = entry_for(tree, item, path.clone());
            let (category, folder, accessed) = match item {
                Item::Dir(d) => {
                    let d = tree.dir(d);
                    (d.main_category(), !d.is_package(), 0)
                }
                Item::File { dir, index } => {
                    let f = tree.file(dir, index);
                    (f.category, false, f.accessed)
                }
            };
            Row {
                name: entry.name.clone().into(),
                place: if place.is_empty() {
                    nf_core::entry::display_name(&base).into()
                } else {
                    place.into()
                },
                bytes: tree.item_bytes(item),
                category,
                last_opened: time(accessed),
                folder,
                entry,
                path,
            }
        })
        .collect()
}

/// Seconds since 1970 as a time (`None` for 0: unknown).
fn time(secs: i64) -> Option<SystemTime> {
    (secs > 0).then(|| UNIX_EPOCH + Duration::from_secs(secs as u64))
}

/// A listing entry for an item of the tree (no disk access).
fn entry_for(tree: &Tree, item: Item, path: PathBuf) -> Entry {
    let (is_dir, is_package, bytes, modified) = match item {
        Item::Dir(d) => {
            let d = tree.dir(d);
            (true, d.is_package(), d.bytes, d.modified)
        }
        Item::File { dir, index } => {
            let f = tree.file(dir, index);
            (false, false, f.bytes, f.modified)
        }
    };
    let name = nf_core::entry::display_name(&path);
    Entry {
        kind: Arc::from(nf_core::kind::describe(&name, is_dir, is_package)),
        is_hidden: name.starts_with('.'),
        name,
        path,
        is_dir,
        is_symlink: false,
        is_package,
        has_custom_icon: false,
        size: Some(bytes),
        modified: time(modified),
        created: None,
        added: None,
        last_opened: None,
        media: None,
        tags: Vec::new(),
        mode: if is_dir { 0o755 } else { 0o644 },
    }
}

impl Render for DiskUsageView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let list_height = self.list_height;
        div()
            .id("disk-usage")
            .key_context("DiskUsage")
            .track_focus(&self.focus_handle)
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.background)
            .text_color(theme.text)
            .on_key_down(cx.listener(Self::on_key))
            .on_action(cx.listener(|this, a: &ZoomInto, _, cx| this.zoom(a.path.clone(), cx)))
            .on_action(cx.listener(|this, a: &OpenUsageInNewTab, _, cx| {
                this.open_in_new_tab(a.path.clone(), cx)
            }))
            .on_action(cx.listener(|this, a: &ShowInEnclosingFolder, _, cx| {
                this.show_in_folder(&a.path, cx)
            }))
            .on_drag_move(
                cx.listener(|this, event: &DragMoveEvent<SplitDrag>, _, cx| {
                    this.on_split_drag(event, cx)
                }),
            )
            .child(super::header::render(self, window, cx))
            .child(
                div()
                    .flex_1()
                    .min_h(px(MAP_MIN))
                    .px(px(8.))
                    .pt(px(6.))
                    .child(super::map::render(self, window, cx)),
            )
            .child(super::header::legend(self, cx))
            .child(super::list::divider(cx))
            .child(
                div()
                    .flex_none()
                    .h(px(list_height))
                    .child(super::list::render(self, window, cx)),
            )
    }
}
