//! Workspace commands of the search area: opening and closing the palette
//! (⌘P, ⌘F), the in-place filter (`/`), flat view and saved searches.
//! `workspace/actions.rs` calls [`register`].
//!
//! Files: `saved.rs` (saved searches and `saved_searches.json`),
//! `saved_actions.rs` (their commands), `save_dialog.rs`,
//! `save_find_dialog.rs` (for Find Files), `edit_dialog.rs` and
//! `rename_dialog.rs`, `places.rs` (where to search, in the dialogs),
//! `menu.rs` (background-menu entries for the context-menu widget).

mod edit_dialog;
pub mod menu;
mod places;
mod rename_dialog;
mod save_dialog;
mod save_find_dialog;
pub mod saved;
pub mod saved_actions;

use std::collections::HashMap;
use std::path::PathBuf;

use gpui::{prelude::*, App, Context, Div, EntityId, Global, Stateful, WeakEntity, Window};

use crate::actions::search::*;
use crate::palette::Palette;
use crate::pane::TabLocation;
use crate::workspace::overlays::Placement;
use crate::workspace::Workspace;

/// The open palette of each window's workspace.
#[derive(Default)]
struct OpenPalettes(HashMap<EntityId, WeakEntity<Palette>>);

impl Global for OpenPalettes {}

/// The palette open in the workspace `id`, if any.
fn open_palette(id: EntityId, ws: &Workspace, cx: &App) -> Option<gpui::Entity<Palette>> {
    cx.try_global::<OpenPalettes>()?
        .0
        .get(&id)?
        .upgrade()
        .filter(|_| ws.has_overlay())
}

/// A new Find Files tab searching the active folder, or home (spec 40 F32).
fn open_find_files(ws: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    let folder = ws
        .active_tab(cx)
        .read(cx)
        .location()
        .local_path()
        .map(|p| p.to_path_buf())
        .unwrap_or_else(nf_core::places::home_dir);
    find_files_in(ws, folder, window, cx);
}

/// A new Find Files tab searching `folder`.
pub fn find_files_in(
    ws: &mut Workspace,
    folder: PathBuf,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let form = crate::find::form::Form::in_folder(folder.display().to_string());
    let location = TabLocation::SearchResults(crate::pane::location::SearchQuery {
        text: String::new(),
        scope: Some(folder),
        find: Some(crate::find::FindHandle::new(form)),
    });
    ws.open_in_new_tab(location, None, window, cx);
}

pub fn register(element: Stateful<Div>, cx: &mut Context<Workspace>) -> Stateful<Div> {
    saved_actions::register(element, cx)
        .on_action(
            cx.listener(|ws, _: &TogglePalette, window, cx| toggle_palette(ws, None, window, cx)),
        )
        .on_action(cx.listener(|ws, _: &Search, window, cx| toggle_palette(ws, None, window, cx)))
        .on_action(
            cx.listener(|ws, action: &OpenPaletteForFolder, window, cx| {
                open_palette_for_folder(ws, action.path.clone(), window, cx)
            }),
        )
        .on_action(cx.listener(|ws, _: &FindFiles, window, cx| open_find_files(ws, window, cx)))
        .on_action(cx.listener(|ws, _: &OpenFilter, window, cx| {
            if let Some(listing) = ws.active_listing(cx) {
                listing.update(cx, |l, cx| l.open_filter("", window, cx));
            }
        }))
        .on_action(cx.listener(|ws, _: &ToggleFlatView, _, cx| {
            if let Some(listing) = ws.active_listing(cx) {
                listing.update(cx, |l, cx| l.toggle_flat_view(cx));
            }
        }))
}

/// Open the palette on `folder` with its ⌘K folder actions open (a click
/// on the current folder's breadcrumb segment, specs 14 and 30 §2).
pub fn open_palette_for_folder(
    ws: &mut Workspace,
    folder: PathBuf,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    toggle_palette(ws, Some(folder), window, cx)
}

/// Open the palette, or close it if it is open (⌘P, ⌘F, View › Search…).
/// `target` opens it on one folder with the actions panel open.
fn toggle_palette(
    ws: &mut Workspace,
    target: Option<PathBuf>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let id = cx.entity_id();
    if target.is_none() {
        if let Some(palette) = open_palette(id, ws, cx) {
            palette.update(cx, |_, cx| cx.emit(gpui::DismissEvent));
            return;
        }
    }
    let current_folder = match ws.active_tab(cx).read(cx).location() {
        TabLocation::Local(path) => Some(path.clone()),
        _ => None,
    };
    let workspace = cx.weak_entity();
    let palette = cx.new(|cx| Palette::new(workspace, current_folder, target, window, cx));
    cx.default_global::<OpenPalettes>()
        .0
        .insert(id, palette.downgrade());
    ws.show_overlay(palette, Placement::Top, window, cx);
    crate::palette::index_service::ensure_fresh(cx);
}
