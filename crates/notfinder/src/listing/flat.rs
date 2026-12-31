//! Flat view (spec 40 F22): a per-tab toggle that lists every file below
//! the current folder by relative path. Leaving the folder turns it off;
//! Refresh keeps it on. The walk is `nf_core::flat::list_flat`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use gpui::{App, Context};
use nf_core::flat::{list_flat, FLAT_CAP};
use nf_core::format::group_thousands;
use nf_i18n::{tf, tr};

use super::load::ListResult;
use super::{CompareRequest, Listing};
use crate::pane::TabLocation;

#[derive(Default)]
pub(super) struct FlatState {
    pub on: bool,
    /// Set by the walk when the cap cut the list short.
    cut: Arc<AtomicBool>,
    /// "Show hidden files" when the list was walked; walks again when the
    /// preference changes (hidden folders are skipped by the walk itself).
    walked_hidden: bool,
    _observe_prefs: Option<gpui::Subscription>,
}

impl FlatState {
    /// Back to the normal listing (toggle, or leaving the folder).
    pub fn turn_off(&mut self) {
        self.on = false;
        self._observe_prefs = None;
    }

    /// "List incomplete" text once after a capped walk.
    pub fn take_cut_notice(&mut self) -> Option<String> {
        self.cut.swap(false, Ordering::Relaxed).then(|| {
            tf!(
                "The list is incomplete: only the first {} files are shown",
                group_thousands(FLAT_CAP as u64)
            )
        })
    }
}

impl Listing {
    /// Whether this tab lists the files of all subfolders.
    pub fn is_flat(&self) -> bool {
        self.flat.on
    }

    /// Whether the items in subfolders are in the list, named by their path:
    /// in flat view, or while two folders are compared with their subfolders.
    pub fn lists_subfolders(&self) -> bool {
        self.is_flat() || self.compared.as_ref().is_some_and(|c| c.subfolders)
    }

    /// Show / Hide Files in Subfolders (local folders only).
    pub fn toggle_flat_view(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.location, TabLocation::Local(_)) {
            crate::notices::show(
                cx,
                tr("Files in subfolders can only be shown for folders on this Mac"),
            );
            return;
        }
        if self.ask_comparison(CompareRequest::Subfolders, cx) {
            return;
        }
        self.flat.on = !self.flat.on;
        self.selection.reset();
        if !self.flat.on {
            self.flat.turn_off();
            self.restore_folder_view(cx);
        } else {
            self.flat.walked_hidden = crate::prefs::prefs(cx).listing.show_hidden_files;
            self.flat._observe_prefs =
                Some(cx.observe_global::<crate::prefs::PrefsGlobal>(|this, cx| {
                    let hidden = crate::prefs::prefs(cx).listing.show_hidden_files;
                    if this.flat.on && hidden != this.flat.walked_hidden {
                        this.flat.walked_hidden = hidden;
                        this.reload(cx);
                    }
                }));
            crate::notices::show(
                cx,
                tf!(
                    "Showing the files in all subfolders (up to {})",
                    group_thousands(FLAT_CAP as u64)
                ),
            );
        }
        self.reload(cx);
        cx.notify();
    }

    /// The walk for a flat listing, when flat view is on.
    pub(super) fn flat_reader(&self, cx: &App) -> Option<Box<dyn FnOnce() -> ListResult + Send>> {
        let TabLocation::Local(root) = &self.location else {
            return None;
        };
        if !self.flat.on {
            return None;
        }
        let root = root.clone();
        let show_hidden = crate::prefs::prefs(cx).listing.show_hidden_files;
        let cut = self.flat.cut.clone();
        Some(Box::new(move || {
            let listing = list_flat(&root, show_hidden, FLAT_CAP);
            cut.store(listing.truncated, Ordering::Relaxed);
            Ok(listing.entries)
        }))
    }
}
