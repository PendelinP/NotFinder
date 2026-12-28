//! Recents (spec 40 F27): a listing of the files opened lately, read with
//! Finder's own Spotlight query (`nf_search::recents`). It starts newest
//! first, grouped by day. While it is the active tab it is read again
//! every few seconds: `mdfind` has no cheap change notification, and a
//! file opened elsewhere should appear without a manual refresh.

use std::time::Duration;

use gpui::{Context, Task};
use nf_core::{ListError, SortDirection, SortKey, SortSpec};
use nf_i18n::tf;

use super::load::ListResult;
use super::Listing;
use crate::pane::TabLocation;

/// How often an active Recents tab is read again.
const POLL: Duration = Duration::from_secs(5);

/// The blocking read, for a background thread.
pub(super) fn read() -> ListResult {
    nf_search::recents::recent_entries(&nf_core::places::home_dir())
        .map_err(|e| ListError::Other(tf!("Spotlight didn't answer: {e}")))
}

/// The sort Recents starts with: most recently opened first.
pub(super) const INITIAL_SORT: SortSpec = SortSpec {
    key: SortKey::DateLastOpened,
    direction: SortDirection::Descending,
};

impl Listing {
    pub fn is_recents(&self) -> bool {
        matches!(self.location, TabLocation::Recents)
    }

    /// While this is the active Recents listing: read it again every
    /// [`POLL`]. `None` for anything else.
    pub(super) fn recents_poll(&self, cx: &mut Context<Self>) -> Option<Task<()>> {
        if !self.is_recents() || !self.active {
            return None;
        }
        Some(cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(POLL).await;
            if this.update(cx, |this, cx| this.reload(cx)).is_err() {
                break;
            }
        }))
    }
}
