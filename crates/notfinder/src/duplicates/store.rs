//! The duplicate searches of this session (F29 "Searching"): kept in
//! memory while the app runs and shared by every duplicates tab, so going
//! back or a second tab on the same folder never search again. Nothing
//! goes to disk.
//!
//! File operations report here: copies moved to the Trash or deleted leave
//! the sets at once; other changes (an undone Trash) mark the search as out
//! of date, which the view says next to its Search Again button.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::{App, BorrowAppContext, Global};
use nf_core::duplicates::{Phase, Search};

/// Finished searches kept for later tabs; the oldest go first.
const KEEP_SEARCHES: usize = 4;

#[derive(Default)]
pub struct Searches {
    searches: Vec<Arc<Search>>,
    /// Roots of searches whose result may be off since something changed.
    changed: HashSet<PathBuf>,
}

impl Global for Searches {}

fn usable(search: &Search) -> bool {
    matches!(
        search.phase(),
        Phase::Listing | Phase::Comparing | Phase::Done
    )
}

/// The search of `root`: one that runs or is done, else a new one.
pub fn search_for(root: &Path, cx: &mut App) -> Arc<Search> {
    let existing = cx
        .default_global::<Searches>()
        .searches
        .iter()
        .find(|s| s.root() == root && usable(s))
        .cloned();
    match existing {
        Some(search) => search,
        None => start(root.to_path_buf(), cx),
    }
}

/// Search `root` again (a running search of it is stopped).
pub fn search_again(root: &Path, cx: &mut App) -> Arc<Search> {
    cx.update_global::<Searches, _>(|searches, _| {
        searches.searches.retain(|s| {
            let replaced = s.root() == root;
            if replaced {
                s.cancel();
            }
            !replaced
        });
        searches.changed.remove(root);
    });
    start(root.to_path_buf(), cx)
}

fn start(root: PathBuf, cx: &mut App) -> Arc<Search> {
    log::info!("duplicates: searching {}", root.display());
    let search = Search::start(root);
    cx.update_global::<Searches, _>(|searches, _| {
        searches.searches.push(search.clone());
        while searches.searches.len() > KEEP_SEARCHES {
            let Some(oldest) = searches.searches.iter().position(|s| !s.is_running()) else {
                break;
            };
            searches.searches.remove(oldest);
        }
    });
    search
}

/// Whether the result of the search of `root` may be off.
pub fn is_changed(root: &Path, cx: &App) -> bool {
    cx.try_global::<Searches>()
        .is_some_and(|s| s.changed.contains(root))
}

/// `paths` went to the Trash or were deleted: take them out of every
/// search that holds them.
pub fn note_removed(paths: &[PathBuf], cx: &mut App) {
    if paths.is_empty() || cx.try_global::<Searches>().is_none() {
        return;
    }
    cx.update_global::<Searches, _>(|searches, _| {
        for search in &searches.searches {
            search.remove(paths);
        }
    });
}

/// Something changed at `paths` that the searches can't follow (an undo
/// put copies back): mark the searches that hold them as out of date.
pub fn note_changed(paths: &[PathBuf], cx: &mut App) {
    if paths.is_empty() || cx.try_global::<Searches>().is_none() {
        return;
    }
    cx.update_global::<Searches, _>(|searches, _| {
        let roots: Vec<PathBuf> = searches
            .searches
            .iter()
            .filter(|s| paths.iter().any(|p| p.starts_with(s.root())))
            .map(|s| s.root().to_path_buf())
            .collect();
        searches.changed.extend(roots);
    });
}
