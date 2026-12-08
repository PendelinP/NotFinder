//! Dragging files (spec 15): a press on an item's name that moves 6 px
//! starts a native drag session with the item (or the whole selection when
//! the item is selected), so it can be dropped anywhere, including back
//! into NotFinder. Drops (from NotFinder or other apps) land on folder
//! rows, the ".." row, or the pane's folder, and dispatch
//! [`DropFiles`](crate::actions::file_ops::DropFiles) for the workspace to
//! run (same volume moves, another volume copies, ⌥ copies, ⌘ moves).
//!
//! Views call [`Listing::file_drag_name_cell`] on each item's name cell,
//! [`Listing::file_drop_parent_cell`] on the ".." row and
//! [`Listing::file_drop_body`] on the scrolling body.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gpui::{
    prelude::*, px, Context, Div, DragMoveEvent, ExternalPaths, InteractiveElement, MouseButton,
    MouseMoveEvent, Pixels, Point, Stateful, Styled, Window,
};
use nf_macos::drag::DropBadge;

use super::Listing;
use crate::actions::file_ops::DropFiles;
use crate::pane::TabLocation;
use crate::theme::ActiveTheme;

/// A press becomes a drag after this many pixels on either axis.
const DRAG_THRESHOLD: f32 = 6.;
/// Clicks right after a drag ended are not clicks.
const CLICK_GUARD: Duration = Duration::from_millis(400);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DropRow {
    /// The ".." row.
    Parent,
    /// A folder row (display index).
    Item(usize),
}

#[derive(Default)]
pub struct DragState {
    /// Where the left button went down on an item's name.
    press: Option<(usize, Point<Pixels>)>,
    /// A file drag hovers the pane body.
    over_body: bool,
    over_row: Option<DropRow>,
    ended_at: Option<Instant>,
    /// (destination, first source) → same volume, for the drag badge.
    volume_cache: Option<(PathBuf, PathBuf, bool)>,
}

fn same_volume(a: &Path, b: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    match (std::fs::symlink_metadata(a), std::fs::metadata(b)) {
        (Ok(a), Ok(b)) => a.dev() == b.dev(),
        _ => false,
    }
}

impl Listing {
    /// Whether a click should be ignored because a drag just ended.
    pub(super) fn suppress_click_after_drag(&self) -> bool {
        self.file_ops
            .drag
            .ended_at
            .is_some_and(|t| t.elapsed() < CLICK_GUARD)
    }

    fn drop_target_path(&self, row: Option<DropRow>) -> Option<PathBuf> {
        let folder = self.location.local_path()?;
        match row {
            None => Some(folder.to_path_buf()),
            Some(DropRow::Parent) => folder.parent().map(Path::to_path_buf),
            Some(DropRow::Item(ix)) => self.entry(ix).map(|e| e.path.clone()),
        }
    }

    fn update_badge(&mut self, paths: &[PathBuf], dest: Option<PathBuf>) {
        let Some(dest) = dest else {
            nf_macos::drag::set_drop_badge(DropBadge::None);
            return;
        };
        let held = nf_macos::drag::held_modifiers();
        let badge = if held.option {
            DropBadge::Copy
        } else if held.command {
            DropBadge::Move
        } else {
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
            if same {
                DropBadge::Move
            } else {
                DropBadge::Copy
            }
        };
        nf_macos::drag::set_drop_badge(badge);
    }

    /// The highlighted drop row, while a file drag is over this pane.
    pub(super) fn drop_row(&self, cx: &gpui::App) -> Option<DropRow> {
        cx.has_active_drag()
            .then_some(self.file_ops.drag.over_row)
            .flatten()
    }

    fn body_drag_move(
        &mut self,
        event: &DragMoveEvent<ExternalPaths>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(view) = crate::ops::ns_view(window) {
            // SAFETY: the window's own content view, on the main thread.
            unsafe { nf_macos::drag::install_drop_badge_hook(view) };
        }
        let inside = event.bounds.contains(&event.event.position);
        let was = (self.file_ops.drag.over_body, self.file_ops.drag.over_row);
        self.file_ops.drag.over_body = inside;
        self.file_ops.drag.over_row = None;
        if inside && self.location.local_path().is_some() {
            let paths = event.drag(cx).paths().to_vec();
            let dest = self.drop_target_path(None);
            self.update_badge(&paths, dest);
        } else if was.0 && !inside {
            nf_macos::drag::set_drop_badge(DropBadge::Copy);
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
        if !matches!(self.location, TabLocation::Local(_)) {
            crate::notices::show(cx, "Dropping files here isn't supported yet");
            return;
        }
        let Some(dest) = self.drop_target_path(row) else {
            return;
        };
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

    fn body_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((ix, start)) = self.file_ops.drag.press else {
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
        self.file_ops.drag.press = None;
        self.start_file_drag(ix, window, cx);
    }

    fn start_file_drag(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(self.location, TabLocation::Local(_)) {
            return;
        }
        let Some(entry) = self.entry(ix) else {
            return;
        };
        if self
            .file_ops
            .rename
            .as_ref()
            .is_some_and(|_| self.rename_field(ix, cx).is_some())
        {
            return; // A row being renamed can't be dragged.
        }
        let paths: Vec<PathBuf> = if self.selection.is_selected(ix) {
            self.selected_entries()
                .iter()
                .map(|e| e.path.clone())
                .collect()
        } else {
            vec![entry.path.clone()]
        };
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

    /// Hook an item's name cell: it starts drags and, for folders, takes
    /// drops (highlighted while a drag is over it).
    pub(super) fn file_drag_name_cell(&self, ix: usize, cell: Div, cx: &mut Context<Self>) -> Div {
        let cell = crate::remote::drag::name_cell(self, ix, cell, cx);
        let cell = cell.on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, event: &gpui::MouseDownEvent, _, _| {
                this.file_ops.drag.press = Some((ix, event.position));
            }),
        );
        let is_folder = self.entry(ix).is_some_and(|e| e.is_navigable_dir());
        if !is_folder || self.location.local_path().is_none() {
            return cell;
        }
        let highlight = self.drop_row(cx) == Some(DropRow::Item(ix));
        let theme = cx.theme();
        cell.when(highlight, |d| d.bg(theme.row_selected).rounded(px(4.)))
            .on_drag_move::<ExternalPaths>(cx.listener(move |this, event, _, cx| {
                this.row_drag_move(DropRow::Item(ix), event, cx)
            }))
            .on_drop::<ExternalPaths>(cx.listener(move |this, paths, window, cx| {
                this.drop_paths(Some(DropRow::Item(ix)), paths, window, cx)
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

    /// Hook the pane body: drags start here once the pointer moved far
    /// enough, and drops anywhere else land in the pane's folder (the
    /// whole body is tinted while a drag is over it).
    pub(super) fn file_drop_body(
        &self,
        body: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let body = crate::remote::drag::body(self, body, cx);
        let tinted = cx.has_active_drag()
            && self.file_ops.drag.over_body
            && self.file_ops.drag.over_row.is_none()
            && self.location.local_path().is_some();
        let tint = cx.theme().accent.opacity(0.13);
        body.when(tinted, |d| d.bg(tint))
            .on_mouse_move(cx.listener(Self::body_mouse_move))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.file_ops.drag.press = None),
            )
            .on_drag_move::<ExternalPaths>(cx.listener(Self::body_drag_move))
            .on_drop::<ExternalPaths>(
                cx.listener(|this, paths, window, cx| this.drop_paths(None, paths, window, cx)),
            )
    }
}
