//! Menu entries of the search area for the empty-area context menu of a
//! folder tab (spec 40 F14 saved searches, F22 flat view). The shared
//! context-menu widget shows them; the actions are handled in
//! `search/mod.rs`.

use gpui::App;

use super::saved;
use crate::actions::search::{ToggleFlatView, ToggleSavedSearch};
use crate::listing::Listing;
use crate::pane::TabLocation;
use crate::ui::{MenuEntry, MenuItem};

/// "Save Search “q” in Folder" / "Forget This Saved Search" while a local
/// tab's filter has a query; "Show / Hide Files in Subfolders" for local
/// folders.
#[allow(dead_code)] // shown by the context-menu widget
pub fn background_menu_entries(listing: &Listing, cx: &App) -> Vec<MenuEntry> {
    let mut entries = Vec::new();
    if let Some((folder, query)) = listing.saved_search_candidate() {
        let label = if saved::is_saved(&folder, &query, cx) {
            "Forget This Saved Search".to_string()
        } else {
            format!("Save Search {}", saved::label(&folder, &query))
        };
        entries.push(MenuEntry::item(label, ToggleSavedSearch));
    }
    if matches!(listing.location(), TabLocation::Local(_)) {
        let label = if listing.is_flat() {
            "Hide Files in Subfolders"
        } else {
            "Show Files in Subfolders"
        };
        entries.push(MenuItem::new(label, ToggleFlatView).into());
    }
    entries
}
