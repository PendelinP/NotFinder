//! Search results tabs (spec 40 F19) and the search area's hooks into a
//! listing: a "Search: q" tab lists every hit of a palette query as a
//! listing whose reader runs the search, kept in the search's ranking
//! until a column header is clicked.

use gpui::{App, Context};
use nf_core::format::format_count;
use nf_core::{Entry, SortKey, SortSpec};

use super::load::ListResult;
use super::Listing;
use crate::pane::TabLocation;

type Reader = Box<dyn FnOnce() -> ListResult + Send>;

impl Listing {
    pub fn is_search_results(&self) -> bool {
        matches!(self.location, TabLocation::SearchResults(_))
    }

    /// Items are files on this Mac (real icons): local folders and
    /// search results.
    pub(super) fn shows_local_items(&self) -> bool {
        matches!(
            self.location,
            TabLocation::Local(_) | TabLocation::SearchResults(_)
        )
    }

    /// Where opening a folder entry goes: its own path in a results tab,
    /// the child location elsewhere.
    pub(super) fn child_location(&self, entry: &Entry) -> Option<TabLocation> {
        match &self.location {
            TabLocation::SearchResults(_) => Some(TabLocation::Local(entry.path.clone())),
            location => location.child(&entry.name),
        }
    }

    /// The status bar text of a results tab with nothing selected:
    /// "Searching…", then "N items found" (spec 40 F19).
    pub fn results_status(&self) -> Option<String> {
        if !self.is_search_results() || !self.selection.is_empty() {
            return None;
        }
        Some(if self.loader.is_loading() {
            "Searching…".to_string()
        } else {
            format_count(self.order.len(), "item found", "items found")
        })
    }

    /// The search area's reader, if it replaces the folder read: flat view,
    /// or the search of a results tab.
    pub(super) fn search_reader(&self, cx: &App) -> Option<Reader> {
        if let TabLocation::SearchResults(query) = &self.location {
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
        let results = self.is_search_results();
        if results {
            self.sort = SortSpec {
                key: SortKey::Relevance,
                ..Default::default()
            };
        } else if matches!(self.sort.key, SortKey::Relevance | SortKey::FoundIn) {
            self.sort = SortSpec::default();
        }
        if let TabLocation::Local(path) = &self.location {
            let path = path.clone();
            crate::palette::visits::record(&path, cx);
        }
    }
}

/// Paste, dropping onto the background, New Folder and New File are
/// refused in a results tab with a notice (spec 40 F19). Returns `true`
/// when refused. The file-operations area calls this first.
#[allow(dead_code)] // called by the file-operations area
pub fn refuse_in_results(location: &TabLocation, cx: &mut App) -> bool {
    if matches!(location, TabLocation::SearchResults(_)) {
        crate::notices::show(
            cx,
            "Search results aren't a folder: paste or create files in a real folder",
        );
        true
    } else {
        false
    }
}
