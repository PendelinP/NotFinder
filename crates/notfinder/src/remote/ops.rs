//! Item operations in a server or phone tab (spec 24 "Operations on a
//! server", spec 41 §5): New Folder / New File, Rename, Delete, Open and
//! Download to Downloads. Everything talks to the tab's `Vfs` off the main
//! thread; a success clears a remote error banner and reloads the listing,
//! a failure shows the banner. None of it is undoable.

use std::io;
use std::sync::Arc;

use gpui::{App, AppContext, Context, Entity, Window};
use nf_core::vfs::{self, Vfs, VfsKind};
use nf_core::Entry;

use super::prompts::{delete_wording, DeletePrompt, RenamePrompt};
use super::transfer::{self, RemoteItems, PHONE_ROOT};
use crate::listing::Listing;
use crate::pane::location::RemoteLocation;
use crate::pane::TabLocation;
use crate::workspace::overlays::Placement;
use crate::workspace::Workspace;

/// The active tab's listing and remote folder, when it shows one.
pub fn active_remote(ws: &Workspace, cx: &App) -> Option<(Entity<Listing>, RemoteLocation)> {
    let listing = ws.active_listing(cx)?;
    match listing.read(cx).location() {
        TabLocation::Remote(remote) => Some((listing.clone(), remote.clone())),
        _ => None,
    }
}

/// The entries an item command acts on: the selection, else the focused
/// item.
fn targets(listing: &Entity<Listing>, cx: &App) -> Vec<Entry> {
    let listing = listing.read(cx);
    let selected: Vec<Entry> = listing.selected_entries().into_iter().cloned().collect();
    if !selected.is_empty() {
        return selected;
    }
    listing.focused_entry().cloned().into_iter().collect()
}

/// Run `work` off the main thread; on success reload `listing` (selecting
/// `reveal`), on failure show "<place>: <reason>".
fn run(
    listing: Entity<Listing>,
    place: String,
    work: impl FnOnce() -> io::Result<Option<String>> + Send + 'static,
    cx: &mut App,
) {
    let task = cx.background_executor().spawn(async move { work() });
    cx.spawn(async move |cx| {
        let result = task.await;
        cx.update(|cx| {
            match &result {
                Ok(_) => super::errors::clear(cx),
                Err(e) => super::errors::show(cx, &place, e),
            }
            listing.update(cx, |l, cx| {
                l.reload(cx);
                if let Ok(Some(name)) = result {
                    l.reveal(name, cx);
                }
            });
        })
        .ok();
    })
    .detach();
}

/// New Folder / New File: "untitled folder" ("untitled file"), numbered
/// " 2", " 3", … against the folder's current content; selected afterwards
/// so Return renames it.
pub fn new_item(ws: &Workspace, folder: bool, cx: &mut App) {
    let Some((listing, remote)) = active_remote(ws, cx) else {
        return;
    };
    if transfer::is_phone_root(&remote) {
        crate::notices::show(cx, PHONE_ROOT);
        return;
    }
    let base = if folder {
        "untitled folder"
    } else {
        "untitled file"
    };
    let (vfs, dir) = (remote.vfs.clone(), remote.path.clone());
    let place = vfs.display_name();
    run(
        listing,
        place,
        move || {
            let taken = vfs.list(&dir)?;
            let name = nf_remote::untitled_name(base, |n| taken.iter().any(|e| e.name == n))
                .ok_or_else(|| io::Error::other("There are too many untitled items here."))?;
            if folder {
                vfs.create_dir(&dir, &name)?;
            } else {
                vfs.create_file(&dir, &name)?;
            }
            Ok(Some(name))
        },
        cx,
    );
}

/// Rename the focused item (a small dialog; only within its folder).
pub fn rename_focused(ws: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    let Some((listing, remote)) = active_remote(ws, cx) else {
        return;
    };
    let Some(entry) = listing.read(cx).focused_entry().cloned() else {
        return;
    };
    if transfer::is_phone_root(&remote) {
        crate::notices::show(
            cx,
            "Storages are fixed by the phone and can\u{2019}t be renamed.",
        );
        return;
    }
    let old = entry.name.clone();
    let prompt = cx.new(|cx| {
        RenamePrompt::new(
            &old.clone(),
            move |new_name, _, cx| {
                rename(listing.clone(), remote.clone(), old.clone(), new_name, cx)
            },
            window,
            cx,
        )
    });
    ws.show_overlay(prompt, Placement::Modal, window, cx);
}

fn rename(
    listing: Entity<Listing>,
    remote: RemoteLocation,
    old: String,
    new_name: String,
    cx: &mut App,
) {
    if new_name == old || new_name.trim().is_empty() {
        return;
    }
    if let Some(problem) = nf_remote::name_problem(&new_name) {
        let message = if new_name.contains('/') && remote.vfs.kind() == VfsKind::Phone {
            "Phone items can only be renamed within their folder.".to_string()
        } else {
            problem.to_string()
        };
        crate::notices::show(cx, message);
        return;
    }
    let (vfs, dir) = (remote.vfs.clone(), remote.path.clone());
    let place = vfs.display_name();
    run(
        listing,
        place,
        move || {
            // Phones would happily keep two items with one name.
            if vfs.list(&dir)?.iter().any(|e| e.name == new_name) {
                return Err(nf_remote::RemoteError::AlreadyExists { name: new_name }.into());
            }
            let path = vfs::join(&dir, &old);
            let new_path = vfs.rename(&path, &new_name)?;
            Ok(Some(vfs::file_name(&new_path).to_string()))
        },
        cx,
    );
}

/// Delete the selection from the server or phone, after an honest
/// confirmation. Items go one after another; the first failure stops the
/// rest.
pub fn delete_selection(ws: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    let Some((listing, remote)) = active_remote(ws, cx) else {
        return;
    };
    let entries = targets(&listing, cx);
    let Some(first) = entries.first() else {
        return;
    };
    let phone = remote.vfs.kind() == VfsKind::Phone;
    if transfer::is_phone_root(&remote) {
        crate::notices::show(
            cx,
            "Storages are fixed by the phone and can\u{2019}t be deleted.",
        );
        return;
    }
    let place = remote.vfs.display_name();
    let (title, detail) = delete_wording(entries.len(), &first.name, &place, phone);
    let paths: Vec<String> = entries
        .iter()
        .map(|e| vfs::join(&remote.path, &e.name))
        .collect();
    let prompt = cx.new(|cx| {
        DeletePrompt::new(
            title,
            detail,
            move |_, _, cx| delete(listing.clone(), remote.vfs.clone(), paths.clone(), cx),
            cx,
        )
    });
    ws.show_overlay(prompt, Placement::Modal, window, cx);
}

fn delete(listing: Entity<Listing>, vfs: Arc<dyn Vfs>, paths: Vec<String>, cx: &mut App) {
    let place = vfs.display_name();
    let count = paths.len();
    run(
        listing,
        place,
        move || {
            for path in &paths {
                vfs.delete(path)?;
            }
            log::info!("deleted {count} item(s) on {}", vfs.display_name());
            Ok(None)
        },
        cx,
    );
}

/// Open a remote file: download a fresh copy into ~/Downloads and open it.
/// (Folders are navigated into by the listing itself.)
pub fn open_file(remote: &RemoteLocation, entry: &Entry, cx: &mut App) {
    let items = RemoteItems {
        vfs: remote.vfs.clone(),
        paths: vec![vfs::join(&remote.path, &entry.name)],
    };
    transfer::download_and_open(items, cx);
}

/// Download to Downloads: the selection (folders too) into ~/Downloads.
pub fn download_selection(ws: &Workspace, cx: &mut App) {
    let Some((listing, remote)) = active_remote(ws, cx) else {
        return;
    };
    let entries = targets(&listing, cx);
    if entries.is_empty() {
        return;
    }
    let items = RemoteItems {
        vfs: remote.vfs.clone(),
        paths: entries
            .iter()
            .map(|e| vfs::join(&remote.path, &e.name))
            .collect(),
    };
    transfer::download(items, transfer::downloads_dir(), cx).detach();
}
