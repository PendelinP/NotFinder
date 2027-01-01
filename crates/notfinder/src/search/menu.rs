//! Menu entries of the search area for the empty-area context menu of a
//! folder or results tab (spec 40 F14 saved searches, F22 flat view). The
//! shared context-menu widget shows them; the actions are handled in
//! `search/mod.rs` and `saved_actions.rs`.

use gpui::App;
use nf_i18n::tr;

use super::saved::{self, SavedSearch, ToSave};
use crate::actions::search as act;
use crate::listing::Listing;
use crate::pane::TabLocation;
use crate::ui::{MenuEntry, MenuItem};

/// "Save Search…" while a local tab's filter has a query and in a results
/// tab, or Edit, Rename and Remove once that search is saved; "Edit in
/// Finder…" in a Smart Folder; "Show / Hide Files in Subfolders" for local
/// folders.
pub fn background_menu_entries(listing: &Listing, cx: &App) -> Vec<MenuEntry> {
    let mut entries = Vec::new();
    let location = listing.location();
    if let Some(shown) = listing.search_to_save() {
        let current = saved::find(&shown.current(), cx);
        let is_filter = !location.is_results();
        if current.is_none() && (is_filter || saved::offers_saving(location, cx)) {
            entries.push(MenuEntry::item(tr("Save Search…"), act::SaveSearch));
        }
        // A Find Files tab stays the saved one while its form is changed.
        match (current.or_else(|| saved::shown_in(location, cx)), &shown) {
            // Its form is here already.
            (Some(search), ToSave::Find(_)) => entries.extend(rename_and_remove(&search)),
            (Some(search), ToSave::Query(_)) => {
                entries.push(edit(&search));
                entries.extend(rename_and_remove(&search));
            }
            // A filter is edited where it was typed.
            (None, ToSave::Query(_)) if !is_filter => {
                entries.push(MenuEntry::item(tr("Edit Search…"), act::EditSearch))
            }
            (None, _) => {}
        }
    }
    if let Some(path) = listing.smart_folder() {
        entries.push(crate::smart_folders::edit_entry(path));
    }
    if matches!(listing.location(), TabLocation::Local(_)) {
        let label = if listing.lists_subfolders() {
            tr("Hide Files in Subfolders")
        } else {
            tr("Show Files in Subfolders")
        };
        entries.push(MenuItem::new(label, act::ToggleFlatView).into());
    }
    entries
}

/// The right-click menu of a saved search in the sidebar.
pub fn saved_search_entries(search: &SavedSearch) -> Vec<MenuEntry> {
    let open = act::OpenSavedSearchInNewTab {
        search: search.clone(),
    };
    let mut entries = vec![
        MenuEntry::item(tr("Open in New Tab"), open),
        MenuEntry::Separator,
        edit(search),
    ];
    entries.extend(rename_and_remove(search));
    entries
}

fn edit(search: &SavedSearch) -> MenuEntry {
    let search = search.clone();
    MenuEntry::item(tr("Edit Saved Search…"), act::EditSavedSearch { search })
}

fn rename_and_remove(search: &SavedSearch) -> [MenuEntry; 2] {
    let search = search.clone();
    [
        MenuEntry::item(
            tr("Rename Saved Search…"),
            act::RenameSavedSearch {
                search: search.clone(),
            },
        ),
        MenuEntry::item(tr("Remove Saved Search"), act::RemoveSavedSearch { search }),
    ]
}
