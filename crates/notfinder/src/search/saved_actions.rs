//! The commands of saved searches (spec 40 F14): save the active tab's
//! search, open, rename and remove a saved one. The empty-area menu, the
//! results tab's button and the sidebar's row menu dispatch them.

use gpui::{prelude::*, App, Context, Div, Stateful, Window};
use nf_i18n::{tf, tr};

use super::rename_dialog::RenameSavedSearchDialog;
use super::save_dialog::SaveSearchDialog;
use super::saved::{self, Draft, SavedSearch, Scope};
use crate::actions::search as act;
use crate::pane::TabLocation;
use crate::workspace::overlays::Placement;
use crate::workspace::Workspace;

pub(super) fn register(element: Stateful<Div>, cx: &mut Context<Workspace>) -> Stateful<Div> {
    element
        .on_action(cx.listener(|ws, _: &act::SaveSearch, window, cx| {
            let draft = ws
                .active_listing(cx)
                .and_then(|listing| listing.read(cx).search_to_save());
            match draft {
                Some(draft) => ask_to_save(ws, draft, window, cx),
                None => crate::notices::show(
                    cx,
                    tr("There is no search to save here: filter a folder or press ⇧↩ in the palette"),
                ),
            }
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
