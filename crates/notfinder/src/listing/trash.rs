//! The Trash (spec 40 F33): one listing of what lies in the Trash of every
//! drive (`nf_core::trash`), and how much that is for the header above it.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use gpui::{App, Context, Task};
use nf_core::format::{format_count, format_size};
use nf_core::Entry;
use nf_i18n::tr;

use super::load::ListResult;
use super::{Listing, LoadState};
use crate::pane::TabLocation;

/// The blocking read, for a background thread.
pub(super) fn read() -> ListResult {
    nf_core::trash::list(&nf_core::trash::current_folders())
}

/// The folders to watch while the Trash is shown: each drive's Trash, and
/// `/Volumes` for drives that come and go. Blocks.
pub(super) fn watched_folders() -> Vec<PathBuf> {
    let mut folders = nf_core::trash::current_folders();
    folders.retain(|folder| folder.is_dir());
    folders.push(PathBuf::from("/Volumes"));
    folders
}

/// The size of what is listed, measured in the background.
#[derive(Default)]
pub(super) struct TrashState {
    /// `None` while it is being measured, or too much to count.
    bytes: Option<u64>,
    cancel: Arc<AtomicBool>,
    _task: Option<Task<()>>,
}

impl Drop for TrashState {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

impl Listing {
    pub fn is_trash(&self) -> bool {
        matches!(self.location, TabLocation::Trash)
    }

    /// The Trash was read again: measure `entries`.
    pub(super) fn measure_trash(&mut self, entries: &Arc<Vec<Entry>>, cx: &mut Context<Self>) {
        if !self.is_trash() {
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let (items, flag) = (entries.clone(), cancel.clone());
        let walk = cx
            .background_executor()
            .spawn(async move { nf_core::trash::total_size(&items, &flag) });
        let task = cx.spawn(async move |this, cx| {
            let bytes = walk.await;
            this.update(cx, |this, cx| {
                this.trash.bytes = bytes;
                cx.notify();
            })
            .ok();
        });
        // Replacing the state cancels the walk before it.
        self.trash = TrashState {
            bytes: None,
            cancel,
            _task: Some(task),
        };
    }

    /// "6 items · 1.2 GB" for the header of the Trash; `None` when it is
    /// empty or can't be read, and in any other listing.
    pub fn trash_summary(&self) -> Option<String> {
        let shown = self.is_trash() && self.state == LoadState::Ready && !self.entries.is_empty();
        shown.then(|| summary(self.entries.len(), self.trash.bytes))
    }

    /// The folder whose privacy protection an error view explains: the one
    /// shown, `~/.Trash` for the Trash, or the file of a Smart Folder.
    pub(super) fn protected_folder(&self) -> Option<PathBuf> {
        if self.is_trash() {
            return Some(nf_core::places::home_dir().join(".Trash"));
        }
        self.location
            .local_path()
            .or(self.searched_folder())
            .or(self.smart_folder())
            .map(Path::to_path_buf)
    }

    /// The hint of a listing without any items.
    pub(super) fn empty_hint(&self, cx: &App) -> &'static str {
        if self.is_trash() {
            tr("The Trash is empty")
        } else if self.searches_for_a_query() || self.smart_folder().is_some() {
            match self.is_searching(cx) {
                true => tr("Searching…"),
                false => tr("Nothing found"),
            }
        } else {
            tr("Folder is empty")
        }
    }
}

fn summary(count: usize, bytes: Option<u64>) -> String {
    let items = format_count(count, tr("item"), tr("items"));
    match bytes {
        Some(bytes) => format!("{items} · {}", format_size(bytes)),
        None => items,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_summary_waits_for_the_size() {
        assert_eq!(summary(1, None), "1 item");
        assert_eq!(summary(6, Some(1_200_000)), "6 items · 1.2 MB");
    }
}
