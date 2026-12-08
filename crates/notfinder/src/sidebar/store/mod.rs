//! The sidebar's own data: bookmarks, groups and recent folders. One
//! global ([`SidebarStore`]), loaded at startup, changed only through the
//! `update_*` functions, which save the file in the background and redraw
//! the windows.
//!
//! Whether a bookmark or group member is a folder is learned in the
//! background and refreshed every 3 s ([`is_folder`]), so drawing never
//! touches the disk (spec 13 "Sidebar item rows").

mod bookmarks;
mod groups;
mod recents;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use gpui::{App, Global, Task};
use serde::Serialize;

pub use bookmarks::Bookmarks;
pub use groups::Groups;
pub use recents::Recents;

const KIND_REFRESH: Duration = Duration::from_secs(3);

pub struct SidebarStore {
    pub bookmarks: Bookmarks,
    pub groups: Groups,
    pub recents: Recents,
    /// Folder (`true`) or file (`false`) for bookmarks and group members.
    kinds: HashMap<PathBuf, bool>,
    _refresh: Option<Task<()>>,
}

impl Global for SidebarStore {}

fn bookmarks_file() -> PathBuf {
    crate::paths::support_dir().join("bookmarks.json")
}

fn groups_file() -> PathBuf {
    crate::paths::support_dir().join("groups.json")
}

fn recents_file() -> PathBuf {
    crate::paths::support_dir().join("recents.json")
}

/// Load the store once (the first sidebar does this).
pub fn ensure_init(cx: &mut App) {
    if cx.has_global::<SidebarStore>() {
        return;
    }
    use crate::paths::read_json;
    cx.set_global(SidebarStore {
        bookmarks: read_json(&bookmarks_file()).unwrap_or_default(),
        groups: read_json(&groups_file()).unwrap_or_default(),
        recents: read_json(&recents_file()).unwrap_or_default(),
        kinds: HashMap::new(),
        _refresh: None,
    });
    prune_missing(cx);
    let refresh = cx.spawn(async move |cx| loop {
        let Ok(paths) = cx.update(|cx| tracked_paths(store(cx))) else {
            break;
        };
        let kinds = cx
            .background_executor()
            .spawn(async move {
                paths
                    .into_iter()
                    .filter_map(|p| {
                        let is_dir = std::fs::metadata(&p).ok()?.is_dir();
                        Some((p, is_dir))
                    })
                    .collect::<HashMap<_, _>>()
            })
            .await;
        let alive = cx.update(|cx| {
            if store(cx).kinds != kinds {
                cx.global_mut::<SidebarStore>().kinds = kinds;
                cx.refresh_windows();
            }
        });
        if alive.is_err() {
            break;
        }
        cx.background_executor().timer(KIND_REFRESH).await;
    });
    cx.global_mut::<SidebarStore>()._refresh = Some(refresh);
}

fn tracked_paths(store: &SidebarStore) -> Vec<PathBuf> {
    let mut paths: Vec<PathBuf> = store.bookmarks.paths.clone();
    paths.extend(store.groups.all_members().cloned());
    paths.sort();
    paths.dedup();
    paths
}

/// Bookmarks and recents whose paths are gone are dropped at startup
/// (group members stay, spec 13).
fn prune_missing(cx: &mut App) {
    let marks = store(cx).bookmarks.paths.clone();
    let recents = store(cx).recents.folders.clone();
    let check = cx.background_executor().spawn(async move {
        let gone_marks: Vec<PathBuf> = marks.into_iter().filter(|p| !p.exists()).collect();
        let gone_recents: Vec<PathBuf> = recents.into_iter().filter(|p| !p.is_dir()).collect();
        (gone_marks, gone_recents)
    });
    cx.spawn(async move |cx| {
        let (gone_marks, gone_recents) = check.await;
        cx.update(|cx| {
            if !gone_marks.is_empty() {
                update_bookmarks(cx, |b| {
                    b.retain_existing(|p| !gone_marks.iter().any(|g| g == p))
                });
            }
            if !gone_recents.is_empty() {
                update_recents(cx, |r| {
                    r.retain_existing(|p| !gone_recents.iter().any(|g| g == p))
                });
            }
        })
        .ok();
    })
    .detach();
}

pub fn store(cx: &App) -> &SidebarStore {
    cx.global::<SidebarStore>()
}

/// Whether `path` (a bookmark or group member) is a folder, once known.
pub fn is_folder(cx: &App, path: &Path) -> Option<bool> {
    cx.try_global::<SidebarStore>()
        .and_then(|s| s.kinds.get(path).copied())
}

/// Remember what kind of item `path` is (when the caller already knows).
pub fn note_kind(cx: &mut App, path: &Path, is_dir: bool) {
    if cx.has_global::<SidebarStore>() {
        cx.global_mut::<SidebarStore>()
            .kinds
            .insert(path.to_path_buf(), is_dir);
    }
}

/// Change the bookmarks. `change` returns whether anything changed.
pub fn update_bookmarks(cx: &mut App, change: impl FnOnce(&mut Bookmarks) -> bool) {
    ensure_init(cx);
    if change(&mut cx.global_mut::<SidebarStore>().bookmarks) {
        save(cx, bookmarks_file(), &store(cx).bookmarks, &BOOKMARKS_GEN);
        cx.refresh_windows();
    }
}

pub fn update_groups(cx: &mut App, change: impl FnOnce(&mut Groups) -> bool) {
    ensure_init(cx);
    if change(&mut cx.global_mut::<SidebarStore>().groups) {
        save(cx, groups_file(), &store(cx).groups, &GROUPS_GEN);
        cx.refresh_windows();
    }
}

pub fn update_recents(cx: &mut App, change: impl FnOnce(&mut Recents) -> bool) {
    ensure_init(cx);
    if change(&mut cx.global_mut::<SidebarStore>().recents) {
        save(cx, recents_file(), &store(cx).recents, &RECENTS_GEN);
        cx.refresh_windows();
    }
}

static BOOKMARKS_GEN: AtomicU64 = AtomicU64::new(0);
static GROUPS_GEN: AtomicU64 = AtomicU64::new(0);
static RECENTS_GEN: AtomicU64 = AtomicU64::new(0);
static WRITE_LOCK: Mutex<()> = Mutex::new(());

/// Write `value` as JSON in the background. Writes run one at a time and a
/// write that was overtaken by a newer one for the same file is skipped,
/// so the file always ends up with the latest state.
fn save<T: Serialize>(cx: &App, path: PathBuf, value: &T, generation: &'static AtomicU64) {
    let json = match serde_json::to_vec_pretty(value) {
        Ok(json) => json,
        Err(e) => {
            log::error!("can't encode {}: {e}", path.display());
            return;
        }
    };
    let mine = generation.fetch_add(1, Ordering::SeqCst) + 1;
    cx.background_executor()
        .spawn(async move {
            let _guard = WRITE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
            if generation.load(Ordering::SeqCst) != mine {
                return;
            }
            if let Err(e) = crate::paths::write_atomic(&path, &json) {
                log::error!("can't save {}: {e}", path.display());
            }
        })
        .detach();
}
