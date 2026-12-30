//! Folder trees in the sidebar: the Explorer-style tree (spec 40 F01) and
//! the waterfall tree (spec 13). Both share one [`Tree`]: a cache of
//! subfolder lists read off the main thread, the expanded folders of each
//! section (`expansion.rs`), and the live refresh (about once a second the
//! cached folders' modification times are checked off-thread; a changed
//! folder is re-read, a vanished one is forgotten everywhere).
//!
//! `rows.rs` draws tree rows for any section, `files.rs` lets them take
//! dragged files.

mod expansion;
mod files;
mod rows;

use std::cell::Cell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use gpui::{Bounds, Context, Pixels, Task};
use nf_core::subfolders::Subfolder;

use expansion::Expansion;
use files::FileDrag;

use super::motion::{Fold, Motions};
pub use files::lit_up;
pub use rows::{rows, RowAction, RowSpec};

/// The section key of This Mac, whose rows reveal the open folder.
pub const THIS_MAC: &str = "this-mac";
/// The waterfall tree's section key.
pub const WATERFALL: &str = "waterfall";

const POLL: Duration = Duration::from_secs(1);
/// Lists not drawn for this long (and not expanded) are dropped.
const UNUSED: Duration = Duration::from_secs(60);

enum Node {
    Loading,
    Ready {
        list: Arc<Vec<Subfolder>>,
        mtime: Option<SystemTime>,
        used: Instant,
    },
}

pub struct Tree {
    nodes: HashMap<PathBuf, Node>,
    expansion: Expansion,
    /// What the user's clicks open and close (`motion.rs`).
    motions: Motions,
    /// Files dragged over the rows.
    files: FileDrag,
    /// Where This Mac's current-folder row was drawn last (for scrolling it
    /// into view after a reveal).
    pub(super) current_row_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    polling: bool,
    _poll: Task<()>,
}

impl Tree {
    pub fn new(motions: Motions, cx: &mut Context<Self>) -> Self {
        let poll = cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(POLL).await;
            let Ok(check) = this.update(cx, |this, _| this.refresh_candidates()) else {
                break;
            };
            let Some(check) = check else { continue };
            let changes = cx
                .background_executor()
                .spawn(async move {
                    check
                        .into_iter()
                        .filter_map(|(path, old)| {
                            let new = nf_core::subfolders::folder_mtime(&path);
                            (new != old).then_some((path, new.is_some()))
                        })
                        .collect::<Vec<_>>()
                })
                .await;
            if this
                .update(cx, |this, cx| this.apply_refresh(changes, cx))
                .is_err()
            {
                break;
            }
        });
        Tree {
            nodes: HashMap::new(),
            expansion: Expansion::default(),
            motions,
            files: FileDrag::default(),
            current_row_bounds: Rc::default(),
            polling: false,
            _poll: poll,
        }
    }

    /// The subfolders of `path` once read; starts reading them if needed.
    /// `None` while loading (the row shows the spacer meanwhile).
    pub fn children(&mut self, path: &Path, cx: &mut Context<Self>) -> Option<Arc<Vec<Subfolder>>> {
        match self.nodes.get_mut(path) {
            Some(Node::Ready { list, used, .. }) => {
                *used = Instant::now();
                Some(list.clone())
            }
            Some(Node::Loading) => None,
            None => {
                self.load(path.to_path_buf(), cx);
                None
            }
        }
    }

    /// Read `path`'s subfolders. A list being refreshed stays visible until
    /// the new one arrives (no flicker).
    fn load(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if !matches!(self.nodes.get(&path), Some(Node::Ready { .. })) {
            self.nodes.insert(path.clone(), Node::Loading);
        }
        let read_path = path.clone();
        let read = cx.background_executor().spawn(async move {
            let mtime = nf_core::subfolders::folder_mtime(&read_path);
            (nf_core::subfolders::list_subfolders(&read_path), mtime)
        });
        cx.spawn(async move |this, cx| {
            let (result, mtime) = read.await;
            this.update(cx, |this, cx| {
                match result {
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => this.forget(&path),
                    // Unreadable folders get no triangle.
                    result => {
                        let list = Arc::new(result.unwrap_or_default());
                        let used = Instant::now();
                        this.nodes.insert(path, Node::Ready { list, mtime, used });
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    pub fn is_expanded(&self, section: &str, path: &Path) -> bool {
        self.expansion.is_expanded(section, path)
    }

    pub fn toggle(&mut self, section: &str, path: &Path, cx: &mut Context<Self>) {
        self.expansion.toggle(section, path);
        self.move_to_new_state(section, path);
        cx.notify();
    }

    fn move_to_new_state(&self, section: &str, path: &Path) {
        let open = self.is_expanded(section, path);
        self.motions.start(Fold::folder(section, path), open);
    }

    /// Expand `paths` in `section` (revealing the open folder). They are
    /// open at once: the sidebar scrolls to the row, so it has to be in its
    /// place.
    pub fn expand(&mut self, section: &str, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        for path in &paths {
            self.motions.stop(&Fold::folder(section, path));
        }
        if self.expansion.expand(section, paths) {
            cx.notify();
        }
    }

    /// Remember the row a single click hit.
    pub fn record_click(&mut self, section: &str, path: &Path) {
        self.expansion.record_click(section, path, Instant::now());
    }

    /// The second click of a double-click: toggle the row the *first* click
    /// hit, even if opening the folder moved the rows (spec 40 F01).
    pub fn toggle_last_clicked(&mut self, cx: &mut Context<Self>) {
        if let Some((section, path)) = self.expansion.toggle_last_clicked(Instant::now()) {
            self.move_to_new_state(&section, &path);
            cx.notify();
        }
    }

    /// Forget a folder that is gone: its list and its expanded state in
    /// every section.
    fn forget(&mut self, path: &Path) {
        self.nodes.retain(|p, _| !p.starts_with(path));
        self.expansion.forget(path);
    }

    /// Drop everything under a volume that is being ejected.
    pub fn forget_under(&mut self, root: &Path, cx: &mut Context<Self>) {
        self.forget(root);
        cx.notify();
    }

    /// Folders to re-check, unless a check is still running. Lists not
    /// drawn for a while and not expanded are dropped first.
    fn refresh_candidates(&mut self) -> Option<Vec<(PathBuf, Option<SystemTime>)>> {
        if self.polling {
            return None;
        }
        let expanded = self.expansion.all();
        let now = Instant::now();
        self.nodes.retain(|path, node| match node {
            Node::Ready { used, .. } => {
                now.duration_since(*used) < UNUSED || expanded.contains(path)
            }
            Node::Loading => true,
        });
        let check: Vec<_> = self
            .nodes
            .iter()
            .filter_map(|(path, node)| match node {
                Node::Ready { mtime, .. } => Some((path.clone(), *mtime)),
                Node::Loading => None,
            })
            .collect();
        self.polling = !check.is_empty();
        Some(check).filter(|c| !c.is_empty())
    }

    fn apply_refresh(&mut self, changes: Vec<(PathBuf, bool)>, cx: &mut Context<Self>) {
        self.polling = false;
        if changes.is_empty() {
            return;
        }
        for (path, exists) in changes {
            if exists {
                self.load(path, cx);
            } else {
                self.forget(&path);
            }
        }
        cx.notify();
    }
}
