//! Files dragged across the sidebar (spec 15 "The sidebar"): tells the
//! folder rows (`tree/files.rs`) about every move and knows where the
//! pointer is, so that the sidebar scrolls along near its edges
//! (`sections.rs`).

use gpui::{App, Context, DragMoveEvent, ExternalPaths, Pixels, Point};

use super::Sidebar;

impl Sidebar {
    /// Files moved, anywhere in the window.
    pub(super) fn files_moved(
        &mut self,
        event: &DragMoveEvent<ExternalPaths>,
        cx: &mut Context<Self>,
    ) {
        let at = event.event.position;
        if !event.bounds.contains(&at) {
            return self.files_left(cx);
        }
        self.files_at = Some(at);
        let paths = event.drag(cx).paths().to_vec();
        self.tree.update(cx, |t, _| t.files_moved(paths));
    }

    /// They are somewhere else now, or were dropped.
    pub(super) fn files_left(&mut self, cx: &mut Context<Self>) {
        if self.files_at.take().is_some() {
            self.tree.update(cx, |t, _| t.files_left());
            cx.notify();
        }
    }

    /// Where the pointer is while it drags something the sidebar scrolls
    /// along for: files, or one of its sections.
    pub(super) fn dragging_at(&self, cx: &App) -> Option<Point<Pixels>> {
        let files = self.files_at.filter(|_| cx.has_active_drag());
        self.reorder.dragging_at().or(files)
    }

    /// Developer tool (`app/smoke.rs`): the folder files would go to, or "-".
    pub fn drop_highlight(&self, cx: &App) -> String {
        let folder = self.tree.read(cx).file_target();
        let folder = folder.filter(|_| cx.has_active_drag());
        folder.map_or("-".into(), |f| f.display().to_string())
    }
}
