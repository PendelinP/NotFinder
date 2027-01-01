//! Dragging files (spec 15): a press on an item's name that moves 6 px
//! starts a native drag session with the item (or the whole selection when
//! the item is selected), so it can be dropped anywhere, including back
//! into NotFinder. Drops (from NotFinder or other apps) land on folder
//! rows, the ".." row, a Column view column, or the pane's folder, and
//! dispatch [`DropFiles`](crate::actions::file_ops::DropFiles) for the
//! workspace to run (same volume moves, another volume copies, ⌥ copies,
//! ⌘ moves). Search results take drops on their folder rows only and
//! refuse the rest with a notice (spec 40 F19). Files dropped anywhere on
//! the Trash go to the Trash (F33).
//!
//! Views call [`Listing::file_drag_name_cell`] on each item's name cell
//! (or [`Listing::file_drag_column_cell`] on a Column view row),
//! [`Listing::file_drop_parent_cell`] on the ".." row,
//! [`Listing::file_drop_column`] on a Column view column and
//! [`Listing::file_drop_body`] on the scrolling body.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gpui::{
    prelude::*, px, App, Context, Div, DragMoveEvent, ExternalPaths, InteractiveElement,
    MouseButton, MouseMoveEvent, Pixels, Point, Stateful, Styled, Window,
};
use nf_core::volumes::same_volume;
use nf_i18n::tr;
use nf_macos::drag::DropBadge;

use super::Listing;
use crate::actions::file_ops::{DropFiles, TrashFiles};
use crate::pane::TabLocation;
use crate::theme::ActiveTheme;

/// A press becomes a drag after this many pixels on either axis.
const DRAG_THRESHOLD: f32 = 6.;
/// Clicks right after a drag ended are not clicks.
const CLICK_GUARD: Duration = Duration::from_millis(400);

/// An item of the listing or, in Column view, of one of its columns.
/// Column 0 is the listing itself (`ix` is a display index).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemRef {
    pub col: usize,
    pub ix: usize,
}

impl ItemRef {
    pub fn listing(ix: usize) -> Self {
        ItemRef { col: 0, ix }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropRow {
    /// The ".." row.
    Parent,
    /// A folder row.
    Item(ItemRef),
    /// The empty space of a Column view column (the folder it lists).
    Column(usize),
}

#[derive(Default)]
pub struct DragState {
    /// The item whose name the left button went down on, and where. Not its
    /// row: the list can change until the drag begins.
    press: Option<(PathBuf, Point<Pixels>)>,
    /// A file drag hovers the pane body.
    over_body: bool,
    over_row: Option<DropRow>,
    ended_at: Option<Instant>,
    /// (destination, first source) → same volume, for the drag badge.
    volume_cache: Option<(PathBuf, PathBuf, bool)>,
}

/// Files were dropped on the folder `dest` of this Mac: move or copy them
/// there, as the keys held now say. Files that another app only promises are
/// written there by it.
pub fn drop_into(paths: &ExternalPaths, dest: PathBuf, window: &mut Window, cx: &mut App) {
    if nf_macos::promises::dragged() {
        let promised = nf_macos::promises::take_dropped();
        let ws = window.root::<crate::workspace::Workspace>().flatten();
        if let (Some(promised), Some(ws)) = (promised, ws) {
            ws.update(cx, |ws, cx| ws.receive_dropped(promised, dest, window, cx));
        }
        return;
    }
    let held = nf_macos::drag::held_modifiers();
    window.dispatch_action(
        Box::new(DropFiles {
            paths: paths.paths().to_vec(),
            dest,
            force_copy: held.option,
            force_move: held.command && !held.option,
        }),
        cx,
    );
}

/// Files that another app only promises can't go to a server, the Trash or
/// the Drop Stack: there is no file yet. Says so and returns true if the drop
/// that is being handled brings such files.
pub fn refuse_promised(cx: &mut App) -> bool {
    let promised = nf_macos::promises::dragged();
    if promised {
        crate::notices::show(cx, tr("This can only be dropped into a folder on this Mac"));
    }
    promised
}

impl Listing {
    /// Whether a click should be ignored because a drag just ended.
    pub(super) fn suppress_click_after_drag(&self) -> bool {
        self.file_ops
            .drag
            .ended_at
            .is_some_and(|t| t.elapsed() < CLICK_GUARD)
    }

    /// Local folders and the Trash take drops anywhere; search results and
    /// Recents on folder rows.
    fn takes_drops(&self) -> bool {
        self.location.has_mac_items()
    }

    /// Folder rows take drops of their own; not in the Trash, where every
    /// drop means "to the Trash".
    fn rows_take_drops(&self) -> bool {
        self.takes_drops() && !self.is_trash()
    }

    /// Where a drop on `row` (`None`: the body) lands.
    fn drop_target_path(&self, row: Option<DropRow>) -> Option<PathBuf> {
        if let Some(DropRow::Item(item)) = row {
            return self
                .column_entry(item.col, item.ix)
                .filter(|e| e.is_navigable_dir())
                .map(|e| e.path.clone());
        }
        let folder = self.location.local_path()?;
        match row {
            None => Some(folder.to_path_buf()),
            Some(DropRow::Parent) => folder.parent().map(Path::to_path_buf),
            Some(DropRow::Column(col)) => self.column_folder(col),
            Some(DropRow::Item(_)) => None,
        }
    }

    fn update_badge(&mut self, paths: &[PathBuf], dest: Option<PathBuf>) {
        let Some(dest) = dest else {
            nf_macos::drag::set_drop_badge(DropBadge::None);
            return;
        };
        let Some(first) = paths.first() else {
            return;
        };
        let cached = self
            .file_ops
            .drag
            .volume_cache
            .as_ref()
            .filter(|(d, f, _)| *d == dest && f == first)
            .map(|(_, _, same)| *same);
        let same = cached.unwrap_or_else(|| {
            let same = same_volume(first, &dest);
            self.file_ops.drag.volume_cache = Some((dest.clone(), first.clone(), same));
            same
        });
        let held = nf_macos::drag::held_modifiers();
        nf_macos::drag::set_drop_badge(DropBadge::for_drop(held, Some(same)));
    }

    /// The highlighted drop row, while a file drag is over this pane.
    pub(super) fn drop_row(&self, cx: &gpui::App) -> Option<DropRow> {
        cx.has_active_drag()
            .then_some(self.file_ops.drag.over_row)
            .flatten()
    }

    fn body_drag_move(&mut self, event: &DragMoveEvent<ExternalPaths>, cx: &mut Context<Self>) {
        let inside = event.bounds.contains(&event.event.position);
        let was = (self.file_ops.drag.over_body, self.file_ops.drag.over_row);
        self.file_ops.drag.over_body = inside;
        self.file_ops.drag.over_row = None;
        if inside && self.is_trash() {
            nf_macos::drag::set_drop_badge(DropBadge::Move);
        } else if inside && matches!(self.location, TabLocation::Remote(_)) {
            // An upload; the Drop Stack isn't delivered there (spec 43).
            let badge = match crate::drop_stack::store::drag(cx) {
                Some(_) => DropBadge::None,
                None => DropBadge::Copy,
            };
            nf_macos::drag::set_drop_badge(badge);
        } else if inside && self.takes_drops() {
            let paths = event.drag(cx).paths().to_vec();
            let dest = self.drop_target_path(None);
            self.update_badge(&paths, dest);
        }
        if inside || was != (inside, None) {
            cx.notify();
        }
    }

    fn row_drag_move(
        &mut self,
        row: DropRow,
        event: &DragMoveEvent<ExternalPaths>,
        cx: &mut Context<Self>,
    ) {
        if !event.bounds.contains(&event.event.position) || !self.file_ops.drag.over_body {
            return;
        }
        self.file_ops.drag.over_row = Some(row);
        let paths = event.drag(cx).paths().to_vec();
        let dest = self.drop_target_path(Some(row));
        // Dropping a folder onto itself does nothing.
        let dest = dest.filter(|d| !paths.iter().any(|p| p == d));
        self.update_badge(&paths, dest);
    }

    fn drop_paths(
        &mut self,
        row: Option<DropRow>,
        paths: &ExternalPaths,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.file_ops.drag.over_body = false;
        self.file_ops.drag.over_row = None;
        cx.notify();
        if let TabLocation::Remote(_) = &self.location {
            let target = Some(self.location.clone());
            crate::remote::drag::drop_mac_files(target, paths.paths().to_vec(), window, cx);
            return;
        }
        if self.is_trash() {
            if refuse_promised(cx) {
                return;
            }
            let paths = paths.paths().to_vec();
            window.dispatch_action(Box::new(TrashFiles { paths }), cx);
            return;
        }
        // Results aren't a folder: only their folder rows take drops.
        if row.is_none() && crate::listing::refuse_in_results(&self.location, cx) {
            return;
        }
        if !self.takes_drops() {
            crate::notices::show(cx, tr("Dropping files here isn't supported yet"));
            return;
        }
        let Some(dest) = self.drop_target_path(row) else {
            return;
        };
        drop_into(paths, dest, window, cx);
    }

    fn body_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((_, start)) = self.file_ops.drag.press else {
            return;
        };
        if event.pressed_button != Some(MouseButton::Left) {
            self.file_ops.drag.press = None;
            return;
        }
        let delta = event.position - start;
        if f32::from(delta.x).abs() < DRAG_THRESHOLD && f32::from(delta.y).abs() < DRAG_THRESHOLD {
            return;
        }
        let pressed = self.file_ops.drag.press.take();
        if let Some(item) = pressed.and_then(|(path, _)| self.find_item(&path)) {
            self.start_file_drag(item, window, cx);
        }
    }

    /// The paths a drag of `item` carries: its column's selection when the
    /// item is part of it, else the item alone.
    fn drag_paths(&self, item: ItemRef) -> Vec<PathBuf> {
        let Some(entry) = self.column_entry(item.col, item.ix) else {
            return Vec::new();
        };
        match self
            .column_selection(item.col)
            .filter(|s| s.is_selected(item.ix))
        {
            Some(selection) => selection
                .sorted()
                .into_iter()
                .filter_map(|ix| self.column_entry(item.col, ix))
                .map(|e| e.path.clone())
                .collect(),
            None => vec![entry.path.clone()],
        }
    }

    fn start_file_drag(&mut self, item: ItemRef, window: &mut Window, cx: &mut Context<Self>) {
        // Items of local folders and search results are files on this Mac.
        if !self.shows_local_items() {
            return;
        }
        let Some(entry) = self.column_entry(item.col, item.ix) else {
            return;
        };
        if self.is_renaming_path(&entry.path) {
            return; // A row being renamed can't be dragged.
        }
        let paths = self.drag_paths(item);
        // The press became a file drag: no rubber band.
        self.views.marquee.cancel();
        let Some(view) = crate::ops::ns_view(window) else {
            return;
        };
        let (tx, rx) = futures::channel::oneshot::channel::<()>();
        // SAFETY: the window's own content view, on the main thread, while
        // a left-mouse-dragged event is being handled.
        let started = unsafe {
            nf_macos::drag::begin_file_drag(
                view,
                &paths,
                Box::new(move || {
                    let _ = tx.send(());
                }),
            )
        };
        if !started {
            return;
        }
        cx.spawn_in(window, async move |this, cx| {
            let _ = rx.await;
            this.update(cx, |this, cx| {
                this.file_ops.drag = Default::default();
                this.file_ops.drag.ended_at = Some(Instant::now());
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Hook an item's name cell (or cell): it starts drags and, for
    /// folders, takes drops (highlighted while a drag is over it).
    pub(super) fn file_drag_name_cell(&self, ix: usize, cell: Div, cx: &mut Context<Self>) -> Div {
        let cell = crate::remote::drag::name_cell(self, ix, cell, cx);
        self.file_drag_column_cell(ItemRef::listing(ix), cell, cx)
    }

    /// [`Self::file_drag_name_cell`] for an item of any Column view column.
    pub(super) fn file_drag_column_cell(
        &self,
        item: ItemRef,
        cell: Div,
        cx: &mut Context<Self>,
    ) -> Div {
        let cell = cell.on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event: &gpui::MouseDownEvent, _, _| {
                let pressed = this.column_entry(item.col, item.ix);
                let path = pressed.map(|entry| entry.path.clone());
                this.file_ops.drag.press = path.map(|path| (path, event.position));
            }),
        );
        let is_folder = self
            .column_entry(item.col, item.ix)
            .is_some_and(|e| e.is_navigable_dir());
        if !is_folder || !self.rows_take_drops() {
            return cell;
        }
        let row = DropRow::Item(item);
        let highlight = self.drop_row(cx) == Some(row);
        let theme = cx.theme();
        cell.when(highlight, |d| d.bg(theme.row_selected).rounded(px(4.)))
            .on_drag_move::<ExternalPaths>(
                cx.listener(move |this, event, _, cx| this.row_drag_move(row, event, cx)),
            )
            .on_drop::<ExternalPaths>(cx.listener(move |this, paths, window, cx| {
                this.drop_paths(Some(row), paths, window, cx)
            }))
    }

    /// Hook the ".." row's name cell: drops go to the parent folder.
    pub(super) fn file_drop_parent_cell(&self, cell: Div, cx: &mut Context<Self>) -> Div {
        if self.location.local_path().is_none() {
            return cell;
        }
        let highlight = self.drop_row(cx) == Some(DropRow::Parent);
        let theme = cx.theme();
        cell.when(highlight, |d| d.bg(theme.row_selected).rounded(px(4.)))
            .on_drag_move::<ExternalPaths>(
                cx.listener(|this, event, _, cx| this.row_drag_move(DropRow::Parent, event, cx)),
            )
            .on_drop::<ExternalPaths>(cx.listener(|this, paths, window, cx| {
                this.drop_paths(Some(DropRow::Parent), paths, window, cx)
            }))
    }

    /// Hook a Column view column: drops on its empty space land in the
    /// folder it lists (tinted while a drag is over it).
    pub(super) fn file_drop_column(
        &self,
        col: usize,
        column: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        if self.location.local_path().is_none() {
            return column;
        }
        let row = DropRow::Column(col);
        let tint = cx.theme().accent.opacity(0.13);
        column
            .when(self.drop_row(cx) == Some(row), |d| d.bg(tint))
            .on_drag_move::<ExternalPaths>(
                cx.listener(move |this, event, _, cx| this.row_drag_move(row, event, cx)),
            )
            .on_drop::<ExternalPaths>(cx.listener(move |this, paths, window, cx| {
                this.drop_paths(Some(row), paths, window, cx)
            }))
    }

    /// The tint of the pane body while a drag over it would drop into the
    /// pane's folder. Rows with a background of their own paint it too.
    pub(super) fn body_drop_tint(&self, cx: &gpui::App) -> Option<gpui::Hsla> {
        let tinted = cx.has_active_drag()
            && self.file_ops.drag.over_body
            && self.file_ops.drag.over_row.is_none()
            && (self.location.local_path().is_some() || self.is_trash());
        tinted.then(|| cx.theme().accent.opacity(0.13))
    }

    /// Developer tool (`app/smoke.rs`): what a file drag lights up here.
    pub fn drop_highlight(&self, cx: &gpui::App) -> &'static str {
        if self.drop_row(cx).is_some() {
            "row"
        } else if self.body_drop_tint(cx).is_some() {
            "pane"
        } else {
            "-"
        }
    }

    /// Hook the pane body: drags start here once the pointer moved far
    /// enough, and drops anywhere else land in the pane's folder (the
    /// whole body is tinted while a drag is over it).
    pub(super) fn file_drop_body(
        &self,
        body: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let body = crate::remote::drag::body(self, body, cx);
        body.when_some(self.body_drop_tint(cx), |d, tint| d.bg(tint))
            .on_mouse_move(cx.listener(Self::body_mouse_move))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.file_ops.drag.press = None),
            )
            .on_drag_move::<ExternalPaths>(
                cx.listener(|this, event, _, cx| this.body_drag_move(event, cx)),
            )
            .on_drop::<ExternalPaths>(
                cx.listener(|this, paths, window, cx| this.drop_paths(None, paths, window, cx)),
            )
            .child(Self::drag_leave_watcher(cx))
    }

    /// Takes the highlight down when a file drag leaves the window.
    fn drag_leave_watcher(cx: &mut Context<Self>) -> impl IntoElement {
        let listing = cx.weak_entity();
        crate::ui::on_files_left(move |cx| {
            listing
                .update(cx, |this, cx| {
                    let drag = &mut this.file_ops.drag;
                    if drag.over_body || drag.over_row.is_some() {
                        drag.over_body = false;
                        drag.over_row = None;
                        cx.notify();
                    }
                })
                .ok();
        })
    }
}
