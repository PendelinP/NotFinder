//! NotFinder's own folder picker (spec 40 F31), used instead of
//! the macOS panels: places on the left (Favorites, Devices, Bookmarks,
//! Recent folders), the subfolders of the current folder on the right.
//! Click selects, double-click or → opens, ← or ⌘↑ goes up, Esc or Cancel
//! closes.
//!
//! [`Pick::Folder`]: Return or Choose picks the selected folder (the
//! current one when none is selected). [`Pick::File`]: files of the given
//! types are listed after the folders; Return or a double-click opens a
//! folder and picks a file, Choose needs a file selected.

mod folders;
mod render;

use std::path::{Path, PathBuf};

use gpui::{
    App, AppContext, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable,
    KeyDownEvent, ScrollHandle, Window,
};

use crate::settings::SettingsView;
use crate::workspace::overlays::Placement;
use crate::workspace::Workspace;
use folders::{Item, Place};

/// What the picker picks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    Folder,
    /// A file with one of these extensions (lower case).
    File(&'static [&'static str]),
}

type OnChoose = Box<dyn FnOnce(PathBuf, &mut Window, &mut App)>;

/// How many Recent folders the picker lists.
const RECENT: usize = 5;

pub struct FolderPicker {
    title: &'static str,
    pick: Pick,
    current: PathBuf,
    items: Vec<Item>,
    selected: Option<usize>,
    loading: bool,
    /// Counts opens, so a slow read of a folder left meanwhile is dropped.
    generation: usize,
    /// The folder to select once listed (the one we came up from).
    reselect: Option<String>,
    sections: Vec<(&'static str, Vec<Place>)>,
    scroll: ScrollHandle,
    focus_handle: FocusHandle,
    on_choose: Option<OnChoose>,
}

impl EventEmitter<DismissEvent> for FolderPicker {}

impl Focusable for FolderPicker {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl FolderPicker {
    /// A picker titled `title` opened at `start`; `on_choose` gets the
    /// chosen folder or file.
    pub fn new(
        title: &'static str,
        pick: Pick,
        start: PathBuf,
        on_choose: impl FnOnce(PathBuf, &mut Window, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut picker = FolderPicker {
            title,
            pick,
            current: start.clone(),
            items: Vec::new(),
            selected: None,
            loading: true,
            generation: 0,
            reselect: None,
            sections: places(cx),
            scroll: ScrollHandle::new(),
            focus_handle: cx.focus_handle(),
            on_choose: Some(Box::new(on_choose)),
        };
        picker.open(start, cx);
        picker.add_devices(cx);
        picker
    }

    /// Show the subfolders (and wanted files) of `folder`.
    fn open(&mut self, folder: PathBuf, cx: &mut Context<Self>) {
        self.current = folder.clone();
        self.items.clear();
        self.selected = None;
        self.loading = true;
        self.reselect = None;
        self.generation += 1;
        let generation = self.generation;
        let extensions = match self.pick {
            Pick::Folder => &[][..],
            Pick::File(extensions) => extensions,
        };
        let read = cx.background_spawn(async move { folders::items(&folder, extensions) });
        cx.spawn(async move |this, cx| {
            let found = read.await;
            this.update(cx, |this, cx| {
                if this.generation == generation {
                    this.show(found, cx);
                }
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn show(&mut self, items: Vec<Item>, cx: &mut Context<Self>) {
        self.items = items;
        self.loading = false;
        let back_from = self.reselect.take();
        match back_from.and_then(|name| self.items.iter().position(|i| i.name == name)) {
            Some(ix) => self.select(ix, cx),
            None => cx.notify(),
        }
    }

    /// Mounted volumes block on the disk: listed once they are read.
    fn add_devices(&mut self, cx: &mut Context<Self>) {
        let boot = crate::sidebar::boot_volume_name(cx);
        let read = cx.background_spawn(async { nf_core::volumes::list_volumes() });
        cx.spawn(async move |this, cx| {
            let volumes = read.await;
            this.update(cx, |this, cx| {
                let devices = volumes
                    .into_iter()
                    .map(|volume| Place {
                        label: if volume.is_boot {
                            boot.clone()
                        } else {
                            volume.name
                        },
                        path: volume.path,
                    })
                    .collect();
                this.sections.insert(1, ("Devices", devices));
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn open_selected(&mut self, cx: &mut Context<Self>) {
        if let Some(folder) = self.selected_item().filter(|i| i.is_dir) {
            let folder = self.current.join(&folder.name);
            self.open(folder, cx);
        }
    }

    /// Return or a double-click: in file mode a folder is opened, a file
    /// picked; in folder mode the folder is picked.
    fn activate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let is_folder = self.selected_item().is_some_and(|i| i.is_dir);
        match self.pick {
            Pick::File(_) if is_folder => self.open_selected(cx),
            _ => self.choose(window, cx),
        }
    }

    fn open_parent(&mut self, cx: &mut Context<Self>) {
        if let Some(parent) = self.current.parent().map(Path::to_path_buf) {
            let child = self
                .current
                .file_name()
                .map(|n| n.to_string_lossy().into_owned());
            self.open(parent, cx);
            // Keep the folder we came from selected once listed.
            self.reselect = child;
        }
    }

    fn selected_item(&self) -> Option<&Item> {
        self.items.get(self.selected?)
    }

    /// What Choose would pick, if anything.
    fn choice(&self) -> Option<PathBuf> {
        let selected = self.selected_item();
        match self.pick {
            Pick::Folder => Some(match selected {
                Some(item) => self.current.join(&item.name),
                None => self.current.clone(),
            }),
            Pick::File(_) => selected
                .filter(|item| !item.is_dir)
                .map(|item| self.current.join(&item.name)),
        }
    }

    fn select(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.selected = Some(ix);
        self.scroll.scroll_to_item(ix);
        cx.notify();
    }

    fn step(&mut self, by: isize, cx: &mut Context<Self>) {
        let Some(last) = self.items.len().checked_sub(1) else {
            return;
        };
        let ix = match self.selected {
            None if by > 0 => 0,
            None => last,
            Some(ix) => ix.saturating_add_signed(by).min(last),
        };
        self.select(ix, cx);
    }

    fn choose(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(chosen) = self.choice() else {
            return;
        };
        cx.emit(DismissEvent);
        if let Some(on_choose) = self.on_choose.take() {
            on_choose(chosen, window, cx);
        }
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keys = &event.keystroke;
        match keys.key.as_str() {
            "up" if keys.modifiers.platform => self.open_parent(cx),
            "down" if keys.modifiers.platform => self.open_selected(cx),
            "up" => self.step(-1, cx),
            "down" => self.step(1, cx),
            "right" => self.open_selected(cx),
            "left" => self.open_parent(cx),
            "enter" => self.activate(window, cx),
            "escape" => cx.emit(DismissEvent),
            _ => return,
        }
        cx.stop_propagation();
    }
}

/// Show `picker` as a dialog over the window it was asked from: the main
/// window's workspace, or the Settings window.
pub fn show(picker: Entity<FolderPicker>, window: &mut Window, cx: &mut App) {
    if let Some(workspace) = window.root::<Workspace>().flatten() {
        workspace.update(cx, |ws, cx| {
            ws.show_overlay(picker, Placement::Modal, window, cx)
        });
    } else if let Some(settings) = window.root::<SettingsView>().flatten() {
        settings.update(cx, |view, cx| view.show_modal(picker, window, cx));
    }
}

/// Favorites, Bookmarks and Recent folders; Devices come later.
fn places(cx: &App) -> Vec<(&'static str, Vec<Place>)> {
    // The sidebar's Favorites folders, without those hidden there.
    let hidden = &crate::prefs::prefs(cx).sidebar.hidden_favorites;
    let favorites = crate::sidebar::default_favorites()
        .into_iter()
        .filter(|(id, _, path)| !hidden.iter().any(|h| h == id) && path.is_dir())
        .map(|(_, label, path)| Place { label, path })
        .collect();
    let store = crate::sidebar::store::store(cx);
    let named = |path: &PathBuf| Place {
        label: nf_core::entry::display_name(path),
        path: path.clone(),
    };
    let bookmarks = store
        .bookmarks
        .paths
        .iter()
        .filter(|path| crate::sidebar::store::is_folder(cx, path) == Some(true))
        .map(named)
        .collect();
    let recent = store.recents.shown(RECENT).iter().map(named).collect();
    vec![
        ("Favorites", favorites),
        ("Bookmarks", bookmarks),
        ("Recent Folders", recent),
    ]
}
