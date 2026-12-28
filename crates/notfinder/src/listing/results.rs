//! Search results tabs (spec 40 F19) and the search area's hooks into a
//! listing: a "Search: q" tab lists every hit of a palette query as a
//! listing whose reader runs the search, kept in the search's ranking
//! until a column header is clicked.

use gpui::{App, Context};
use nf_core::format::format_count;
use nf_core::{SortKey, SortSpec};
use nf_i18n::{tf, tr};

use super::load::ListResult;
use super::Listing;
use crate::pane::TabLocation;

type Reader = Box<dyn FnOnce() -> ListResult + Send>;

impl Listing {
    pub fn is_search_results(&self) -> bool {
        matches!(self.location, TabLocation::SearchResults(_))
    }

    /// Items are files on this Mac (real icons): local folders, search
    /// results, Recents and the Trash.
    pub(super) fn shows_local_items(&self) -> bool {
        self.location.has_mac_items()
    }

    /// The status bar text of a results tab with nothing selected:
    /// "Searching…", then "N items found" (spec 40 F19).
    pub fn results_status(&self) -> Option<String> {
        if !self.is_search_results() || !self.selection.is_empty() {
            return None;
        }
        Some(if self.loader.is_loading() {
            tr("Searching…").to_string()
        } else {
            format_count(self.order.len(), tr("item found"), tr("items found"))
        })
    }

    /// The search area's reader, if it replaces the folder read: flat view,
    /// or the search of a results tab.
    pub(super) fn search_reader(&self, cx: &App) -> Option<Reader> {
        if let TabLocation::SearchResults(query) = &self.location {
            // Find Files: what its search has found so far (spec 40 F32).
            if let Some(find) = query.find.clone() {
                return Some(Box::new(move || Ok(find.entries())));
            }
            let text = query.text.clone();
            let inputs = crate::palette::engine::Inputs::capture(cx);
            return Some(Box::new(move || {
                let paths = crate::palette::engine::all_hits(&text, &inputs);
                Ok(nf_search::hits::entries_for_paths(&paths))
            }));
        }
        self.flat_reader(cx)
    }

    /// Called whenever the listing navigates (any navigation): the filter
    /// closes, flat view turns off, a results tab starts in its ranking,
    /// and a local folder visit is recorded for frecency (spec 30 §7).
    pub(super) fn on_navigate_search(&mut self, cx: &mut Context<Self>) {
        self.clear_filter_state();
        self.flat.turn_off();
        if self.is_search_results() {
            self.sort = SortSpec {
                key: SortKey::Relevance,
                ..Default::default()
            };
        } else if self.is_recents() {
            self.sort = super::recents::INITIAL_SORT;
        } else if matches!(
            self.sort.key,
            SortKey::Relevance | SortKey::FoundIn | SortKey::DateLastOpened
        ) {
            self.sort = SortSpec::default();
        }
        if let TabLocation::Local(path) = &self.location {
            let path = path.clone();
            crate::palette::visits::record(&path, cx);
        }
    }
}

/// Paste, dropping onto the background, New Folder and New File are
/// refused in a results tab, Recents or the Trash with a notice (spec 40
/// F19, F27, F33; files dropped on the Trash go to it before this).
/// Returns `true` when refused. The file-operations area calls this first.
pub fn refuse_in_results(location: &TabLocation, cx: &mut App) -> bool {
    let what = match location {
        TabLocation::SearchResults(_) => tr("Search results aren't"),
        TabLocation::Recents => tr("Recents isn't"),
        TabLocation::Trash => tr("The Trash isn't"),
        _ => return false,
    };
    crate::notices::show(
        cx,
        tf!("{what} a folder: paste or create files in a real folder"),
    );
    true
}
