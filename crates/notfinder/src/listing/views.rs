//! Per-listing state of the List, Icon and Column views, and the small
//! hooks the rest of the listing calls (navigation, view switches, sorting,
//! scrolling to an item, the focused item in Column view).

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{canvas, prelude::*, App, Context, Hsla, Pixels, Size};
use nf_core::group::{Grouping, SectionRun};
use nf_core::{Entry, SortKey, SortSpec};

use super::column_state::Columns;
use super::columns::{self, ColumnWidths, Fitted};
use super::icon_grid::{IconGrid, Shown, Zoom};
use super::rows::RowMap;
use super::{header_order, list_header, marquee, sizes, Listing, ViewMode};
use crate::pane::TabLocation;
use crate::prefs::ListingPrefs;

pub(super) struct ViewState {
    /// The listing's size on screen in the last frame (the pane's width).
    /// A new listing starts from the last size measured anywhere, so a new
    /// tab's first frame is laid out for the right width.
    pub size: Rc<Cell<Size<Pixels>>>,
    /// Preferred widths of the columns (List view).
    pub widths: ColumnWidths,
    /// A column header edge being dragged.
    pub resize: Option<list_header::ResizeDrag>,
    /// A column header being dragged to another place.
    pub reorder: header_order::ReorderState,
    /// The horizontal scrollbar's thumb being dragged.
    pub hscroll_drag: Option<super::hscroll::ThumbDrag>,
    pub marquee: marquee::MarqueeState,
    /// The icon size Icon view is laid out for.
    icon_size: u16,
    zoom: Zoom,
    pub sizes: sizes::FolderSizes,
    /// Metadata of the optional columns being read (`media.rs`).
    pub media: super::media::MediaLoads,
    pub columns: Columns,
    /// Section runs computed for an order (kept alive so the pointer
    /// comparison is reliable).
    groups: Option<GroupCache>,
    /// The item under the pointer (point-and-rename), by path.
    hovered: Option<std::path::PathBuf>,
    /// Column view's preview column (column_preview.rs), once shown.
    pub column_preview: Option<super::column_preview::ColumnPreview>,
}

type GroupCache = (Arc<Vec<u32>>, Arc<Vec<SectionRun>>);

thread_local! {
    /// The size most recently measured by any listing.
    static LAST_SIZE: Cell<Size<Pixels>> = Cell::new(Size::default());
    /// The column widths most recently set by dragging, so new tabs (and
    /// the second pane of a split) start from them. Not persisted.
    static LAST_WIDTHS: Cell<ColumnWidths> = Cell::new(ColumnWidths::default());
}

/// Remember widths the user just set for listings created later.
pub(super) fn remember_widths(widths: ColumnWidths) {
    LAST_WIDTHS.with(|last| last.set(widths));
}

impl Default for ViewState {
    fn default() -> Self {
        ViewState {
            size: Rc::new(Cell::new(LAST_SIZE.with(Cell::get))),
            widths: LAST_WIDTHS.with(Cell::get),
            resize: None,
            reorder: Default::default(),
            hscroll_drag: None,
            marquee: Default::default(),
            icon_size: ListingPrefs::ICON_SIZE_DEFAULT,
            zoom: Zoom::default(),
            sizes: Default::default(),
            media: Default::default(),
            columns: Columns::with_default_width(super::column_resize::last_default_width()),
            groups: None,
            hovered: None,
            column_preview: None,
        }
    }
}

/// The colour of an item's name. Folders and files share the normal text
/// colour (spec 40 F06; the icon tells them apart); selected rows use the
/// theme's selected-row text colour when it has one.
pub(super) fn name_color(_entry: &Entry, selected: bool, theme: &crate::theme::Colors) -> Hsla {
    selected
        .then_some(theme.row_selected_text)
        .flatten()
        .unwrap_or(theme.file_name)
}

/// `text` shortened with "…" so it fits `width` px at `font_size` in the
/// UI font. GPUI's own ellipsis doesn't kick in for the listing's cells
/// (a no-wrap text keeps the size of its first, unconstrained measurement),
/// so the views shorten their texts themselves.
pub fn fit_text(
    text: impl Into<gpui::SharedString>,
    width: f32,
    font_size: f32,
    cx: &App,
) -> gpui::SharedString {
    let text = text.into();
    if width <= 0.0 {
        return text;
    }
    let font = gpui::TextStyle::default().font();
    let mut wrapper = cx.text_system().line_wrapper(font, gpui::px(font_size));
    // A little slack for kerning and rounding.
    wrapper.truncate_line(text, gpui::px(width - 2.0), "…", &mut Vec::new())
}

/// The sync badge of a local item (spec 12 "Icons and badges", spec 23):
/// a white ▾ on a blue disc for online-only files, amber while a download
/// or eviction runs, ringed in the background colour, at the icon's
/// bottom-right corner. `size` is the disc's diameter.
pub(super) fn cloud_badge(
    entry: &Entry,
    is_local: bool,
    size: f32,
    theme: &crate::theme::Colors,
    cx: &mut App,
) -> Option<gpui::AnyElement> {
    use crate::cloud::CloudBadge;
    if !is_local {
        return None;
    }
    let fill = match crate::cloud::badge(&entry.path, entry.is_dir, cx)? {
        CloudBadge::OnlineOnly => gpui::rgb(0x0a84ff),
        CloudBadge::Working => gpui::rgb(0xf5a623),
    };
    let ring = (size / 8.0).max(1.0);
    Some(
        gpui::div()
            .absolute()
            .right(gpui::px(-ring))
            .bottom(gpui::px(-ring))
            .size(gpui::px(size + 2.0 * ring))
            .rounded_full()
            .border(gpui::px(ring))
            .border_color(theme.background)
            .bg(fill)
            .flex()
            .items_center()
            .justify_center()
            .text_size(gpui::px(size * 0.75))
            .line_height(gpui::px(size))
            .text_color(gpui::white())
            .child("▾")
            .into_any_element(),
    )
}

/// An invisible element that records the listing's size and asks for one
/// more frame when it changed (views lay out from the measured width).
pub(super) fn measure(size: Rc<Cell<Size<Pixels>>>) -> impl IntoElement {
    canvas(
        move |bounds, window, _| {
            if size.get() != bounds.size {
                size.set(bounds.size);
                LAST_SIZE.with(|last| last.set(bounds.size));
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

    /// Groups apply to List view only (spec 12). Recents sorted by date
    /// last opened is grouped by that date (spec 40 F27); otherwise Group
    /// by Kind when it is on.
    pub(super) fn view_grouping(&self, cx: &App) -> Grouping {
        if self.view_mode != ViewMode::List || self.is_compared() {
            Grouping::None
        } else if matches!(self.location, TabLocation::Recents)
            && self.sort.key == SortKey::DateLastOpened
        {
            Grouping::DateLastOpened
        } else if crate::prefs::prefs(cx).listing.group_by_kind {
            Grouping::Kind
        } else {
            Grouping::None
        }
    }

    /// Call after the view mode changed.
    pub(super) fn on_view_mode_changed(&mut self, old: ViewMode, cx: &mut Context<Self>) {
        if self.arrangement(cx) != self.arranged_with {
            self.rearrange(cx);
        }
        self.views.marquee.cancel();
        if old == ViewMode::Columns {
            self.views.columns.clear();
            self.close_column_preview(cx);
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
        self.views.media.cancel_all();
        self.views.columns.clear();
        self.views.marquee.cancel();
        self.views.zoom = Zoom::default();
        self.views.groups = None;
        self.views.hovered = None;
        self.file_ops.pending_column_rename = None;
    }

    /// A row or cell was entered (`true`) or left by the pointer.
    pub(super) fn set_hovered(&mut self, ix: usize, hovered: bool) {
        let path = self.entry(ix).map(|e| e.path.clone());
        if hovered {
            self.views.hovered = path;
        } else if self.views.hovered == path {
            self.views.hovered = None;
        }
    }

    /// Keyboard navigation takes over from the mouse until the pointer
    /// enters a row again (spec 12 "Point-and-rename").
    pub(super) fn forget_hover(&mut self) {
        self.views.hovered = None;
    }

    /// The item under the pointer, if it is still listed here: Return
    /// renames it before the focused item (spec 12 "Point-and-rename").
    #[allow(dead_code)] // rename
    pub fn hovered_entry(&self) -> Option<&Entry> {
        let path = self.views.hovered.as_ref()?;
        self.order
            .iter()
            .map(|&i| &self.entries[i as usize])
            .find(|e| &e.path == path)
    }

    /// Call when the current folder is listed again (refresh or a live
    /// change).
    pub(super) fn on_view_reload(&mut self, cx: &mut Context<Self>) {
        self.invalidate_totals_above(cx);
        self.reload_columns(cx);
    }

    /// Section runs of the current order when it is grouped.
    pub(super) fn section_runs(&mut self) -> Option<Arc<Vec<SectionRun>>> {
        // No sections while filtering (spec 31 §1).
        let grouping = self.arranged_with.grouping;
        if grouping == Grouping::None || self.is_filtering() || self.order.is_empty() {
            return None;
        }
        match &self.views.groups {
            Some((order, runs)) if Arc::ptr_eq(order, &self.order) => Some(runs.clone()),
            _ => {
                let runs = Arc::new(nf_core::group::runs_for(
                    &self.entries,
                    &self.order,
                    grouping,
                ));
                self.views.groups = Some((self.order.clone(), runs.clone()));
                Some(runs)
            }
        }
    }

    /// The List view's row model.
    pub(super) fn with_rows<R>(&mut self, cx: &App, f: impl FnOnce(RowMap) -> R) -> R {
        if let Some(rows) = self.aligned_rows() {
            return f(RowMap::aligned(rows));
        }
        let parent = self.row_offset(cx) > 0;
        let runs = self.section_runs();
        f(RowMap::new(
            parent,
            self.order.len(),
            runs.as_deref().map(|r| &r[..]),
        ))
    }

    /// The List view's columns, left to right: the location's own and the
    /// optional ones turned on (spec 40 F30), in the user's order (F36).
    pub(super) fn visible_columns(&self, cx: &App) -> Vec<columns::Column> {
        let prefs = &crate::prefs::prefs(cx).listing;
        let optional = columns::optional_from_ids(&prefs.columns);
        let mut columns = columns::columns_for(&self.location, &optional);
        header_order::arrange(&mut columns, &prefs.column_order);
        columns
    }

    /// Column widths on screen for the measured width.
    pub(super) fn fitted_columns(&self, cx: &App) -> Fitted {
        if self.is_compared() {
            let order = &crate::prefs::prefs(cx).listing.column_order;
            let width = f32::from(self.measured_width());
            let mut columns = columns::compared_columns(width);
            header_order::arrange(&mut columns, order);
            return columns::fit_compared(self.views.widths, columns, width);
        }
        let columns = self.visible_columns(cx);
        let mut width = f32::from(self.measured_width());
        if width <= 0.0 {
            // Not measured yet: the preferred widths (Name fills anyway).
            width = columns::unsqueezed_width(self.views.widths, &columns);
        }
        let fitted = columns::fit(self.views.widths, columns, width);
        match &self.views.resize {
            Some(drag) => fitted.hold(&drag.start),
            None => fitted,
        }
    }

    /// Icon view: cells per grid row for the measured width.
    pub(super) fn icon_columns(&self) -> usize {
        self.icon_grid()
            .columns_for(f32::from(self.measured_width()))
    }

    /// Icon view's layout for this listing's icon size.
    pub(super) fn icon_grid(&self) -> IconGrid {
        IconGrid::new(self.views.icon_size)
    }

    /// The size of the icons in Icon view, in px.
    pub fn icon_size(&self) -> u16 {
        self.views.icon_size
    }

    /// The icon size this listing should have. All folders share one; this
    /// and [`Self::set_icon_size`] are the places to change for one per folder.
    fn wanted_icon_size(&self, cx: &App) -> u16 {
        crate::prefs::prefs(cx).listing.icon_size()
    }

    /// Choose another icon size. It is written to disk by
    /// [`crate::prefs::save`]: the slider calls this many times a second.
    pub fn set_icon_size(&mut self, size: u16, cx: &mut Context<Self>) {
        crate::prefs::update_unsaved(cx, |p| p.listing.icon_size = size);
    }

    /// ⌘= / ⌘− / ⌘0 in Icon view: the next larger or smaller of the usual
    /// icon sizes, or (0) the default. `false` in the other views.
    pub fn zoom_icons(&mut self, steps: isize, cx: &mut Context<Self>) -> bool {
        if self.view_mode != ViewMode::Icons {
            return false;
        }
        self.set_icon_size(ListingPrefs::zoomed_icon_size(self.icon_size(), steps), cx);
        crate::prefs::save(cx);
        true
    }

    /// Lay Icon view out for the icon size it should have. What the user
    /// looks at stays in its place.
    pub(super) fn sync_icon_size(&mut self, cx: &App) {
        let wanted = self.wanted_icon_size(cx);
        if wanted == self.views.icon_size {
            return;
        }
        let old = self.shown_icons();
        self.views.icon_size = wanted;
        if self.view_mode != ViewMode::Icons {
            return;
        }
        // Its rectangle is anchored to cells that move now.
        self.views.marquee.cancel();
        let new = self.shown_icons();
        let top = self.views.zoom.step(old, new, self.selection.focused());
        let handle = self.scroll.0.borrow().base_handle.clone();
        handle.set_offset(gpui::point(handle.offset().x, gpui::px(-top)));
    }

    fn shown_icons(&self) -> Shown {
        let (bounds, offset) = self.list_geometry();
        Shown {
            grid: self.icon_grid(),
            columns: self.icon_columns(),
            len: self.order.len(),
            top: -f32::from(offset.y),
            height: f32::from(bounds.size.height),
        }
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
            // Search results, Recents and the Trash hold items from many
            // folders of this Mac.
            location if location.has_mac_items() => Some(TabLocation::Local(entry.path.clone())),
            other => other.child(&entry.name),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Colors;

    #[test]
    fn folders_and_files_share_the_name_colour() {
        for theme in nf_theme::presets::builtin() {
            let colors = Colors::from_roles(&theme.colors());
            let folder = Entry::synthetic("Docs", true);
            let file = Entry::synthetic("a.txt", false);
            assert_eq!(
                name_color(&folder, false, &colors),
                name_color(&file, false, &colors)
            );
            assert_eq!(name_color(&file, false, &colors), colors.file_name);
        }
    }
}
