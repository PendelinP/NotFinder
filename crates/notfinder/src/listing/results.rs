//! Search results tabs (spec 40 F19) and the search area's hooks into a
//! listing: a "Search: q" tab lists every hit of a palette query as a
//! listing whose reader runs the search, kept in the search's ranking
//! until a column header is clicked.

use std::path::{Path, PathBuf};

use gpui::{App, Context, Subscription};
use nf_core::format::{format_count, group_thousands};
use nf_core::{ListError, SortKey, SortSpec};
use nf_i18n::{tf, tr};
use nf_search::RESULTS_TAB_LIMIT;

use super::load::ListResult;
use super::{Listing, LoadState};
use crate::palette::{engine, index_service};
use crate::pane::location::SearchQuery;
use crate::pane::TabLocation;

pub(super) type Reader = Box<dyn FnOnce() -> ListResult + Send>;

/// A search of the home folder waiting for the index being built.
#[derive(Default)]
pub(super) struct IndexWait(Option<Subscription>);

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
    pub fn results_status(&self, cx: &App) -> Option<String> {
        let failed = matches!(self.state, LoadState::Failed(_));
        if !self.lists_hits() || !self.selection.is_empty() || failed {
            return None;
        }
        Some(if self.is_searching(cx) {
            tr("Searching…").to_string()
        } else {
            let capped = self.searches_for_a_query() || self.smart_folder().is_some();
            found(self.order.len(), capped)
        })
    }

    /// Search results, of NotFinder or of a Smart Folder.
    fn lists_hits(&self) -> bool {
        self.is_search_results() || self.smart_folder().is_some()
    }

    /// The search runs, or there is no index yet it could look in.
    pub(super) fn is_searching(&self, cx: &App) -> bool {
        self.lists_hits()
            && (self.loader.is_loading()
                || (self.index_wait.0.is_some() && index_service::current(cx).is_none()))
    }

    /// A palette query or a saved search, not Find Files.
    pub(super) fn searches_for_a_query(&self) -> bool {
        matches!(
            &self.location,
            TabLocation::SearchResults(SearchQuery { find: None, .. })
        )
    }

    /// The folder a search is limited to.
    pub(super) fn searched_folder(&self) -> Option<&Path> {
        match &self.location {
            TabLocation::SearchResults(SearchQuery {
                scope: Some(folder),
                find: None,
                ..
            }) => Some(folder),
            _ => None,
        }
    }

    /// The name of the folder that couldn't be read.
    pub(super) fn folder_title(&self, cx: &App) -> String {
        match self.searched_folder() {
            Some(folder) => nf_core::entry::display_name(folder),
            None => self.location.title(&crate::sidebar::boot_volume_name(cx)),
        }
    }

    /// Bring the index up to date for a search of the whole home folder. The
    /// search answers from the one there is and runs again with the new one.
    pub(super) fn refresh_index(&mut self, cx: &mut Context<Self>) {
        self.index_wait.0 = None;
        if !self.searches_for_a_query() || self.searched_folder().is_some() {
            return;
        }
        index_service::ensure_fresh(cx);
        if !index_service::is_building(cx) {
            return;
        }
        let observe = cx.observe_global::<index_service::IndexService>(|this, cx| {
            if !index_service::is_building(cx) {
                this.index_wait.0 = None;
                this.relist(cx);
            }
        });
        self.index_wait.0 = Some(observe);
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
            if let Some(folder) = query.scope.clone() {
                return Some(Box::new(move || read_below(&folder, &text)));
            }
            let inputs = engine::Inputs::capture(cx);
            return Some(Box::new(move || {
                Ok(entries(engine::all_hits(&text, &inputs)))
            }));
        }
        self.smart_folder_reader().or_else(|| self.flat_reader(cx))
    }

    /// Called whenever the listing navigates (any navigation): the filter
    /// closes, flat view turns off, a results tab starts in its ranking,
    /// and a local folder visit is recorded for frecency (spec 30 §7).
    pub(super) fn on_navigate_search(&mut self, cx: &mut Context<Self>) {
        self.clear_filter_state();
        self.flat.turn_off();
        self.refresh_index(cx);
        let default = crate::prefs::prefs(cx).listing.default_view().sort;
        let smart = self.smart_folder().is_some();
        self.sort = self.sort_before_smart.arrive(smart, self.sort, default);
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
            self.sort = default;
        }
        if let TabLocation::Local(path) = &self.location {
            let path = path.clone();
            crate::palette::visits::record(&path, cx);
        }
    }
}

fn entries(paths: Vec<PathBuf>) -> Vec<nf_core::Entry> {
    nf_search::hits::entries_for_paths(&paths)
}

/// The hits below `folder`, or why it can't be searched.
fn read_below(folder: &Path, query: &str) -> ListResult {
    std::fs::read_dir(folder).map_err(|e| ListError::from_io(&e))?;
    Ok(entries(engine::hits_below(folder, query)))
}

/// "N items found". `capped`: the search stops at a number of hits, and
/// "First 2,000 items found" says when it did.
fn found(count: usize, capped: bool) -> String {
    if capped && count >= RESULTS_TAB_LIMIT {
        return tf!("First {} items found", group_thousands(count as u64));
    }
    format_count(count, tr("item found"), tr("items found"))
}

/// Paste, dropping onto the background, New Folder and New File are
/// refused in a results tab, Recents, the Trash or a Smart Folder with a
/// notice (spec 40 F19, F27, F33, F43; files dropped on the Trash go to it before this).
/// Returns `true` when refused. The file-operations area calls this first.
pub fn refuse_in_results(location: &TabLocation, cx: &mut App) -> bool {
    let what = match location {
        TabLocation::SearchResults(_) => tr("Search results aren't"),
        TabLocation::Recents => tr("Recents isn't"),
        TabLocation::Trash => tr("The Trash isn't"),
        TabLocation::SmartFolder(_) => tr("The results of a Smart Folder aren't"),
        _ => return false,
    };
    crate::notices::show(
        cx,
        tf!("{what} a folder: paste or create files in a real folder"),
    );
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_status_says_when_there_may_be_more() {
        assert_eq!(found(0, true), "0 items found");
        assert_eq!(found(1, true), "1 item found");
        assert_eq!(found(1_999, true), "1,999 items found");
        assert_eq!(found(2_000, true), "First 2,000 items found");
        // Find Files lists everything.
        assert_eq!(found(2_000, false), "2,000 items found");
    }

    #[test]
    fn a_folder_that_is_gone_is_an_error() {
        let dir = crate::scripts::testdir::TestDir::new("search");
        std::fs::create_dir(dir.path().join("Garden")).unwrap();
        std::fs::write(dir.path().join("Garden/plan.png"), b"x").unwrap();
        let found = read_below(dir.path(), "ext:png").unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].path, dir.path().join("Garden/plan.png"));
        let gone = read_below(&dir.path().join("gone"), "ext:png");
        assert!(matches!(gone, Err(ListError::NotFound)));
    }
}
