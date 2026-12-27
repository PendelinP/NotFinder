//! Editing Finder tags in the List view's Tags column (spec 40 F38): the
//! cell's button, and what the listing shows while the tag picker
//! (`dialogs/tag_picker`) is open. The picker belongs to the workspace
//! (`workspace/file_ops_tags.rs`), which tells the listing what the ticks
//! change; the files are written when the picker closes.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::{
    div, point, prelude::*, px, size, App, Bounds, Context, Div, MouseButton, Pixels, SharedString,
    Window,
};
use nf_core::tags::{name_key, Tag, TagChange};
use nf_core::Entry;
use nf_i18n::{tf, tr};

use super::columns::{Column, Fitted};
use super::icon_view::{CELL_HEIGHT, CELL_WIDTH, GRID_PADDING};
use super::list_view::{row_height, text_cell};
use super::{Listing, ViewMode};
use crate::actions::file_ops::{Command, FileCommand};
use crate::theme::Colors;
use crate::ui::glyphs::{glyph, Glyph};

/// The group of a List view row: its button shows while the pointer is in
/// it.
pub(super) const ROW_GROUP: &str = "listing-row";

/// The tags being edited in the picker.
pub struct TagEdit {
    /// The item whose cell the picker is at.
    at: PathBuf,
    paths: HashSet<PathBuf>,
    /// What the ticks change so far.
    change: Option<TagChange>,
}

impl Listing {
    /// The picker opens for `paths`, at the cell of `at`.
    pub fn start_tag_edit(&mut self, at: PathBuf, paths: &[PathBuf], cx: &mut Context<Self>) {
        self.file_ops.tag_edit = Some(TagEdit {
            at,
            paths: paths.iter().cloned().collect(),
            change: None,
        });
        cx.notify();
    }

    /// Show the items as they will be after `change`.
    pub fn preview_tags(&mut self, change: Option<TagChange>, cx: &mut Context<Self>) {
        if let Some(edit) = self.file_ops.tag_edit.as_mut() {
            edit.change = change;
            cx.notify();
        }
    }

    /// The picker closed. What it changes stays on screen while the files
    /// are written; the listing is read again after that.
    pub fn end_tag_edit(&mut self, change: Option<&TagChange>, cx: &mut Context<Self>) {
        let Some(edit) = self.file_ops.tag_edit.take() else {
            return;
        };
        if let Some(change) = change {
            for entry in Arc::make_mut(&mut self.entries) {
                if edit.paths.contains(&entry.path) {
                    entry.tags = change.apply(&entry.tags);
                }
            }
        }
        cx.notify();
    }

    /// `entry` with the tags the open picker gives it.
    pub(super) fn with_edited_tags(&self, entry: &Entry) -> Option<Entry> {
        let edit = self.file_ops.tag_edit.as_ref()?;
        let change = edit.change.as_ref()?;
        edit.paths.contains(&entry.path).then(|| Entry {
            tags: change.apply(&entry.tags),
            ..entry.clone()
        })
    }

    /// The different tags of the listed items. Spotlight doesn't know those
    /// on a volume it doesn't index.
    pub fn tags_in_listing(&self) -> Vec<Tag> {
        let mut seen = HashSet::new();
        let tags = self.entries.iter().flat_map(|e| &e.tags);
        tags.filter(|t| seen.insert(name_key(&t.name)))
            .cloned()
            .collect()
    }

    /// The tags each of `paths` is listed with; none for one that isn't
    /// listed.
    pub fn listed_tags(&self, paths: &[PathBuf]) -> Vec<Vec<Tag>> {
        let listed: HashMap<&Path, &Entry> =
            self.entries.iter().map(|e| (e.path.as_path(), e)).collect();
        paths
            .iter()
            .map(|path| {
                listed
                    .get(path.as_path())
                    .map_or_else(Vec::new, |e| e.tags.clone())
            })
            .collect()
    }

    /// Scroll to the item the picker opens at, if it is out of sight.
    pub fn show_for_tag_edit(&mut self, path: &Path, cx: &mut Context<Self>) {
        if let Some(item) = self.find_item(path).filter(|item| item.col == 0) {
            self.scroll_to(item.ix, cx);
            cx.notify();
        }
    }

    /// Where the picker for the item at `path` opens, in window
    /// coordinates: its Tags cell, else its Name cell or its icon. `None`
    /// in the views that don't tell.
    pub fn tag_edit_bounds(&mut self, path: &Path, cx: &App) -> Option<Bounds<Pixels>> {
        let item = self.find_item(path).filter(|item| item.col == 0)?;
        let row = self.display_row(item.ix, cx) as f32;
        let (left, top, cell) = match self.view_mode {
            ViewMode::List => {
                let fitted = self.fitted_columns(cx);
                let tags = fitted.columns().iter().position(|c| *c == Column::Tags);
                let (left, width) = match tags {
                    Some(index) => (fitted.edge(index), fitted.width(Column::Tags)),
                    None => (fitted.name_span().start, fitted.name),
                };
                let height = f32::from(row_height(cx));
                (left, row * height, size(px(width), px(height)))
            }
            ViewMode::Icons => {
                let column = (item.ix % self.icon_columns()) as f32;
                (
                    GRID_PADDING + column * CELL_WIDTH,
                    row * CELL_HEIGHT,
                    size(px(CELL_WIDTH), px(CELL_HEIGHT)),
                )
            }
            ViewMode::Columns | ViewMode::Gallery => return None,
        };
        let (list, offset) = self.list_geometry();
        let origin = list.origin + offset + point(px(left), px(top));
        // Scrolling there may still be on its way.
        let last = (list.bottom() - cell.height).max(list.top());
        let y = origin.y.max(list.top()).min(last);
        Some(Bounds::new(point(origin.x, y), cell))
    }

    /// The Tags cell of the item at display index `ix`, with the button
    /// that opens the picker while the pointer is in the row.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn tags_cell(
        &self,
        ix: usize,
        text: SharedString,
        color: gpui::Hsla,
        fitted: &Fitted,
        theme: &Colors,
        cx: &mut Context<Self>,
    ) -> Div {
        let cell = text_cell(Column::Tags, fitted, text, cx).text_color(color);
        if !self.shows_local_items() || self.is_trash() {
            return cell;
        }
        let edited = self.file_ops.tag_edit.as_ref();
        let open = self
            .entry(ix)
            .zip(edited)
            .is_some_and(|(entry, edit)| entry.path == edit.at);
        let button = div()
            .id(("edit-tags", ix))
            .absolute()
            .right(px(4.))
            .w(px(20.))
            .h(px(18.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(4.))
            .bg(theme.surface)
            .border_1()
            .border_color(theme.border_strong)
            .when(!open, |d| {
                d.invisible().group_hover(ROW_GROUP, |s| s.visible())
            })
            .cursor_pointer()
            .hover({
                let hover = theme.border_strong;
                move |s| s.bg(hover)
            })
            .child(glyph(Glyph::ChevronDown, 12., theme.text_muted))
            .tooltip(|window, cx| {
                let key = crate::keymap::display_binding("file.edit_tags", cx);
                let text = match key {
                    Some(key) => tf!("Edit tags  {key}"),
                    None => tr("Edit tags").to_string(),
                };
                crate::ui::tooltip(text)(window, cx)
            })
            // Neither a marquee nor a click on the row (which opens a folder).
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                this.edit_tags_at(ix, window, cx)
            }));
        // Some themes select rows in (nearly) the accent colour, with their own
        // text colour: the ring takes that one there.
        let selected = self.selection.is_selected(ix);
        let on_selection = selected.then_some(theme.row_selected_text).flatten();
        let ring = div()
            .absolute()
            .inset_0()
            .rounded(px(4.))
            .border_1()
            .border_color(on_selection.unwrap_or(theme.accent));
        cell.relative()
            .h_full()
            .flex()
            .items_center()
            .children(open.then_some(ring))
            .child(button)
    }

    /// The button in the row at `ix`: for the whole selection if the row is
    /// part of it, else for that item, as with the context menu.
    fn edit_tags_at(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(at) = self.entry(ix).map(|e| e.path.clone()) else {
            return;
        };
        let targets = if self.selection.is_selected(ix) {
            self.selected_entries()
                .iter()
                .map(|e| e.path.clone())
                .collect()
        } else {
            vec![at.clone()]
        };
        // The press didn't reach the listing. Its focus also brings the
        // command to the workspace.
        window.focus(&self.focus_handle);
        window.dispatch_action(
            Box::new(FileCommand {
                command: Command::EditTags { at },
                targets,
                anchor: None,
            }),
            cx,
        );
    }
}
