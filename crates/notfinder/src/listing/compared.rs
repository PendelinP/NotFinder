//! The listing while its folder is compared with the one in the other pane
//! (spec 44). The comparison (`crate::compare`) reads both folders, so that
//! both lists and the results between them always come from the same look at
//! them. The listing shows what it is given, as a List with three columns
//! and gaps, and passes on what the user asks for: sorting, filtering and
//! reading again concern both sides.
//!
//! Selecting, opening, renaming, dragging and the menus work as always. The
//! tab's own view and sort are kept aside and come back afterwards.

use std::path::PathBuf;
use std::sync::Arc;

use gpui::{App, Context, UniformListScrollHandle, WeakEntity};
use nf_core::{Entry, SortSpec};

use super::filter::FilterSpec;
use super::rows::AlignedRows;
use super::{Listing, ListingEvent, LoadState, ViewMode};
use crate::compare::{Comparison, Role};
use crate::folder_views::FolderView;

/// What a compared listing asks its comparison for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompareRequest {
    /// Read the folder again: the user asked for it, or NotFinder changed
    /// something in it.
    Read,
    /// Something in the folder changed.
    Changed,
    /// The filter or a preference changed: the same items, other rows.
    Arrange,
    Sort(SortSpec),
    /// Compared folders are lists. Stop comparing and do this instead.
    EndWith(Instead),
}

/// What the user chose that isn't possible while comparing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Instead {
    View(ViewMode),
    /// Show Files in Subfolders.
    Flat,
}

pub(super) struct Compared {
    comparison: WeakEntity<Comparison>,
    role: Role,
    /// The folder it is compared with.
    pub(super) other: PathBuf,
    /// The view before, which comes back afterwards.
    pub(super) before: FolderView,
    /// `None` until both folders were read: the list stays as it was.
    rows: Option<AlignedRows>,
    /// Items in the folder, also those that aren't in the list now.
    listed: usize,
    /// What to say when there are no rows.
    hint: Option<&'static str>,
    /// One of the two filters goes by what is in the files.
    pub(super) filters_need_media: bool,
}

/// What a listing shows of a comparison.
pub struct ComparedRows {
    pub entries: Arc<Vec<Entry>>,
    /// The items in the list, in the order of the rows.
    pub order: Vec<u32>,
    pub rows: AlignedRows,
    pub listed: usize,
    /// What to say when there are no rows; `None`: as always.
    pub hint: Option<&'static str>,
    /// One of the two filters goes by what is in the files: all of them are
    /// wanted then, on both sides.
    pub filters_need_media: bool,
}

impl Listing {
    pub fn is_compared(&self) -> bool {
        self.compared.is_some()
    }

    /// The comparison this listing is part of, and as what.
    pub fn comparison(&self) -> Option<(gpui::Entity<Comparison>, Role)> {
        let compared = self.compared.as_ref()?;
        Some((compared.comparison.upgrade()?, compared.role))
    }

    /// The rows with their gaps, once there are results.
    pub(super) fn aligned_rows(&self) -> Option<&AlignedRows> {
        self.compared.as_ref()?.rows.as_ref()
    }

    /// The number of items in the compared folder.
    pub(super) fn compared_len(&self) -> Option<usize> {
        let compared = self.compared.as_ref()?;
        compared.rows.as_ref().map(|_| compared.listed)
    }

    /// Whether the list would start with ".." if its folder weren't
    /// compared. A filter doesn't hide it here: both lists have it, or none.
    pub fn has_parent_row(&self, cx: &App) -> bool {
        crate::prefs::prefs(cx).explorer.show_parent_row && self.location.parent().is_some()
    }

    pub fn scroll_handle(&self) -> UniformListScrollHandle {
        self.scroll.clone()
    }

    pub fn filter_spec(&self) -> Arc<FilterSpec> {
        self.filter.spec.clone()
    }

    /// Fill in what is known about these items of the folder besides what
    /// was read of it: folder sizes and what is in the files. Sorting and
    /// filtering go by it, too.
    pub fn with_known_facts(&self, entries: Arc<Vec<Entry>>, cx: &mut App) -> Arc<Vec<Entry>> {
        let entries = self.with_known_totals(entries, cx);
        self.with_known_media(entries, cx)
    }

    /// Become one side of `comparison`: a List in its `sort`. `other` is the
    /// folder it is compared with.
    pub fn enter_comparison(
        &mut self,
        comparison: WeakEntity<Comparison>,
        role: Role,
        other: PathBuf,
        sort: SortSpec,
        cx: &mut Context<Self>,
    ) {
        self.leave_comparison(false, cx);
        if self.is_flat() {
            self.toggle_flat_view(cx);
        }
        let before = self.tab_or_folder_view();
        self.show_view(
            FolderView {
                view: ViewMode::List,
                sort,
            },
            cx,
        );
        self.compared = Some(Compared {
            comparison,
            role,
            other,
            before,
            rows: None,
            listed: 0,
            hint: None,
            filters_need_media: false,
        });
        self.search_contents_again(cx);
        // Without groups.
        self.rearrange(cx);
        cx.emit(ListingEvent::Changed);
    }

    /// Show the comparison's rows.
    pub fn show_compared(&mut self, rows: ComparedRows, sort: SortSpec, cx: &mut Context<Self>) {
        let Some(compared) = &mut self.compared else {
            return;
        };
        compared.rows = Some(rows.rows);
        compared.listed = rows.listed;
        compared.hint = rows.hint;
        compared.filters_need_media = rows.filters_need_media;
        self.sort = sort;
        self.state = LoadState::Ready;
        self.loader.abandon();
        self.reread_own_folder(cx);
        let snapshot = Some(self.snapshot());
        let arrangement = self.arrangement(cx);
        self.install(rows.entries, rows.order, arrangement, snapshot, cx);
    }

    /// Both sides are the other way round now.
    pub fn set_role(&mut self, role: Role, cx: &mut Context<Self>) {
        if let Some(compared) = &mut self.compared {
            compared.role = role;
            cx.notify();
        }
    }

    /// The comparison's order, before there are results.
    pub fn set_compared_sort(&mut self, sort: SortSpec, cx: &mut Context<Self>) {
        if self.compared.is_some() {
            self.apply_sort(sort, cx);
        }
    }

    /// Back to the tab's own view of the folder. `behind`: the comparison
    /// doesn't have all of the folder, or not as it is now. An ordinary list
    /// must not look complete then.
    pub fn leave_comparison(&mut self, behind: bool, cx: &mut Context<Self>) {
        let had_rows = self.aligned_rows().is_some();
        let Some(view) = self.forget_comparison() else {
            return;
        };
        self.show_view(view, cx);
        // Without the gaps, and with groups again.
        self.rearrange(cx);
        // Without results the list went on by itself.
        if behind && had_rows {
            self.complete(cx);
        }
        cx.emit(ListingEvent::Changed);
    }

    /// The listing goes elsewhere: give it the tab's view back without
    /// arranging anything.
    pub(super) fn drop_comparison(&mut self) {
        if let Some(view) = self.forget_comparison() {
            self.view_mode = view.view;
            self.sort = view.sort;
        }
    }

    fn forget_comparison(&mut self) -> Option<FolderView> {
        self.compared.take().map(|compared| compared.before)
    }

    /// Pass `request` on to the comparison. `false`: there is none.
    pub(super) fn ask_comparison(&self, request: CompareRequest, cx: &mut Context<Self>) -> bool {
        if self.compared.is_none() {
            return false;
        }
        cx.emit(ListingEvent::Compare(request));
        true
    }

    /// Select these of the folder's `entries`, as far as they are in the
    /// list, and scroll to the first one.
    pub fn select_entries(&mut self, entries: &[usize], cx: &mut Context<Self>) {
        let wanted: std::collections::HashSet<usize> = entries.iter().copied().collect();
        let mut items: Vec<usize> = (0..self.order.len()).collect();
        items.retain(|&ix| wanted.contains(&(self.order[ix] as usize)));
        self.selection.set_selected(items.iter().copied());
        self.selection.set_focused(items.first().copied());
        if let Some(&first) = items.first() {
            self.scroll_to(first, cx);
        }
        self.selection_changed(cx);
    }

    /// What an empty list says while comparing: `None` is the usual hint.
    pub(super) fn compared_hint(&self) -> Option<&'static str> {
        let compared = self.compared.as_ref()?;
        match compared.rows.as_ref()?.is_empty() {
            true => compared.hint,
            // The gaps say it all.
            false => Some(""),
        }
    }
}
