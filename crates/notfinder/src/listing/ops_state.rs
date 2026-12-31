//! What a listing keeps for file operations: the inline rename, the drag
//! state, the row a context menu was opened on, and items to select once
//! they are listed (after a paste, rename or new folder; spec 40 F09).
//!
//! The listing owns one [`FileOpsState`] (`Listing::file_ops`); the load
//! code calls [`Listing::apply_pending_file_ops`] after every install.

use gpui::Context;

use super::Listing;

#[derive(Default)]
pub struct FileOpsState {
    pub(super) rename: Option<super::rename::RenameState>,
    pub(super) drag: super::drag_drop::DragState,
    /// Display index of the row whose context menu is open.
    pub(super) menu_target: Option<usize>,
    /// The tag picker is open for items of this listing.
    pub(super) tag_edit: Option<super::tag_edit::OpenPicker>,
    /// Names to select once they are listed.
    pending_select: Option<Vec<String>>,
    /// A new item to rename once it is listed.
    pending_rename: Option<String>,
    /// A new item in a further Column view column to rename once that
    /// column lists it.
    pub(super) pending_column_rename: Option<std::path::PathBuf>,
}

impl Listing {
    fn display_index(&self, name: &str) -> Option<usize> {
        self.order
            .iter()
            .position(|&i| self.entries[i as usize].name == name)
    }

    /// Select `names` and scroll to the first one; names that aren't
    /// listed yet are selected as soon as a listing contains them.
    pub fn select_names(&mut self, names: Vec<String>, cx: &mut Context<Self>) {
        if names.is_empty() {
            return;
        }
        self.file_ops.pending_select = Some(names);
        self.apply_pending_file_ops(cx);
    }

    /// Select the new item at `path` once it is listed, wherever this
    /// listing shows its folder: the listing's own folder or, in Column
    /// view, a further column. False when it shows that folder nowhere.
    pub fn select_path_when_listed(
        &mut self,
        path: &std::path::Path,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(folder) = path.parent() else {
            return false;
        };
        let name = nf_core::entry::display_name(path);
        if self.location.local_path() == Some(folder) {
            self.select_names(vec![name], cx);
            return true;
        }
        self.view_mode == super::ViewMode::Columns && self.select_in_column(folder, name, cx)
    }

    /// The folder was read again: names that still aren't in the list are
    /// hidden, or a filter leaves them out. They must not be selected later,
    /// when the user has something else selected. `inside`: its subfolders
    /// were read, too.
    pub(super) fn stop_waiting_for_items(&mut self, inside: bool) {
        let waiting = self.file_ops.pending_select.take();
        let waiting = waiting.filter(|names| !inside && names.iter().any(|n| n.contains('/')));
        if waiting.is_none() {
            self.file_ops.pending_rename = None;
        }
        self.file_ops.pending_select = waiting;
        if inside {
            self.pending_reveal = None;
        }
    }

    /// Start renaming `name` as soon as it is listed (New Folder / File).
    pub fn rename_when_listed(&mut self, name: String, cx: &mut Context<Self>) {
        self.file_ops.pending_select = Some(vec![name.clone()]);
        self.file_ops.pending_rename = Some(name);
        self.apply_pending_file_ops(cx);
    }

    /// Start renaming the new item at `path` as soon as it is listed: in
    /// this listing's folder, or in Column view in the column that lists
    /// its folder (New Folder / File in the focused column).
    pub fn rename_path_when_listed(&mut self, path: std::path::PathBuf, cx: &mut Context<Self>) {
        let name = nf_core::entry::display_name(&path);
        let Some(folder) = path.parent().map(std::path::Path::to_path_buf) else {
            return;
        };
        if self.location.local_path() == Some(folder.as_path()) {
            self.rename_when_listed(name, cx);
            return;
        }
        self.file_ops.pending_column_rename = Some(path);
        self.select_in_column(&folder, name, cx);
        self.apply_pending_column_rename(cx);
    }

    /// Called after a further column is installed: start the pending
    /// rename once its item is there.
    pub(super) fn apply_pending_column_rename(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.file_ops.pending_column_rename.clone() else {
            return;
        };
        if self.find_item(&path).is_some() {
            self.file_ops.pending_column_rename = None;
            self.start_rename_path(&path, cx);
        }
    }

    /// Called after each listing is installed.
    pub(super) fn apply_pending_file_ops(&mut self, cx: &mut Context<Self>) {
        let Some(names) = self.file_ops.pending_select.take() else {
            return;
        };
        let found: Vec<usize> = names
            .iter()
            .filter_map(|name| self.display_index(name))
            .collect();
        let complete = found.len() == names.len();
        if (!complete && self.loader.is_loading()) || found.is_empty() {
            // Not listed yet: wait for the next listing (a refresh is on
            // its way after every operation).
            self.file_ops.pending_select = Some(names);
            return;
        }
        if !complete {
            // Keep waiting for the rest, but show what is there.
            self.file_ops.pending_select = Some(names);
        }
        let mut sorted = found.clone();
        sorted.sort_unstable();
        self.selection.click(sorted[0]);
        for &ix in &sorted[1..] {
            self.selection.toggle(ix);
        }
        self.scroll_to(sorted[0], cx);
        if complete {
            if let Some(name) = self.file_ops.pending_rename.take() {
                self.start_rename_named(&name, cx);
            }
        }
        self.selection_changed(cx);
    }

    /// Highlight the row a context menu was opened on (or none).
    pub fn set_menu_target(&mut self, ix: Option<usize>, cx: &mut Context<Self>) {
        if self.file_ops.menu_target != ix {
            self.file_ops.menu_target = ix;
            cx.notify();
        }
    }

    pub fn is_menu_target(&self, ix: usize) -> bool {
        self.file_ops.menu_target == Some(ix)
    }

    /// Clear the selection (after Move to Trash, or when Find Files' Look for
    /// changes).
    pub fn clear_selection_for_ops(&mut self, cx: &mut Context<Self>) {
        self.selection.reset();
        self.selection_changed(cx);
    }

    /// Names of every item in the folder (for rename validation).
    pub fn all_names(&self) -> Vec<String> {
        self.entries.iter().map(|e| e.name.clone()).collect()
    }
}
