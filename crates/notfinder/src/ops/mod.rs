//! File operations in the app (spec 20): background jobs with the
//! progress panel, the window-wide undo/redo journal, the pending cut,
//! and the glue between `nf_core::ops` and the UI.
//!
//! * `jobs.rs` — running work in the background as a job; the panel.
//! * `clipboard.rs` — Copy / Cut / the "✂ N items to move" pill.
//! * `history.rs` — Undo / Redo.
//! * `picture.rs` — the picture that other apps get of a copied document.
//! * `open.rs` — opening items in their app, and aliases of folders.
//! * `on_request.rs` — pasted files that another app fills only on request.
//! * `messages.rs` — labels and notices (pure, tested).
//! * `sounds.rs` — Finder's sounds for finished operations.
//!
//! The commands themselves are handled in `workspace/file_ops.rs`, which
//! knows the panes; this module holds the state they share.

mod clipboard;
pub mod history;
pub mod jobs;
pub mod messages;
pub mod on_request;
pub mod open;
mod picture;
pub mod sounds;

use gpui::{App, AppContext, Entity, Global, Task};
use nf_core::ops::Journal;

pub use clipboard::CutState;
pub use jobs::{jobs_panel, run_job};
pub use on_request::Contents;

/// The shared file-operation state of the app.
#[derive(Default)]
pub struct Ops {
    pub journal: Journal,
    jobs: Vec<jobs::Job>,
    next_job: u64,
    cut: Option<CutState>,
    /// The pasteboard's change count after our own last Copy or Cut.
    own_change: Option<isize>,
    cut_watch: Option<Task<()>>,
    /// Makes the picture of the document that was copied last.
    picture: Option<Task<()>>,
    ticker: Option<Task<()>>,
    panel: Option<Entity<jobs::JobsPanel>>,
}

struct OpsGlobal(Entity<Ops>);

impl Global for OpsGlobal {}

/// The shared state, created on first use.
pub fn ops(cx: &mut App) -> Entity<Ops> {
    if let Some(global) = cx.try_global::<OpsGlobal>() {
        return global.0.clone();
    }
    let entity = cx.new(|_| Ops::default());
    cx.set_global(OpsGlobal(entity.clone()));
    entity
}

/// The window's native content view (for drags and the share picker).
pub fn ns_view(window: &gpui::Window) -> Option<*mut std::ffi::c_void> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::AppKit(handle) => Some(handle.ns_view.as_ptr()),
        _ => None,
    }
}

/// The Trash for `nf_core::ops`: NSFileManager's trash, which also says
/// where each item landed (for undo).
pub struct SystemTrash;

impl nf_core::ops::Trash for SystemTrash {
    fn trash(&self, path: &std::path::Path) -> std::io::Result<Option<std::path::PathBuf>> {
        nf_macos::files::trash_item(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scripts::testdir::TestDir;
    use nf_core::ops::undo::{reverse, Reversal};
    use nf_core::ops::{CancelToken, Progress, Record, Step, Trash};
    use std::path::Path;

    fn step(record: &Record) -> Reversal {
        reverse(
            record,
            &SystemTrash,
            &Progress::default(),
            &CancelToken::default(),
        )
    }

    /// Trash `item`, undo, list its folder as every pane does, redo. Uses
    /// the real Trash, since only macOS's own has the effect, and takes
    /// the item out again.
    fn redo_after_a_listing(item: &Path) {
        let mut trashed = Record::new("Move to Trash of 1 item");
        trashed.steps.push(Step::Trashed {
            original: item.to_path_buf(),
            in_trash: SystemTrash.trash(item).unwrap(),
        });
        let undone = step(&trashed);
        assert_eq!(undone.done, 1, "{:?}", undone.failures);
        nf_core::listing::list_dir(item.parent().unwrap()).unwrap();
        let redone = step(&undone.inverse);
        assert_eq!((redone.done, redone.changed), (1, 0));
        assert!(!item.exists());
        assert_eq!(step(&redone.inverse).done, 1);
        assert!(item.exists());
    }

    #[test]
    fn move_to_trash_can_be_redone_after_the_folder_was_listed() {
        let dir = TestDir::new("redo-trash");
        let file = dir.path().join("nf-redo-trash-test.txt");
        std::fs::write(&file, "x").unwrap();
        redo_after_a_listing(&file);
        let folder = dir.path().join("nf-redo-trash-test");
        std::fs::create_dir(&folder).unwrap();
        std::fs::write(folder.join("inside.txt"), "x").unwrap();
        redo_after_a_listing(&folder);
    }
}
