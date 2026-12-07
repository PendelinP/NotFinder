//! Per-listing state of the List, Icon and Column views, and the small
//! hooks the rest of the listing calls (navigation, view switches, sorting,
//! scrolling to an item, the focused item in Column view).

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{canvas, prelude::*, App, Context, Pixels, Size};
use nf_core::group::SectionRun;
use nf_core::{Entry, SortSpec};

use super::column_state::Columns;
use super::columns::{self, ColumnWidths, Fitted};
use super::rows::RowMap;
use super::{icon_view, list_header, marquee, sizes, Listing, ViewMode};
use crate::pane::TabLocation;

#[derive(Default)]
pub(super) struct ViewState {
    /// The listing's size on screen in the last frame (the pane's width).
    pub size: Rc<Cell<Size<Pixels>>>,
    /// Preferred widths of Kind, Date Modified and Size (List view).
    pub widths: ColumnWidths,
    /// A column header edge being dragged.
    pub resize: Option<list_header::ResizeDrag>,
    /// The horizontal scrollbar's thumb being dragged.
    pub hscroll_drag: Option<super::hscroll::ThumbDrag>,
    pub marquee: marquee::MarqueeState,
    pub sizes: sizes::FolderSizes,
    pub columns: Columns,
    /// Section runs computed for an order (kept alive so the pointer
    /// comparison is reliable).
    groups: Option<GroupCache>,
}

type GroupCache = (Arc<Vec<u32>>, Arc<Vec<SectionRun>>);

/// An invisible element that records the listing's size and asks for one
/// more frame when it changed (views lay out from the measured width).
pub(super) fn measure(size: Rc<Cell<Size<Pixels>>>) -> impl IntoElement {
    canvas(
        move |bounds, window, _| {
            if size.get() != bounds.size {
                size.set(bounds.size);
                window.request_animation_frame();
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .size_full()
}

impl Listing {
    /// The listing's width in the last frame; 0 before the first one.
    pub fn measured_width(&self) -> Pixels {
        self.views.size.get().width
    }

    /// The sort the arrangement uses: Column view is always folders first
    /// by name (spec 12), whatever the tab's sort.
    pub(super) fn view_sort(&self) -> SortSpec {
        match self.view_mode {
            ViewMode::Columns => SortSpec::default(),
            _ => self.sort,
        }
    }

    /// Group by Kind applies to List view only (spec 12).
    pub(super) fn view_grouping(&self, cx: &App) -> bool {
        self.view_mode == ViewMode::List && crate::prefs::prefs(cx).listing.group_by_kind
    }

    /// Call after the view mode changed.
    pub(super) fn on_view_mode_changed(&mut self, old: ViewMode, cx: &mut Context<Self>) {
        if self.arrangement(cx) != self.arranged_with {
            self.rearrange(cx);
        }
        self.views.marquee.cancel();
        if old == ViewMode::Columns {
            self.views.columns.clear();
        }
        if self.view_mode == ViewMode::Columns {
            self.open_column_for_focus(0, cx);
        }
        if let Some(focus) = self.selection.focused() {
            self.scroll_to(focus, cx);
        }
    }

    /// Call when the listing shows another folder.
    pub(super) fn on_view_navigate(&mut self) {
        self.views.sizes.cancel_all();
        self.views.columns.clear();
        self.views.marquee.cancel();
        self.views.groups = None;
    }

    /// Section runs of the current order when it is grouped.
    pub(super) fn section_runs(&mut self) -> Option<Arc<Vec<SectionRun>>> {
        if !self.arranged_with.group_by_kind || self.order.is_empty() {
            return None;
        }
        match &self.views.groups {
            Some((order, runs)) if Arc::ptr_eq(order, &self.order) => Some(runs.clone()),
            _ => {
                let runs = Arc::new(nf_core::group::section_runs(&self.entries, &self.order));
                self.views.groups = Some((self.order.clone(), runs.clone()));
                Some(runs)
            }
        }
    }

    /// The List view's row model.
    pub(super) fn with_rows<R>(&mut self, cx: &App, f: impl FnOnce(RowMap) -> R) -> R {
        let parent = self.row_offset(cx) > 0;
        let runs = self.section_runs();
        f(RowMap::new(
            parent,
            self.order.len(),
            runs.as_deref().map(|r| &r[..]),
        ))
    }

    /// Column widths on screen for the measured width.
    pub(super) fn fitted_columns(&self) -> Fitted {
        columns::fit(self.views.widths, f32::from(self.measured_width()))
    }

    /// Icon view: cells per grid row for the measured width.
    pub(super) fn icon_columns(&self) -> usize {
        icon_view::columns_for(f32::from(self.measured_width()))
    }

    /// The row of the view's list that shows display index `ix`.
    pub(super) fn display_row(&mut self, ix: usize, cx: &App) -> usize {
        match self.view_mode {
            ViewMode::List => self.with_rows(cx, |rows| rows.row_of_item(ix)),
            ViewMode::Icons => ix / self.icon_columns(),
            ViewMode::Columns | ViewMode::Gallery => ix + self.row_offset(cx),
        }
    }

    /// The location to open for `entry` (a folder of this listing or of a
    /// Column view column).
    pub(super) fn location_of(&self, entry: &Entry) -> Option<TabLocation> {
        match &self.location {
            TabLocation::Local(_) => Some(TabLocation::Local(entry.path.clone())),
            other => other.child(&entry.name),
        }
    }
}
