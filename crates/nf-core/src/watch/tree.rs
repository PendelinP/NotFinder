//! Watching a folder with everything below it, for the comparison of two
//! folders with their subfolders (spec 44).

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use notify::event::ModifyKind;
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};

use crate::ops::sys::Identity;

/// What changed below a watched folder.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TreeChange {
    /// Folders in which something was added, removed or changed.
    pub folders: HashSet<PathBuf>,
    /// Items that came, went or got another name: a folder there can be
    /// another one now.
    pub replaced: HashSet<PathBuf>,
    /// Too much at once to be listed: anything may have changed.
    pub everything: bool,
}

impl TreeChange {
    pub fn add(&mut self, next: TreeChange) {
        self.folders.extend(next.folders);
        self.replaced.extend(next.replaced);
        self.everything |= next.everything;
    }
}

/// Watches a folder and everything below it while alive. Drop it to stop.
///
/// On network drives macOS only reports what this Mac changes.
pub struct TreeWatch {
    _watcher: RecommendedWatcher,
}

impl TreeWatch {
    /// `on_change` runs on a background thread, with paths below `dir` as it
    /// is spelled here. Blocking: call it off the UI thread.
    pub fn new(
        dir: &Path,
        on_change: impl Fn(TreeChange) + Send + 'static,
    ) -> notify::Result<Self> {
        let given = dir.to_path_buf();
        let real = as_reported(std::fs::canonicalize(dir)?);
        let root = real.clone();
        let mut watcher =
            notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
                let change = event.ok().and_then(|event| changed(&event, &root, &given));
                if let Some(change) = change {
                    on_change(change);
                }
            })?;
        watcher.watch(&real, RecursiveMode::Recursive)?;
        Ok(TreeWatch { _watcher: watcher })
    }
}

/// The way FSEvents spells the real path `dir`: without the volume that the
/// startup disk is made of.
fn as_reported(dir: PathBuf) -> PathBuf {
    let Ok(below) = dir.strip_prefix("/System/Volumes/Data") else {
        return dir;
    };
    let short = Path::new("/").join(below);
    match (Identity::of(&short), Identity::of(&dir)) {
        (Ok(short_one), Ok(long_one)) if short_one == long_one => short,
        _ => dir,
    }
}

/// What `event` says about the folder at `real`, which the user calls
/// `given`. `None`: nothing that matters.
fn changed(event: &notify::Event, real: &Path, given: &Path) -> Option<TreeChange> {
    if event.need_rescan() {
        return Some(TreeChange {
            everything: true,
            ..Default::default()
        });
    }
    if matches!(event.kind, EventKind::Access(_)) {
        return None;
    }
    let comes_or_goes = matches!(
        event.kind,
        EventKind::Any
            | EventKind::Create(_)
            | EventKind::Remove(_)
            | EventKind::Modify(ModifyKind::Any | ModifyKind::Name(_))
    );
    let mut change = TreeChange::default();
    for path in &event.paths {
        let Ok(below) = path.strip_prefix(real) else {
            continue;
        };
        if below == Path::new("") || path.file_name().is_some_and(|name| name == ".DS_Store") {
            continue;
        }
        let path = given.join(below);
        change.folders.extend(path.parent().map(Path::to_path_buf));
        if comes_or_goes {
            change.replaced.insert(path);
        }
    }
    (!change.folders.is_empty()).then_some(change)
}

#[cfg(test)]
mod tests {
    use super::*;
    use notify::event::{CreateKind, DataChange, Flag, RenameMode};
    use std::fs;
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    fn change(kind: EventKind, paths: &[&str]) -> Option<TreeChange> {
        let mut event = notify::Event::new(kind);
        event.paths = paths.iter().map(PathBuf::from).collect();
        changed(&event, Path::new("/private/Trip"), Path::new("/Trip"))
    }

    fn set(paths: &[&str]) -> HashSet<PathBuf> {
        paths.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn events_become_folders_to_read_again() {
        let written = EventKind::Modify(ModifyKind::Data(DataChange::Content));
        let found = change(written, &["/private/Trip/Videos/a.mov"]).unwrap();
        assert_eq!(found.folders, set(&["/Trip/Videos"]));
        assert!(found.replaced.is_empty());

        let renamed = EventKind::Modify(ModifyKind::Name(RenameMode::Any));
        let found = change(renamed, &["/private/Trip/Videos/Raw"]).unwrap();
        assert_eq!(found.folders, set(&["/Trip/Videos"]));
        assert_eq!(found.replaced, set(&["/Trip/Videos/Raw"]));

        let made = EventKind::Create(CreateKind::File);
        for ignored in [
            "/private/Trip",
            "/private/Trip/Videos/.DS_Store",
            "/other/a",
        ] {
            assert_eq!(change(made, &[ignored]), None, "{ignored}");
        }
        let read = EventKind::Access(notify::event::AccessKind::Any);
        assert_eq!(change(read, &["/private/Trip/a"]), None);
    }

    #[test]
    fn too_many_events_mean_everything() {
        let event = notify::Event::new(EventKind::Other).set_flag(Flag::Rescan);
        let found = changed(&event, Path::new("/a"), Path::new("/a")).unwrap();
        assert!(found.everything);
    }

    #[test]
    fn the_startup_disk_has_a_short_path() {
        let dir = tempfile::tempdir().unwrap();
        let real = fs::canonicalize(dir.path()).unwrap();
        assert_eq!(as_reported(real.clone()), real);
        let long = Path::new("/System/Volumes/Data").join(real.strip_prefix("/").unwrap());
        if long.exists() {
            assert_eq!(as_reported(long), real);
        }
        let other = PathBuf::from("/System/Volumes/Data/there is nothing");
        assert_eq!(as_reported(other.clone()), other);
    }

    #[test]
    fn a_change_deep_inside_is_reported() {
        let dir = tempfile::tempdir().unwrap();
        let deep = dir.path().join("Videos/Raw");
        fs::create_dir_all(&deep).unwrap();
        let (tx, rx) = mpsc::channel();
        let _watch = TreeWatch::new(dir.path(), move |change| {
            let _ = tx.send(change);
        })
        .unwrap();
        // FSEvents takes a moment to start.
        let give_up = Instant::now() + Duration::from_secs(20);
        let mut n = 0;
        loop {
            n += 1;
            fs::write(deep.join(format!("{n}.mov")), "x").unwrap();
            let change = rx.recv_timeout(Duration::from_millis(500));
            if change.is_ok_and(|change| change.folders.contains(&deep)) {
                break;
            }
            assert!(Instant::now() < give_up, "nothing was reported");
        }
    }
}
