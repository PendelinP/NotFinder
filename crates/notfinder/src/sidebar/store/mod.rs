//! The sidebar's own data: bookmarks, groups and recent folders. One
//! global ([`SidebarStore`]), loaded at startup, changed only through the
//! `update_*` functions, which save the file in the background and redraw
//! the windows. Scripts may change the bookmarks' file too
//! (`bookmarks/sync.rs`).
//!
//! Whether a bookmark or group member is a folder is learned in the
//! background and refreshed every 3 s ([`is_folder`], [`is_missing`]), so
//! drawing never touches the disk (spec 13 "Sidebar item rows").

mod bookmarks;
mod groups;
mod recents;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use gpui::{App, AsyncApp, Global, Task};
use serde::Serialize;

use bookmarks::sync::{self, Synced};
pub use bookmarks::{Bookmark, Bookmarks};
pub use groups::Groups;
pub use recents::Recents;

const KIND_REFRESH: Duration = Duration::from_secs(3);

/// What a bookmark or group member is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Folder,
    /// A folder that macOS shows as one item, such as an app.
    Package,
    File,
    /// There is nothing at its path.
    Missing,
}

pub struct SidebarStore {
    bookmarks: Synced,
    pub groups: Groups,
    pub recents: Recents,
    /// For bookmarks and group members, once known.
    kinds: HashMap<PathBuf, Kind>,
    _refresh: Option<Task<()>>,
    _watch: Option<Task<()>>,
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
    let bookmarks = Synced::load(&bookmarks_file(), &nf_core::places::home_dir());
    sync::log_oddities(&bookmarks);
    cx.set_global(SidebarStore {
        bookmarks,
        groups: read_json(&groups_file()).unwrap_or_default(),
        recents: read_json(&recents_file()).unwrap_or_default(),
        kinds: HashMap::new(),
        _refresh: None,
        _watch: None,
    });
    prune_missing(cx);
    let refresh = cx.spawn(async move |cx| loop {
        // The watcher only hears of changes in the support folder. The
        // bookmarks' file may be a link to one elsewhere.
        if check_kinds(cx).await.is_err() || cx.update(sync::sync).is_err() {
            break;
        }
        cx.background_executor().timer(KIND_REFRESH).await;
    });
    let watch = sync::watch(cx);
    let store = cx.global_mut::<SidebarStore>();
    store._refresh = Some(refresh);
    store._watch = Some(watch);
}

fn tracked_paths(store: &SidebarStore) -> Vec<PathBuf> {
    let marks = store.bookmarks.shown().iter().map(|m| m.path.clone());
    let mut paths: Vec<PathBuf> = marks.collect();
    paths.extend(store.groups.all_members().cloned());
    paths.sort();
    paths.dedup();
    paths
}

/// Blocking. `None` if macOS doesn't let us look.
fn kind_of(path: &Path) -> Option<Kind> {
    use std::io::ErrorKind::{NotADirectory, NotFound};
    match std::fs::metadata(path) {
        Ok(meta) if meta.is_dir() => {
            let name = nf_core::entry::display_name(path);
            let package = nf_core::package::is_package_dir(path, &name);
            Some(if package { Kind::Package } else { Kind::Folder })
        }
        Ok(_) => Some(Kind::File),
        Err(e) if matches!(e.kind(), NotFound | NotADirectory) => Some(Kind::Missing),
        Err(_) => None,
    }
}

/// Look at every bookmark and group member once.
async fn check_kinds(cx: &mut AsyncApp) -> anyhow::Result<()> {
    let paths = cx.update(|cx| tracked_paths(store(cx)))?;
    let look = |paths: Vec<PathBuf>| {
        let kinds = paths.into_iter().map(|path| (kind_of(&path), path));
        kinds.collect::<Vec<_>>()
    };
    let seen = cx
        .background_executor()
        .spawn(async move { look(paths) })
        .await;
    cx.update(|cx| {
        let tracked = tracked_paths(store(cx));
        let mut kinds = store(cx).kinds.clone();
        for (kind, path) in seen {
            match kind {
                Some(kind) => kinds.insert(path, kind),
                None => kinds.remove(&path),
            };
        }
        kinds.retain(|path, _| tracked.binary_search(path).is_ok());
        if store(cx).kinds != kinds {
            cx.global_mut::<SidebarStore>().kinds = kinds;
            cx.refresh_windows();
        }
    })
}

/// Look at the bookmarks and group members now: there are others.
fn refresh_kinds(cx: &mut App) {
    cx.spawn(async move |cx| check_kinds(cx).await.ok())
        .detach();
}

/// Recents whose folders are gone are dropped at startup. Bookmarks and
/// group members stay (spec 13): their folders may still come, such as those
/// of a cloud drive on a new Mac.
fn prune_missing(cx: &mut App) {
    let recents = store(cx).recents.folders.clone();
    let check = cx.background_executor().spawn(async move {
        let gone = recents.into_iter().filter(|p| !p.is_dir());
        gone.collect::<Vec<PathBuf>>()
    });
    cx.spawn(async move |cx| {
        let gone = check.await;
        if !gone.is_empty() {
            cx.update(|cx| {
                update_recents(cx, |r| r.retain_existing(|p| !gone.iter().any(|g| g == p)));
            })
            .ok();
        }
    })
    .detach();
}

pub fn store(cx: &App) -> &SidebarStore {
    cx.global::<SidebarStore>()
}

/// The bookmarks as the sidebar shows them.
pub fn bookmarks(cx: &App) -> &Bookmarks {
    store(cx).bookmarks.shown()
}

/// Why `bookmarks.json` can't be read, if it can't.
pub fn bookmarks_problem(cx: &App) -> Option<&str> {
    store(cx).bookmarks.problem()
}

fn kind(cx: &App, path: &Path) -> Option<Kind> {
    cx.try_global::<SidebarStore>()
        .and_then(|s| s.kinds.get(path).copied())
}

/// Whether `path` (a bookmark or group member) is a folder, once known.
/// `None` if it doesn't exist.
pub fn is_folder(cx: &App, path: &Path) -> Option<bool> {
    match kind(cx, path)? {
        Kind::Folder | Kind::Package => Some(true),
        Kind::File => Some(false),
        Kind::Missing => None,
    }
}

/// Whether `path` (a bookmark or group member) is a package, such as an app.
pub fn is_package(cx: &App, path: &Path) -> bool {
    kind(cx, path) == Some(Kind::Package)
}

/// Whether there is nothing at `path` (a bookmark or group member).
pub fn is_missing(cx: &App, path: &Path) -> bool {
    kind(cx, path) == Some(Kind::Missing)
}

/// Remember what kind of item `path` is (when the caller already knows).
pub fn note_kind(cx: &mut App, path: &Path, is_dir: bool) {
    if cx.has_global::<SidebarStore>() {
        let kind = if is_dir { Kind::Folder } else { Kind::File };
        cx.global_mut::<SidebarStore>()
            .kinds
            .insert(path.to_path_buf(), kind);
    }
}

/// Change the bookmarks. `change` returns whether anything changed. It is
/// made again if a script has changed the file meanwhile.
pub fn update_bookmarks(cx: &mut App, change: impl Fn(&mut Bookmarks) -> bool + 'static) {
    ensure_init(cx);
    if cx.global_mut::<SidebarStore>().bookmarks.change(change) {
        cx.refresh_windows();
        sync::sync(cx);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_at_a_path() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.txt");
        std::fs::write(&file, "x").unwrap();
        assert_eq!(kind_of(dir.path()), Some(Kind::Folder));
        assert_eq!(kind_of(&file), Some(Kind::File));
        let app = dir.path().join("Tool.app");
        std::fs::create_dir(&app).unwrap();
        assert_eq!(kind_of(&app), Some(Kind::Package));
        assert_eq!(kind_of(&dir.path().join("gone")), Some(Kind::Missing));
        assert_eq!(kind_of(&file.join("below")), Some(Kind::Missing));
    }
}
