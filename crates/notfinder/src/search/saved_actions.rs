//! The commands of saved searches (spec 40 F14): save or edit the active
//! tab's search, open, edit, rename and remove a saved one. The empty-area
//! menu, the results tab's buttons and the sidebar's row menu dispatch them.

use std::path::PathBuf;

use gpui::{prelude::*, App, Context, Div, Stateful, Window};
use nf_i18n::{tf, tr};

use super::edit_dialog::EditSearchDialog;
use super::rename_dialog::RenameSavedSearchDialog;
use super::save_dialog::SaveSearchDialog;
use super::save_find_dialog::SaveFindDialog;
use super::saved::{self, Draft, SavedSearch, Scope, ToSave};
use crate::actions::search as act;
use crate::find::FindHandle;
use crate::pane::TabLocation;
use crate::workspace::overlays::Placement;
use crate::workspace::Workspace;

pub(super) fn register(element: Stateful<Div>, cx: &mut Context<Workspace>) -> Stateful<Div> {
    element
        .on_action(cx.listener(|ws, _: &act::SaveSearch, window, cx| {
            match active_search(ws, cx) {
                Some(ToSave::Query(draft)) => ask_to_save(ws, draft, window, cx),
                Some(ToSave::Find(handle)) => ask_to_save_form(ws, handle, window, cx),
                None => crate::notices::show(
                    cx,
                    tr("There is no search to save here: filter a folder or press ⇧↩ in the palette"),
                ),
            }
        }))
        .on_action(cx.listener(|ws, _: &act::EditSearch, window, cx| {
            if let TabLocation::SmartFolder(path) = ws.active_tab(cx).read(cx).location() {
                return crate::smart_folders::edit(path.clone(), cx);
            }
            match active_search(ws, cx) {
                Some(ToSave::Query(draft)) => {
                    let known = saved::find(&draft.current(), cx);
                    edit(ws, known, draft, window, cx)
                }
                // The form is there to be changed.
                Some(ToSave::Find(_)) => ws.active_pane().read(cx).focus_active(window, cx),
                None => crate::notices::show(cx, tr("There is no search to edit here")),
            }
        }))
        .on_action(cx.listener(|ws, a: &act::EditSavedSearch, window, cx| {
            edit_saved(ws, a.search.clone(), window, cx)
        }))
        .on_action(
            cx.listener(|ws, a: &act::OpenSavedSearchInNewTab, window, cx| {
                open_in_new_tab(ws, &a.search, window, cx)
            }),
        )
        .on_action(cx.listener(|ws, a: &act::RenameSavedSearch, window, cx| {
            let search = a.search.clone();
            let dialog = cx.new(|cx| RenameSavedSearchDialog::new(search, window, cx));
            ws.show_overlay(dialog, Placement::Modal, window, cx);
        }))
        .on_action(|a: &act::RemoveSavedSearch, _, cx| saved::remove(&a.search, cx))
}

/// Ask for a name and where to look, then save.
pub fn ask_to_save(
    ws: &mut Workspace,
    draft: Draft,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let dialog = cx.new(|cx| SaveSearchDialog::new(draft, window, cx));
    ws.show_overlay(dialog, Placement::Modal, window, cx);
}

/// The search the active tab shows.
fn active_search(ws: &Workspace, cx: &App) -> Option<ToSave> {
    ws.active_listing(cx)?.read(cx).search_to_save()
}

/// Ask for a name for the form of the active Find Files tab, then save it.
fn ask_to_save_form(
    ws: &mut Workspace,
    handle: FindHandle,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let form = handle.form().unwrap_or_default();
    // What can't be searched can't be saved: it would only fail later.
    if let Err(problem) = form.to_spec(&nf_core::places::home_dir(), &chrono::Local) {
        crate::notices::show(cx, problem);
        return;
    }
    let old = saved::shown_in(ws.active_tab(cx).read(cx).location(), cx);
    let dialog = cx.new(|cx| SaveFindDialog::new(handle, old, window, cx));
    ws.show_overlay(dialog, Placement::Modal, window, cx);
}

fn edit_saved(
    ws: &mut Workspace,
    search: SavedSearch,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    if search.find.is_some() {
        // Its form is where to edit it, and Save Search… keeps the changes.
        if let Some(results) = search.results() {
            let location = shown_or(results, &search, ws, cx);
            ws.active_tab(cx)
                .update(cx, |tab, cx| tab.navigate(location, None, cx));
            ws.active_pane().read(cx).focus_active(window, cx);
        }
        return;
    }
    let draft = Draft {
        query: search.query.clone(),
        folder: (search.scope != Scope::Home).then(|| search.folder.clone()),
        scope: search.scope,
    };
    edit(ws, Some(search), draft, window, cx);
}

/// The active tab's location if it shows `search` already, else `results`.
fn shown_or(results: TabLocation, search: &SavedSearch, ws: &Workspace, cx: &App) -> TabLocation {
    let shown = ws.active_tab(cx).read(cx).location().clone();
    match SavedSearch::of_results(&shown).is_some_and(|s| s.is_same(search)) {
        true => shown,
        false => results,
    }
}

/// Change what `draft` looks for, and where; `saved` is what it is saved as.
fn edit(
    ws: &mut Workspace,
    saved: Option<SavedSearch>,
    mut draft: Draft,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    if draft.folder.is_none() {
        draft.folder = nearby_folder(ws, cx);
    }
    let dialog = cx.new(|cx| EditSearchDialog::new(saved, draft, window, cx));
    ws.show_overlay(dialog, Placement::Modal, window, cx);
}

/// The folder a search of the whole home folder could be limited to: the one
/// the active tab showed last, or else a tab left of it, where the search
/// was opened from.
fn nearby_folder(ws: &Workspace, cx: &App) -> Option<PathBuf> {
    let pane = ws.active_pane().read(cx);
    let tabs: Vec<_> = pane.tabs().take(pane.active_index() + 1).collect();
    tabs.into_iter()
        .rev()
        .find_map(|tab| tab.read(cx).folders_before().next().map(PathBuf::from))
}

/// Search with the form of the active Find Files tab as it is now.
pub(super) fn search_again(window: &mut Window, cx: &mut App) {
    let Some(Some(workspace)) = window.root::<Workspace>() else {
        return;
    };
    let tab = workspace.read(cx).active_tab(cx).clone();
    let location = tab.read(cx).location().clone();
    tab.update(cx, |tab, cx| tab.navigate(location, None, cx));
}

/// After `old` became `new`: the active tab shows it, if it showed `old` or
/// `always`.
pub(super) fn show_edited(
    old: &SavedSearch,
    new: SavedSearch,
    always: bool,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(Some(workspace)) = window.root::<Workspace>() else {
        return;
    };
    let shows_old =
        active_search(workspace.read(cx), cx).is_some_and(|shown| shown.current().is_same(old));
    if !always && !shows_old {
        return;
    }
    match new.results() {
        Some(results) => workspace.update(cx, |ws, cx| {
            ws.active_tab(cx)
                .update(cx, |tab, cx| tab.navigate(results, None, cx));
            ws.active_pane().read(cx).focus_active(window, cx);
        }),
        None => open_folder(new, window, cx),
    }
}

/// The palette's `query`, typed while `location` was shown.
pub fn palette_draft(query: &str, location: &TabLocation) -> Draft {
    let folder = match location {
        TabLocation::Local(folder) => Some(folder.clone()),
        TabLocation::SearchResults(results) if results.find.is_none() => results.scope.clone(),
        _ => None,
    };
    Draft {
        query: query.trim().to_string(),
        folder,
        scope: Scope::Home,
    }
}

/// Open a search of one folder in the active pane: the folder with the
/// query in its filter.
pub fn open_folder(search: SavedSearch, window: &mut Window, cx: &mut App) {
    let Some(Some(workspace)) = window.root::<Workspace>() else {
        return;
    };
    let folder = search.folder.clone();
    let exists = cx
        .background_executor()
        .spawn(async move { folder.is_dir() });
    let window_handle = window.window_handle();
    cx.spawn(async move |cx| {
        let exists = exists.await;
        window_handle
            .update(cx, |_, window, cx| {
                if !exists {
                    let name = nf_core::entry::display_name(&search.folder);
                    crate::notices::show(cx, tf!("The folder “{name}” is gone"));
                    return;
                }
                workspace.update(cx, |ws, cx| {
                    let location = TabLocation::Local(search.folder.clone());
                    ws.active_tab(cx)
                        .update(cx, |tab, cx| tab.navigate(location, None, cx));
                    filter_active(ws, &search, window, cx);
                });
            })
            .ok();
    })
    .detach();
}

fn open_in_new_tab(
    ws: &mut Workspace,
    search: &SavedSearch,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    match search.results() {
        Some(results) => ws.open_in_new_tab(results, None, window, cx),
        None => {
            let location = TabLocation::Local(search.folder.clone());
            ws.open_in_new_tab(location, None, window, cx);
            filter_active(ws, search, window, cx);
        }
    }
}

fn filter_active(
    ws: &mut Workspace,
    search: &SavedSearch,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    if let Some(listing) = ws.active_listing(cx) {
        listing.update(cx, |l, cx| l.set_filter_query(&search.query, window, cx));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_palette_search_offers_the_folder_it_was_typed_in() {
        let from = |location: &TabLocation| palette_draft(" ext:png ", location).folder;
        let folder = TabLocation::local("/Users/me/Work");
        assert_eq!(from(&folder), Some("/Users/me/Work".into()));
        let below = SavedSearch::new("x", Scope::Subfolders, "/Users/me/Work");
        assert_eq!(
            from(&below.results().unwrap()),
            Some("/Users/me/Work".into())
        );
        assert_eq!(from(&TabLocation::Recents), None);
        let draft = palette_draft(" ext:png ", &folder);
        assert_eq!(
            (draft.query.as_str(), draft.scope),
            ("ext:png", Scope::Home)
        );
    }
}
