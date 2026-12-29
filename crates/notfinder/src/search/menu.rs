//! Menu entries of the search area for the empty-area context menu of a
//! folder or results tab (spec 40 F14 saved searches, F22 flat view). The
//! shared context-menu widget shows them; the actions are handled in
//! `search/mod.rs` and `saved_actions.rs`.

use gpui::App;
use nf_i18n::tr;

use super::saved::{self, SavedSearch};
use crate::actions::search as act;
use crate::listing::Listing;
use crate::pane::TabLocation;
use crate::ui::{MenuEntry, MenuItem};

/// "Save Search…" while a local tab's filter has a query and in a results
/// tab, or Rename and Remove once that search is saved; "Show / Hide Files
/// in Subfolders" for local folders.
pub fn background_menu_entries(listing: &Listing, cx: &App) -> Vec<MenuEntry> {
    let mut entries = Vec::new();
    if let Some(draft) = listing.search_to_save() {
        match saved::find(&draft.current(), cx) {
            Some(search) => entries.extend(rename_and_remove(&search)),
            None => entries.push(MenuEntry::item(tr("Save Search…"), act::SaveSearch)),
        }
    }
    if matches!(listing.location(), TabLocation::Local(_)) {
        let label = if listing.is_flat() {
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
    ];
    entries.extend(rename_and_remove(search));
    entries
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
