//! NotFinder's own folder picker (spec 40 F31), used instead of
//! the macOS panels: places on the left (Favorites, Devices, Bookmarks,
//! Recent folders), a folder tree on the right (`tree.rs`) that moves like
//! the sidebar's Explorer tree (F01). A click selects; a click on the
//! triangle, a double-click or → / ← expands and collapses; ⌘↑ or Up
//! starts the tree one folder higher; Esc or Cancel closes.
//!
//! [`Pick::Folder`]: Return or Choose picks the selected folder (the root
//! when none is selected). [`Pick::File`]: files of the given types are
//! listed in their folders; a double-click picks a file, Return expands a
//! folder or picks a file, Choose needs a file selected.

mod folders;
mod render;
mod tree;

use std::path::{Path, PathBuf};

use gpui::{
    App, AppContext, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable,
    KeyDownEvent, ScrollHandle, Window,
};
use nf_i18n::tr;

use crate::settings::SettingsView;
use crate::workspace::overlays::Placement;
use crate::workspace::Workspace;
use folders::Place;
use tree::Tree;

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
    home: PathBuf,
    tree: Tree,
    /// Bring the selection into view once its row is listed (after a
    /// reveal, Up or a key).
    scroll_pending: bool,
    /// Id (`sidebar::section_order`), title and places.
    sections: Vec<(&'static str, &'static str, Vec<Place>)>,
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
    /// A picker titled `title` showing `start` (a folder pick selects it, a
    /// file pick opens it); `on_choose` gets the chosen folder or file.
    pub fn new(
        title: &'static str,
        pick: Pick,
        start: PathBuf,
        on_choose: impl FnOnce(PathBuf, &mut Window, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) -> Self {
        let home = nf_core::places::home_dir();
        let start = if start.is_absolute() {
            start
        } else {
            home.clone()
        };
        let mut picker = FolderPicker {
            title,
            pick,
            tree: Tree::new(home.clone()),
            home,
            scroll_pending: false,
            sections: places(cx),
            scroll: ScrollHandle::new(),
            focus_handle: cx.focus_handle(),
            on_choose: Some(Box::new(on_choose)),
        };
        picker.reveal(start, matches!(pick, Pick::File(_)), cx);
        picker.add_devices(cx);
        picker
    }

    /// Show `target` in the tree, selected, and expanded with `open`.
    fn reveal(&mut self, target: PathBuf, open: bool, cx: &mut Context<Self>) {
        self.tree.reveal(target, open, &self.home);
        self.scroll_pending = true;
        self.changed(cx);
    }

    fn extensions(&self) -> &'static [&'static str] {
        match self.pick {
            Pick::Folder => &[],
            Pick::File(extensions) => extensions,
        }
    }

    /// After any change to the tree: settle a reveal, read what the rows
    /// now need, scroll to the selection if asked.
    fn changed(&mut self, cx: &mut Context<Self>) {
        self.tree.settle();
        self.read_wanted(cx);
        if self.scroll_pending {
            if let Some(ix) = self.tree.selected_index(&self.tree.rows()) {
                self.scroll.scroll_to_item(ix);
                self.scroll_pending = false;
            }
        }
        cx.notify();
    }

    /// Read in the background what the tree asks for: the lists of
    /// expanded folders first, then whether the other rows hold anything.
    fn read_wanted(&mut self, cx: &mut Context<Self>) {
        let (lists, peeks) = self.tree.take_wanted();
        let extensions = self.extensions();
        if !lists.is_empty() {
            let read = cx.background_spawn(async move {
                lists
                    .into_iter()
                    .map(|dir| {
                        let items = folders::items(&dir, extensions);
                        (dir, items)
                    })
                    .collect::<Vec<_>>()
            });
            cx.spawn(async move |this, cx| {
                let read = read.await;
                this.update(cx, |this, cx| {
                    for (dir, items) in read {
                        this.tree.set_list(dir, items);
                    }
                    this.changed(cx);
                })
                .ok();
            })
            .detach();
        }
        if !peeks.is_empty() {
            let read = cx.background_spawn(async move {
                peeks
                    .into_iter()
                    .map(|dir| {
                        let has = folders::has_items(&dir, extensions);
                        (dir, has)
                    })
                    .collect::<Vec<_>>()
            });
            cx.spawn(async move |this, cx| {
                let read = read.await;
                this.update(cx, |this, cx| {
                    for (dir, has) in read {
                        this.tree.set_peek(dir, has);
                    }
                    this.changed(cx);
                })
                .ok();
            })
            .detach();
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
                this.sections.push(("devices", tr("Devices"), devices));
                sort_like_sidebar(&mut this.sections, cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn select(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.tree.selected = Some(path);
        self.changed(cx);
    }

    fn toggle(&mut self, dir: &Path, cx: &mut Context<Self>) {
        self.tree.toggle(dir);
        self.changed(cx);
    }

    /// A key moved the selection or the tree: keep the selection in view.
    fn moved(&mut self, cx: &mut Context<Self>) {
        self.scroll_pending = true;
        self.changed(cx);
    }

    fn go_up(&mut self, cx: &mut Context<Self>) {
        if self.tree.up() {
            self.moved(cx);
        }
    }

    /// A double-click: a folder expands or collapses, a file is picked.
    fn activate_row(
        &mut self,
        path: PathBuf,
        is_dir: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if is_dir {
            self.toggle(&path, cx);
        } else {
            self.tree.selected = Some(path);
            self.choose(window, cx);
        }
    }

    /// Return: in file mode a folder expands or collapses and a file is
    /// picked; in folder mode the folder is picked.
    fn activate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let folder = self
            .tree
            .selected
            .clone()
            .filter(|path| !self.tree.is_file(path));
        match (self.pick, folder) {
            (Pick::File(_), Some(folder)) => self.toggle(&folder, cx),
            _ => self.choose(window, cx),
        }
    }

    fn choose(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(chosen) = self.tree.choice(self.pick) else {
            return;
        };
        cx.emit(DismissEvent);
        if let Some(on_choose) = self.on_choose.take() {
            on_choose(chosen, window, cx);
        }
    }

    /// Arrows and ⌘↑ / ⌘↓ (↩ and Esc come as text-field actions, see
    /// `render.rs`).
    fn key_down(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let keys = &event.keystroke;
        match keys.key.as_str() {
            "up" if keys.modifiers.platform => self.go_up(cx),
            "up" => {
                self.tree.step(-1);
                self.moved(cx);
            }
            "down" if keys.modifiers.platform => {
                self.tree.right();
                self.moved(cx);
            }
            "down" => {
                self.tree.step(1);
                self.moved(cx);
            }
            "right" => {
                self.tree.right();
                self.moved(cx);
            }
            "left" => {
                if self.tree.left() {
                    self.moved(cx);
                } else {
                    self.go_up(cx);
                }
            }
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

/// Puts the sections into the order they have in the sidebar (spec 40 F40).
fn sort_like_sidebar(sections: &mut [(&'static str, &'static str, Vec<Place>)], cx: &App) {
    let order = crate::sidebar::section_order(&crate::prefs::prefs(cx).sidebar);
    sections.sort_by_key(|(id, ..)| order.iter().position(|o| o == id));
}

/// Favorites, Bookmarks and Recent folders; Devices come later.
fn places(cx: &App) -> Vec<(&'static str, &'static str, Vec<Place>)> {
    // The sidebar's Favorites folders, in their order there and without
    // those hidden there.
    let favorites = crate::sidebar::favorite_folders(&crate::prefs::prefs(cx).sidebar)
        .into_iter()
        .filter(|(_, path)| path.is_dir())
        .map(|(label, path)| Place { label, path })
        .collect();
    let store = crate::sidebar::store::store(cx);
    let named = |path: &PathBuf| Place {
        label: nf_core::entry::display_name(path),
        path: path.clone(),
    };
    let bookmarks = crate::sidebar::store::bookmarks(cx)
        .iter()
        .filter(|mark| crate::sidebar::store::is_folder(cx, &mark.path) == Some(true))
        .map(|mark| Place {
            label: crate::sidebar::bookmark_label(mark, cx),
            path: mark.path.clone(),
        })
        .collect();
    let recent = store.recents.shown(RECENT).iter().map(named).collect();
    let mut sections = vec![
        ("favorites", tr("Favorites"), favorites),
        ("bookmarks", tr("Bookmarks"), bookmarks),
        ("recents", tr("Recent Folders"), recent),
    ];
    sort_like_sidebar(&mut sections, cx);
    sections
}
