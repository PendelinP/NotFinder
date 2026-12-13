//! A duplicate search (F29 "Searching"): the walk, then the comparison, on
//! threads of its own (cores − 2, at least 2). Sets join the result as
//! their size group is done, the largest files first, so a view can show
//! them early. Copies moved to the Trash meanwhile stay out.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock, RwLockReadGuard};
use std::time::{Duration, Instant};

use super::compare::{compare_group, group_bytes, size_groups};
use super::sets::{self, DuplicateSet};
use super::walk::{WalkCounters, Walker};

/// Where a search is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    /// Walking the folder for files to compare.
    Listing,
    /// Reading files of the same size.
    Comparing,
    Done,
    Cancelled,
    /// The searched folder itself couldn't be read.
    Failed(String),
}

/// Counters while the search runs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    /// Files found worth comparing.
    pub files: u64,
    pub folders: u64,
    /// Folders that couldn't be read.
    pub unreadable: u64,
    /// Bytes of the files that share their size with another.
    pub to_compare: u64,
    /// Of those, the bytes whose comparison is settled.
    pub compared: u64,
}

/// A running or finished search. Cheap to share; dropping the last handle
/// doesn't stop it, [`Search::cancel`] does.
pub struct Search {
    root: PathBuf,
    sets: RwLock<Vec<DuplicateSet>>,
    /// Copies that went to the Trash; sets found later leave them out.
    removed: Mutex<HashSet<PathBuf>>,
    phase: Mutex<Phase>,
    started: Instant,
    duration: Mutex<Option<Duration>>,
    walk: WalkCounters,
    to_compare: AtomicU64,
    compared: AtomicU64,
    cancel: AtomicBool,
    /// Bumped whenever the sets or the phase change.
    version: AtomicU64,
}

impl std::fmt::Debug for Search {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Search")
            .field("root", &self.root)
            .field("phase", &self.phase())
            .finish()
    }
}

impl Search {
    /// Start searching `root` on new threads.
    pub fn start(root: PathBuf) -> Arc<Search> {
        let search = Arc::new(Search {
            root,
            sets: RwLock::new(Vec::new()),
            removed: Mutex::new(HashSet::new()),
            phase: Mutex::new(Phase::Listing),
            started: Instant::now(),
            duration: Mutex::new(None),
            walk: WalkCounters::default(),
            to_compare: AtomicU64::new(0),
            compared: AtomicU64::new(0),
            cancel: AtomicBool::new(false),
            version: AtomicU64::new(0),
        });
        let worker = search.clone();
        let spawned = std::thread::Builder::new()
            .name("nf-duplicates".into())
            .spawn(move || worker.run());
        if let Err(err) = spawned {
            search.finish(Phase::Failed(err.to_string()));
        }
        search
    }

    /// Search `root` and wait for the result (tests, tools).
    pub fn blocking(root: PathBuf) -> Arc<Search> {
        let search = Search::start(root);
        while search.is_running() {
            std::thread::sleep(Duration::from_millis(5));
        }
        search
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn phase(&self) -> Phase {
        self.phase.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn is_running(&self) -> bool {
        matches!(self.phase(), Phase::Listing | Phase::Comparing)
    }

    pub fn progress(&self) -> Progress {
        Progress {
            files: self.walk.files.load(Ordering::Relaxed),
            folders: self.walk.folders.load(Ordering::Relaxed),
            unreadable: self.walk.unreadable.load(Ordering::Relaxed),
            to_compare: self.to_compare.load(Ordering::Relaxed),
            compared: self.compared.load(Ordering::Relaxed),
        }
    }

    /// How long the search took (`None` while it runs).
    pub fn duration(&self) -> Option<Duration> {
        *self.duration.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn started(&self) -> Instant {
        self.started
    }

    /// Changes whenever the sets or the phase do.
    pub fn version(&self) -> u64 {
        self.version.load(Ordering::Acquire)
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    /// The sets found so far, the ones that free the most space first once
    /// the search is done. Don't hold the guard across a frame.
    pub fn sets(&self) -> RwLockReadGuard<'_, Vec<DuplicateSet>> {
        self.sets.read().unwrap_or_else(|e| e.into_inner())
    }

    /// How many copies went to the Trash or were deleted since the search.
    pub fn removed_count(&self) -> usize {
        self.removed.lock().unwrap_or_else(|e| e.into_inner()).len()
    }

    /// `paths` went to the Trash or were deleted: take them out of the
    /// sets (a set left with one copy goes). Returns whether a set changed.
    pub fn remove(&self, paths: &[PathBuf]) -> bool {
        let inside: HashSet<PathBuf> = paths
            .iter()
            .filter(|p| p.starts_with(&self.root))
            .cloned()
            .collect();
        if inside.is_empty() {
            return false;
        }
        self.removed
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .extend(inside.iter().cloned());
        let changed = {
            let mut sets = self.sets.write().unwrap_or_else(|e| e.into_inner());
            sets::remove_paths(&mut sets, &inside)
        };
        if changed {
            self.version.fetch_add(1, Ordering::AcqRel);
        }
        changed
    }

    fn set_phase(&self, phase: Phase) {
        *self.phase.lock().unwrap_or_else(|e| e.into_inner()) = phase;
        self.version.fetch_add(1, Ordering::AcqRel);
    }

    fn finish(&self, phase: Phase) {
        *self.duration.lock().unwrap_or_else(|e| e.into_inner()) = Some(self.started.elapsed());
        self.set_phase(phase);
    }

    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    fn run(self: Arc<Self>) {
        let threads = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4)
            .saturating_sub(2)
            .max(2);
        let pool = match rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .thread_name(|i| format!("nf-duplicates-{i}"))
            .build()
        {
            Ok(pool) => pool,
            Err(err) => return self.finish(Phase::Failed(err.to_string())),
        };
        let walked = pool.install(|| Walker::new(&self.root, &self.cancel, &self.walk).run());
        drop(pool);
        let files = match walked {
            Ok(files) => files,
            Err(err) => return self.finish(Phase::Failed(err.to_string())),
        };
        if self.cancelled() {
            return self.finish(Phase::Cancelled);
        }
        let groups = size_groups(files);
        self.to_compare.store(
            groups.iter().map(|g| group_bytes(g)).sum(),
            Ordering::Relaxed,
        );
        self.set_phase(Phase::Comparing);
        self.compare(groups, threads);
        if self.cancelled() {
            return self.finish(Phase::Cancelled);
        }
        sets::sort_sets(&mut self.sets.write().unwrap_or_else(|e| e.into_inner()));
        self.finish(Phase::Done);
    }

    /// Compare the size groups on `threads` threads, strictly the largest
    /// size first, adding each group's sets as soon as it is done.
    fn compare(&self, groups: Vec<Vec<super::walk::Candidate>>, threads: usize) {
        let next = AtomicUsize::new(0);
        let groups: Vec<Mutex<Option<Vec<super::walk::Candidate>>>> =
            groups.into_iter().map(|g| Mutex::new(Some(g))).collect();
        let progress = |n: u64| {
            self.compared.fetch_add(n, Ordering::Relaxed);
        };
        std::thread::scope(|scope| {
            for _ in 0..threads.min(groups.len()) {
                scope.spawn(|| loop {
                    if self.cancelled() {
                        break;
                    }
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(slot) = groups.get(i) else {
                        break;
                    };
                    let Some(group) = slot.lock().unwrap_or_else(|e| e.into_inner()).take() else {
                        continue;
                    };
                    let found = compare_group(group, &self.cancel, &progress);
                    if !found.is_empty() && !self.cancelled() {
                        self.add(found);
                    }
                });
            }
        });
    }

    /// Add sets found, without copies that went to the Trash meanwhile.
    fn add(&self, mut found: Vec<DuplicateSet>) {
        let removed = self
            .removed
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        sets::remove_paths(&mut found, &removed);
        if found.is_empty() {
            return;
        }
        self.sets
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .extend(found);
        self.version.fetch_add(1, Ordering::AcqRel);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn finds_duplicates_across_folders() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let photo: Vec<u8> = (0..300_000u32).map(|i| (i * 7 % 256) as u8).collect();
        let pdf = vec![5u8; 50_000];
        fs::create_dir_all(root.join("Pictures/2024")).unwrap();
        fs::create_dir_all(root.join("Downloads")).unwrap();
        fs::write(root.join("Pictures/2024/IMG_1.jpg"), &photo).unwrap();
        fs::write(root.join("Downloads/IMG_1 (1).jpg"), &photo).unwrap();
        fs::write(root.join("Downloads/report.pdf"), &pdf).unwrap();
        fs::write(root.join("report copy.pdf"), &pdf).unwrap();
        fs::write(root.join("Downloads/unique.bin"), vec![1u8; 50_000]).unwrap();

        let search = Search::blocking(root.clone());
        assert_eq!(search.phase(), Phase::Done);
        assert!(search.duration().is_some());
        let sets = search.sets().clone();
        assert_eq!(sets.len(), 2);
        // The set that frees the most first.
        assert_eq!(sets[0].len, 300_000);
        assert_eq!(
            sets[0]
                .files
                .iter()
                .map(|f| f.path.clone())
                .collect::<Vec<_>>(),
            vec![
                root.join("Downloads/IMG_1 (1).jpg"),
                root.join("Pictures/2024/IMG_1.jpg"),
            ]
        );
        assert_eq!(sets[1].len, 50_000);
        let progress = search.progress();
        assert_eq!(progress.files, 5);
        assert_eq!(progress.to_compare, 2 * 300_000 + 3 * 50_000);
        assert_eq!(progress.compared, progress.to_compare);

        // Trashing one copy of a pair ends that set.
        assert!(search.remove(&[root.join("report copy.pdf")]));
        assert_eq!(search.sets().len(), 1);
        assert_eq!(search.removed_count(), 1);
        assert!(!search.remove(&[PathBuf::from("/elsewhere/x")]));
    }

    #[test]
    fn nothing_to_find() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        fs::write(root.join("a"), vec![1u8; 2000]).unwrap();
        fs::write(root.join("b"), vec![2u8; 2000]).unwrap();
        let search = Search::blocking(root);
        assert_eq!(search.phase(), Phase::Done);
        assert!(search.sets().is_empty());
    }

    #[test]
    fn a_missing_folder_fails() {
        let search = Search::blocking(PathBuf::from("/does/not/exist/nf-dup"));
        assert!(matches!(search.phase(), Phase::Failed(_)));
    }
}
