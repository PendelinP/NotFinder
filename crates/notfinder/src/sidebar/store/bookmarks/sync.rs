//! Keeps the bookmarks and `bookmarks.json` the same (spec 13 "The bookmarks
//! file"): scripts may change the file while NotFinder runs, and the user the
//! list while a script writes.
//!
//! The file is the truth. Changes made in the app are kept as changes
//! ([`Synced`]): the sidebar shows them at once, then the file is read,
//! they are made to what it says by now, and the result is written. Reading
//! alone never writes, so NotFinder's own writes, which the watcher reports
//! too, can't go round in circles. A file that can't be read is never
//! written to.

use std::path::{Path, PathBuf};
use std::time::Duration;

use futures::StreamExt;
use gpui::{App, AsyncApp};
use nf_i18n::tf;

use super::Bookmarks;
use crate::sidebar::store::{self, SidebarStore};

/// Events that come closer together than this are one change.
const WATCH_BATCH: Duration = Duration::from_millis(150);
/// A file that can't be read may be half written: look again after this.
const HALF_WRITTEN: Duration = Duration::from_millis(600);

/// A change to the list. It may be made more than once, to newer lists.
type Change = Box<dyn Fn(&mut Bookmarks) -> bool>;

/// What reading the file gave.
#[derive(Debug, PartialEq)]
pub enum Disk {
    /// No file, or a blank one.
    Missing,
    List(Bookmarks),
    /// It can't be read, and why.
    Broken(String),
}

/// What to do after reading the file.
#[derive(Debug, PartialEq)]
enum Next {
    Nothing,
    Write(Bookmarks),
    /// The file is broken, so the user's changes were taken back.
    Refused,
}

/// The list in the file and the one in the sidebar.
pub struct Synced {
    /// As last read or written.
    saved: Bookmarks,
    /// With the changes that aren't in the file yet.
    shown: Bookmarks,
    changes: Vec<Change>,
    /// Why the file can't be read; the last good list stays meanwhile.
    problem: Option<String>,
    /// A [`sync`] is running, and it has to look again.
    running: bool,
    again: bool,
}

impl Synced {
    /// Read the file for the first time. Blocking, but it is small and the
    /// first frame shall be complete.
    pub fn load(file: &Path, home: &Path) -> Self {
        let empty = Bookmarks::new(home);
        let mut synced = Synced {
            saved: empty.clone(),
            shown: empty,
            changes: Vec::new(),
            problem: None,
            running: false,
            again: false,
        };
        synced.has_read(read(file, home));
        synced
    }

    pub fn shown(&self) -> &Bookmarks {
        &self.shown
    }

    pub fn problem(&self) -> Option<&str> {
        self.problem.as_deref()
    }

    /// Change the list. Returns whether that changed anything; then it has
    /// to get into the file.
    pub fn change(&mut self, change: impl Fn(&mut Bookmarks) -> bool + 'static) -> bool {
        let changed = change(&mut self.shown);
        if changed {
            self.changes.push(Box::new(change));
        }
        changed
    }

    fn has_read(&mut self, disk: Disk) -> Next {
        match disk {
            Disk::List(list) => {
                self.saved = list;
                self.problem = None;
            }
            // Someone may be about to write it again: the list stays, and
            // the next change brings the file back.
            Disk::Missing => self.problem = None,
            Disk::Broken(problem) => {
                self.problem = Some(problem);
                self.shown = self.saved.clone();
                let lost = !self.changes.is_empty();
                self.changes.clear();
                return if lost { Next::Refused } else { Next::Nothing };
            }
        }
        self.redo();
        if self.changes.is_empty() {
            Next::Nothing
        } else {
            Next::Write(self.shown.clone())
        }
    }

    /// `list`, which has the first `count` changes, was written, or couldn't
    /// be: then they are taken back.
    fn has_written(&mut self, list: Bookmarks, count: usize, written: bool) {
        self.changes.drain(..count);
        if written {
            self.saved = list;
        }
        self.redo();
    }

    /// The saved list with the changes, without those it doesn't need.
    fn redo(&mut self) {
        let mut shown = self.saved.clone();
        self.changes.retain(|change| change(&mut shown));
        self.shown = shown;
    }
}

/// The file itself where `file` is a symbolic link to it, as people do who
/// keep their settings in a folder of their own. An error if it leads
/// nowhere.
fn real_file(file: &Path) -> std::io::Result<PathBuf> {
    match std::fs::symlink_metadata(file) {
        Ok(meta) if meta.is_symlink() => std::fs::canonicalize(file),
        _ => Ok(file.to_path_buf()),
    }
}

/// Blocking.
fn read(file: &Path, home: &Path) -> Disk {
    let text = match std::fs::read_to_string(file) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Disk::Missing,
        Err(e) => return Disk::Broken(e.to_string()),
    };
    if text.trim().is_empty() {
        return Disk::Missing;
    }
    match Bookmarks::parse(&text, home) {
        Ok(list) => Disk::List(list),
        Err(e) => Disk::Broken(e),
    }
}

/// Blocking. A link stays one: the file it leads to is replaced.
fn write(file: &Path, list: &Bookmarks) -> std::io::Result<()> {
    crate::paths::write_atomic(&real_file(file)?, list.to_text().as_bytes())
}

/// Read the file and write the changes that aren't in it. Runs in the
/// background, one at a time; a call meanwhile makes it look again.
pub fn sync(cx: &mut App) {
    let synced = &mut cx.global_mut::<SidebarStore>().bookmarks;
    if synced.running {
        synced.again = true;
        return;
    }
    synced.running = true;
    cx.spawn(async move |cx| while matches!(sync_once(cx).await, Ok(true)) {})
        .detach();
}

/// Whether to look again right away.
async fn sync_once(cx: &mut AsyncApp) -> anyhow::Result<bool> {
    let file = store::bookmarks_file();
    let read_file = |file: PathBuf| async move { read(&file, &nf_core::places::home_dir()) };
    let mut disk = cx
        .background_executor()
        .spawn(read_file(file.clone()))
        .await;
    let known = cx.update(|cx| store::store(cx).bookmarks.problem.is_some())?;
    if matches!(disk, Disk::Broken(_)) && !known {
        cx.background_executor().timer(HALF_WRITTEN).await;
        disk = cx
            .background_executor()
            .spawn(read_file(file.clone()))
            .await;
    }
    let (list, count) = match cx.update(|cx| {
        let next = update(cx, |synced| synced.has_read(disk));
        (next, store::store(cx).bookmarks.changes.len())
    })? {
        (Next::Write(list), count) => (list, count),
        (Next::Refused, _) => {
            cx.update(|cx| {
                let problem = store::store(cx).bookmarks.problem().unwrap_or_default();
                let message =
                    tf!("Couldn't change the bookmarks: bookmarks.json can't be read ({problem})");
                crate::notices::show_error(cx, message);
            })?;
            return look_again(cx);
        }
        (Next::Nothing, _) => return look_again(cx),
    };
    let result = {
        let list = list.clone();
        cx.background_executor()
            .spawn(async move { write(&file, &list) })
            .await
    };
    cx.update(|cx| {
        update(cx, |synced| synced.has_written(list, count, result.is_ok()));
        if let Err(e) = result {
            log::error!("can't save bookmarks.json: {e}");
            let reason = nf_core::ops::sys::reason(&e);
            crate::notices::show_error(cx, tf!("Couldn't save the bookmarks: {reason}"));
        }
    })?;
    look_again(cx)
}

/// The end of a round: is there more to do?
fn look_again(cx: &mut AsyncApp) -> anyhow::Result<bool> {
    cx.update(|cx| {
        let synced = &mut cx.global_mut::<SidebarStore>().bookmarks;
        synced.running = std::mem::take(&mut synced.again) || !synced.changes.is_empty();
        synced.running
    })
}

/// Update the list and redraw what shows it, if there is a difference.
fn update<R>(cx: &mut App, change: impl FnOnce(&mut Synced) -> R) -> R {
    let synced = &mut cx.global_mut::<SidebarStore>().bookmarks;
    let before = (synced.shown.clone(), synced.problem.clone());
    let result = change(synced);
    if before.0 != synced.shown || before.1 != synced.problem {
        log_oddities(synced);
        store::refresh_kinds(cx);
        cx.refresh_windows();
    }
    result
}

/// Tell the log what a script got wrong.
pub fn log_oddities(synced: &Synced) {
    if let Some(problem) = &synced.problem {
        log::warn!("broken bookmarks.json: {problem}; keeping the bookmarks as they were");
    }
    for entry in synced.shown.unknown() {
        log::warn!("bookmarks.json: {entry} isn't a path that starts with / or ~/");
    }
}

/// Watch the folder with the file and [`sync`] when something changes in it.
/// The folder, because scripts and editors replace files by renaming. (A
/// file that is a link to one elsewhere is looked at every 3 s,
/// `store::ensure_init`.)
pub fn watch(cx: &mut App) -> gpui::Task<()> {
    let (tx, mut rx) = futures::channel::mpsc::unbounded::<()>();
    let folder = crate::paths::support_dir();
    let create = cx.background_executor().spawn(async move {
        if let Err(e) = std::fs::create_dir_all(&folder) {
            log::warn!("can't create {}: {e}", folder.display());
        }
        nf_core::watch::FolderWatch::new(&folder, move || {
            let _ = tx.unbounded_send(());
        })
    });
    cx.spawn(async move |cx| {
        let _watcher = create.await;
        while rx.next().await.is_some() {
            cx.background_executor().timer(WATCH_BATCH).await;
            while rx.try_recv().is_ok() {}
            if cx.update(sync).is_err() {
                break;
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: &str = "/Users/anna";

    fn list(text: &str) -> Bookmarks {
        Bookmarks::parse(text, Path::new(HOME)).unwrap()
    }

    fn on_disk(paths: &[&str]) -> Disk {
        Disk::List(list(&serde_json::json!({ "paths": paths }).to_string()))
    }

    fn synced(paths: &[&str]) -> Synced {
        let mut synced = Synced::load(Path::new("/dev/null/none"), Path::new(HOME));
        assert_eq!(synced.has_read(on_disk(paths)), Next::Nothing);
        synced
    }

    fn paths(list: &Bookmarks) -> Vec<&str> {
        list.iter().map(|m| m.path.to_str().unwrap()).collect()
    }

    /// The list that `next` writes.
    fn written(next: Next) -> Bookmarks {
        match next {
            Next::Write(list) => list,
            other => panic!("nothing to write: {other:?}"),
        }
    }

    #[test]
    fn a_change_is_written_once() {
        let mut s = synced(&["/a"]);
        assert!(s.change(|b| b.add("/b".into())));
        assert!(!s.change(|b| b.add("/b".into())));
        assert_eq!(paths(s.shown()), ["/a", "/b"]);
        let list = written(s.has_read(on_disk(&["/a"])));
        assert_eq!(paths(&list), ["/a", "/b"]);
        s.has_written(list, 1, true);
        assert_eq!(paths(s.shown()), ["/a", "/b"]);
        // The watcher reports the write: nothing to do.
        assert_eq!(s.has_read(on_disk(&["/a", "/b"])), Next::Nothing);
    }

    #[test]
    fn what_a_script_writes_is_shown_and_never_written() {
        let mut s = synced(&["/a"]);
        assert_eq!(s.has_read(on_disk(&["~/c", "/a"])), Next::Nothing);
        assert_eq!(paths(s.shown()), ["/Users/anna/c", "/a"]);
        // Repeated paths included, which a change would tidy up.
        assert_eq!(s.has_read(on_disk(&["/a", "/a"])), Next::Nothing);
        assert_eq!(s.has_read(on_disk(&[])), Next::Nothing);
        assert!(paths(s.shown()).is_empty());
    }

    #[test]
    fn a_change_and_a_script_at_the_same_time() {
        let mut s = synced(&["/a", "/b"]);
        s.change(|b| b.remove(Path::new("/a")));
        s.change(|b| b.rename(Path::new("/b"), Some("B")));
        // The script added one that the app hasn't seen yet.
        let list = written(s.has_read(on_disk(&["/a", "/new", "/b"])));
        assert_eq!(paths(&list), ["/new", "/b"]);
        assert_eq!(list.iter().last().unwrap().name.as_deref(), Some("B"));
        // It made the same change: nothing left to write.
        let mut s = synced(&["/a", "/b"]);
        s.change(|b| b.remove(Path::new("/a")));
        assert_eq!(s.has_read(on_disk(&["/b"])), Next::Nothing);
    }

    #[test]
    fn a_change_during_a_write_is_next() {
        let mut s = synced(&["/a"]);
        s.change(|b| b.add("/b".into()));
        let list = written(s.has_read(on_disk(&["/a"])));
        s.change(|b| b.add("/c".into()));
        s.has_written(list, 1, true);
        assert_eq!(paths(s.shown()), ["/a", "/b", "/c"]);
        let list = written(s.has_read(on_disk(&["/a", "/b"])));
        assert_eq!(paths(&list), ["/a", "/b", "/c"]);
    }

    #[test]
    fn a_broken_file_is_left_alone() {
        let mut s = synced(&["/a"]);
        let broken = || Disk::Broken("line 1".into());
        assert_eq!(s.has_read(broken()), Next::Nothing);
        assert_eq!(paths(s.shown()), ["/a"]);
        assert_eq!(s.problem(), Some("line 1"));
        // A change would have to replace it, so there is none.
        s.change(|b| b.add("/b".into()));
        assert_eq!(s.has_read(broken()), Next::Refused);
        assert_eq!(paths(s.shown()), ["/a"]);
        assert_eq!(s.has_read(on_disk(&["/c"])), Next::Nothing);
        assert_eq!(paths(s.shown()), ["/c"]);
        assert_eq!(s.problem(), None);
    }

    #[test]
    fn a_file_that_vanished_comes_back_with_the_next_change() {
        let mut s = synced(&["/a"]);
        assert_eq!(s.has_read(Disk::Missing), Next::Nothing);
        assert_eq!(paths(s.shown()), ["/a"]);
        s.change(|b| b.add("/b".into()));
        assert_eq!(paths(&written(s.has_read(Disk::Missing))), ["/a", "/b"]);
    }

    #[test]
    fn a_failed_write_takes_the_change_back() {
        let mut s = synced(&["/a"]);
        s.change(|b| b.add("/b".into()));
        let list = written(s.has_read(on_disk(&["/a"])));
        s.has_written(list, 1, false);
        assert_eq!(paths(s.shown()), ["/a"]);
        assert_eq!(s.has_read(on_disk(&["/a"])), Next::Nothing);
    }

    #[test]
    fn on_the_disk() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("bookmarks.json");
        let read = || read(&file, Path::new(HOME));
        assert_eq!(read(), Disk::Missing);
        std::fs::write(&file, "\n").unwrap();
        assert_eq!(read(), Disk::Missing);
        std::fs::write(&file, "{\"paths\": [\"/a\"").unwrap();
        assert!(matches!(read(), Disk::Broken(_)));
        let list = list("{\"paths\": [\"~/a\"]}");
        write(&file, &list).unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), list.to_text());
        assert_eq!(read(), Disk::List(list));
    }

    #[test]
    fn a_link_stays_a_link() {
        let dir = tempfile::tempdir().unwrap();
        let (file, real) = (
            dir.path().join("bookmarks.json"),
            dir.path().join("dotfiles/marks.json"),
        );
        std::os::unix::fs::symlink(&real, &file).unwrap();
        // It leads nowhere yet: no bookmarks, and nothing is written over it.
        let list = list("{\"paths\": [\"~/a\"]}");
        assert_eq!(read(&file, Path::new(HOME)), Disk::Missing);
        assert!(write(&file, &list).is_err());
        std::fs::create_dir(real.parent().unwrap()).unwrap();
        std::fs::write(&real, "{}").unwrap();
        write(&file, &list).unwrap();
        assert!(std::fs::symlink_metadata(&file).unwrap().is_symlink());
        assert_eq!(std::fs::read_to_string(&real).unwrap(), list.to_text());
    }
}
