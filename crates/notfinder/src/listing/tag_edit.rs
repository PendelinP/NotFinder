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
use super::list_view::{row_height, text_cell};
use super::{Listing, ViewMode};
use crate::actions::file_ops::{Command, FileCommand, TagPlace};
use crate::dialogs::tag_picker::edit_tags_button;
use crate::theme::Colors;

/// The group of a List view row: its button shows while the pointer is in
/// it.
pub(super) const ROW_GROUP: &str = "listing-row";

/// The tags being edited in the picker. The files change when it closes;
/// until then the listing and the inspector show the ticks on their own.
pub struct TagEdit {
    paths: HashSet<PathBuf>,
    /// What the ticks change so far.
    pub change: Option<TagChange>,
}

impl TagEdit {
    pub fn new(paths: &[PathBuf]) -> Self {
        TagEdit {
            paths: paths.iter().cloned().collect(),
            change: None,
        }
    }

    /// What the ticks make of `tags`, the ones of the item at `path`. `None`
    /// if they leave them alone.
    pub fn applied(&self, path: &Path, tags: &[Tag]) -> Option<Vec<Tag>> {
        let change = self.change.as_ref()?;
        self.paths.contains(path).then(|| change.apply(tags))
    }

    /// Give `entries` the tags they will have.
    pub(super) fn apply_to(&self, entries: &mut Arc<Vec<Entry>>) {
        if !entries.iter().any(|e| self.paths.contains(&e.path)) {
            return; // Don't copy a listing for nothing.
        }
        for entry in Arc::make_mut(entries) {
            if let Some(tags) = self.applied(&entry.path, &entry.tags) {
                entry.tags = tags;
            }
        }
    }
}

/// The open picker, as the listing sees it.
pub struct OpenPicker {
    /// The item whose cell it is at; `None` if it is elsewhere.
    at: Option<PathBuf>,
    edit: TagEdit,
}

impl Listing {
    /// The picker opens for `paths`, at the cell of `at` if it is here.
    pub fn start_tag_edit(
        &mut self,
        at: Option<PathBuf>,
        paths: &[PathBuf],
        cx: &mut Context<Self>,
    ) {
        let edit = TagEdit::new(paths);
        self.file_ops.tag_edit = Some(OpenPicker { at, edit });
        cx.notify();
    }

    /// Show the items as they will be after `change`.
    pub fn preview_tags(&mut self, change: Option<TagChange>, cx: &mut Context<Self>) {
        if let Some(open) = self.file_ops.tag_edit.as_mut() {
            open.edit.change = change;
            cx.notify();
        }
    }

    /// The picker closed. What it changes stays on screen while the files
    /// are written; the listing is read again after that.
    pub fn end_tag_edit(&mut self, change: Option<&TagChange>, cx: &mut Context<Self>) {
        let Some(OpenPicker { mut edit, .. }) = self.file_ops.tag_edit.take() else {
            return;
        };
        if change.is_some() {
            edit.change = change.cloned();
            edit.apply_to(&mut self.entries);
            if let Some(folder) = self.folder.as_mut() {
                if let Some(tags) = edit.applied(&folder.path, &folder.tags) {
                    folder.tags = tags;
                }
            }
            for column in &mut self.views.columns.list {
                column.apply_tag_edit(&edit);
            }
        }
        cx.notify();
    }

    /// `entry` with the tags the open picker gives it.
    pub(super) fn with_edited_tags(&self, entry: &Entry) -> Option<Entry> {
        let open = self.file_ops.tag_edit.as_ref()?;
        let tags = open.edit.applied(&entry.path, &entry.tags)?;
        Some(Entry {
            tags,
            ..entry.clone()
        })
    }

    /// The different tags of the listed items. Spotlight doesn't know those
    /// on a volume it doesn't index.
    pub fn tags_in_listing(&self) -> Vec<Tag> {
        let mut seen = HashSet::new();
        let tags = self.entries_in_every_column().flat_map(|e| &e.tags);
        tags.filter(|t| seen.insert(name_key(&t.name)))
            .cloned()
            .collect()
    }

    /// The tags each of `paths` is listed with; none for one that isn't
    /// listed.
    pub fn listed_tags(&self, paths: &[PathBuf]) -> Vec<Vec<Tag>> {
        let listed: HashMap<&Path, &Entry> = self
            .entries_in_every_column()
            .map(|e| (e.path.as_path(), e))
            .collect();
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
                let grid = self.icon_grid();
                let (left, top) = grid.cell_origin(item.ix, self.icon_columns());
                let cell = size(px(grid.cell_width()), px(grid.cell_height()));
                (left, top, cell)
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
        let at = self.file_ops.tag_edit.as_ref().and_then(|p| p.at.as_ref());
        let open = at.is_some() && self.entry(ix).map(|e| &e.path) == at;
        let button = edit_tags_button(("edit-tags", ix), theme)
            .right(px(4.))
            .when(!open, |d| {
                d.invisible().group_hover(ROW_GROUP, |s| s.visible())
            })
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
                command: Command::EditTags(TagPlace::Item(at)),
                targets,
                anchor: None,
            }),
            cx,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, tags: &[Tag]) -> Entry {
        let mut entry = Entry::synthetic(name, false);
        entry.tags = tags.to_vec();
        entry
    }

    #[test]
    fn ticks_show_on_the_edited_items_only() {
        let (red, later) = (Tag::new("Red", 6), Tag::new("Later", 0));
        let mut edit = TagEdit::new(&["/a".into()]);
        let a = Path::new("/a");
        assert_eq!(edit.applied(a, &[]), None);
        edit.change = TagChange::edit(vec![red.clone()], vec!["later".into()]);
        let tags = std::slice::from_ref(&later);
        assert_eq!(edit.applied(a, tags), Some(vec![red.clone()]));
        assert_eq!(edit.applied(Path::new("/b"), tags), None);

        let mut entries = Arc::new(vec![entry("a", tags), entry("b", tags)]);
        edit.apply_to(&mut entries);
        assert_eq!(entries[0].tags, [red]);
        assert_eq!(entries[1].tags, tags);
        // Nothing to change: the list others hold as well isn't copied.
        let (mut others, before) = (entries.clone(), entries);
        TagEdit::new(&["/c".into()]).apply_to(&mut others);
        assert!(Arc::ptr_eq(&others, &before));
    }
}
