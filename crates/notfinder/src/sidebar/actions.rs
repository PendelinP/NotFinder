//! Handlers for the sidebar commands (`actions/sidebar.rs`), registered on
//! the workspace root by `workspace/actions.rs`, so they work wherever the
//! menu that dispatched them was opened.

use gpui::{prelude::*, Context, Div, Stateful};

use super::bookmark_dialog::RenameBookmarkDialog;
use super::group_dialog::NewGroupDialog;
use super::{store, SidebarEvent};
use crate::actions::sidebar as act;
use crate::pane::TabLocation;
use crate::workspace::overlays::Placement;
use crate::workspace::Workspace;

pub fn register(element: Stateful<Div>, cx: &mut Context<Workspace>) -> Stateful<Div> {
    element
        .on_action(cx.listener(|ws, _: &act::PinCurrentFolder, _, cx| {
            if let TabLocation::Local(path) = ws.active_tab(cx).read(cx).location().clone() {
                store::note_kind(cx, &path, true);
                store::update_bookmarks(cx, move |b| b.add(path.clone()));
            }
        }))
        .on_action(|a: &act::AddBookmark, _, cx| {
            let path = super::direct_path(&a.path, cx).into_owned();
            store::update_bookmarks(cx, move |b| b.add(path.clone()));
        })
        .on_action(|a: &act::RemoveBookmark, _, cx| {
            let path = a.path.clone();
            store::update_bookmarks(cx, move |b| b.remove(&path));
        })
        .on_action(|a: &act::MoveBookmark, _, cx| {
            let (path, delta) = (a.path.clone(), a.delta);
            store::update_bookmarks(cx, move |b| b.move_by(&path, delta));
        })
        .on_action(cx.listener(|ws, a: &act::RenameBookmark, window, cx| {
            let Some(mark) = store::bookmarks(cx).get(&a.path).cloned() else {
                return;
            };
            let dialog = cx.new(|cx| RenameBookmarkDialog::new(mark, window, cx));
            ws.show_overlay(dialog, Placement::Modal, window, cx);
        }))
        .on_action(cx.listener(|ws, _: &act::NewGroup, window, cx| {
            let dialog = cx.new(|cx| NewGroupDialog::new(window, cx));
            ws.show_overlay(dialog, Placement::Modal, window, cx);
        }))
        .on_action(|a: &act::DeleteGroup, _, cx| {
            store::update_groups(cx, |g| g.delete(&a.name));
        })
        .on_action(|a: &act::AddToGroup, _, cx| {
            let path = a.path.clone();
            store::update_groups(cx, |g| g.add_member(&a.group, path));
        })
        .on_action(|a: &act::RemoveFromGroup, _, cx| {
            store::update_groups(cx, |g| g.remove_member(&a.group, &a.path));
        })
        .on_action(cx.listener(|ws, a: &act::OpenSidebarLocation, _, cx| {
            let location = TabLocation::Local(a.path.clone());
            ws.sidebar()
                .update(cx, |_, cx| cx.emit(SidebarEvent::Navigate(location)));
        }))
        .on_action(cx.listener(|ws, a: &act::EjectVolume, _, cx| {
            let event = SidebarEvent::Eject {
                name: a.name.clone(),
                path: a.path.clone(),
            };
            ws.sidebar().update(cx, |_, cx| cx.emit(event));
        }))
        .on_action(|a: &act::HideFavorite, _, cx| {
            crate::prefs::update(cx, |p| p.sidebar.set_favorite_hidden(&a.id, true));
        })
        .on_action(|a: &act::ShowFavorite, _, cx| {
            crate::prefs::update(cx, |p| p.sidebar.set_favorite_hidden(&a.id, false));
        })
}
