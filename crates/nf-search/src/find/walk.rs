//! Walking the searched folder (spec 40 F32): subfolders in parallel, down
//! to the chosen depth, not into excluded folders, without following
//! symlinks. Hits are collected in a [`FindJob`] that the tab reads while
//! the walk runs.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::SystemTime;

use rayon::prelude::*;

use super::content::Needle;
use super::spec::{Candidate, FindSpec};

/// A running or finished search.
#[derive(Default)]
pub struct FindJob {
    hits: Mutex<Vec<PathBuf>>,
    scanned: AtomicUsize,
    stop: AtomicBool,
    done: AtomicBool,
}

impl FindJob {
    /// The hits so far, in the order they were found.
    pub fn hits(&self) -> Vec<PathBuf> {
        self.hits.lock().map(|h| h.clone()).unwrap_or_default()
    }

    pub fn hit_count(&self) -> usize {
        self.hits.lock().map(|h| h.len()).unwrap_or(0)
    }

    /// Items looked at so far.
    pub fn scanned(&self) -> usize {
        self.scanned.load(Ordering::Relaxed)
    }

    /// Ask the walk to stop; it keeps the hits it has.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    pub fn is_stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    pub fn is_done(&self) -> bool {
        self.done.load(Ordering::Acquire)
    }

    fn add(&self, path: PathBuf) {
        if let Ok(mut hits) = self.hits.lock() {
            hits.push(path);
        }
    }
}

/// Run `spec`, collecting into `job`. Blocks; run it off the main thread.
pub fn run(spec: &FindSpec, job: &FindJob) {
    let needle = spec.text.as_deref().map(Needle::new);
    walk(spec, needle.as_ref(), job, &spec.root, 0);
    job.done.store(true, Ordering::Release);
}

fn walk(spec: &FindSpec, needle: Option<&Needle>, job: &FindJob, dir: &Path, level: usize) {
    if job.is_stopped() {
        return;
    }
    let Ok(read) = std::fs::read_dir(dir) else {
        return;
    };
    let subfolders: Vec<PathBuf> = read
        .flatten()
        .filter_map(|entry| {
            job.scanned.fetch_add(1, Ordering::Relaxed);
            let name = entry.file_name();
            let name = name.to_string_lossy();
            if spec.excludes_name(&name) {
                return None;
            }
            // `DirEntry::metadata` doesn't follow symlinks.
            let meta = entry.metadata().ok()?;
            let is_dir = meta.is_dir();
            let item = Candidate {
                name: &name,
                is_dir,
                size: meta.len(),
                modified: meta.modified().ok(),
                created: meta.created().ok(),
                opened: meta.accessed().ok().filter(|t| *t > SystemTime::UNIX_EPOCH),
            };
            let path = entry.path();
            if spec.accepts(&item) && needle.is_none_or(|needle| needle.in_file(&path, meta.len()))
            {
                job.add(path.clone());
            }
            let deeper = spec.depth.is_none_or(|depth| level < depth);
            (is_dir && deeper).then_some(path)
        })
        .collect();
    subfolders
        .par_iter()
        .for_each(|sub| walk(spec, needle, job, sub, level + 1));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::find::pattern_list;

    /// a.txt, sub/b.txt (contains "Needle"), sub/deep/c.txt, skip/d.txt
    fn tree() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join("sub/deep")).unwrap();
        std::fs::create_dir_all(root.join("skip")).unwrap();
        std::fs::write(root.join("a.txt"), "hello").unwrap();
        std::fs::write(root.join("sub/b.txt"), "a Needle here").unwrap();
        std::fs::write(root.join("sub/deep/c.txt"), "deep").unwrap();
        std::fs::write(root.join("skip/d.txt"), "needle").unwrap();
        dir
    }

    fn found(spec: FindSpec) -> Vec<String> {
        let job = FindJob::default();
        run(&spec, &job);
        assert!(job.is_done());
        let root = spec.root.clone();
        let mut names: Vec<String> = job
            .hits()
            .iter()
            .map(|p| p.strip_prefix(&root).unwrap().display().to_string())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn finds_by_name_down_to_the_depth() {
        let dir = tree();
        let spec = |depth| FindSpec {
            root: dir.path().to_path_buf(),
            names: pattern_list("*.txt"),
            depth,
            ..Default::default()
        };
        assert_eq!(found(spec(Some(0))), vec!["a.txt"]);
        assert_eq!(
            found(spec(Some(1))),
            vec!["a.txt", "skip/d.txt", "sub/b.txt"]
        );
        assert_eq!(found(spec(None)).len(), 4);
    }

    #[test]
    fn excluded_folders_are_not_searched() {
        let dir = tree();
        let spec = FindSpec {
            root: dir.path().to_path_buf(),
            names: pattern_list("*.txt"),
            excludes: pattern_list("skip;deep"),
            ..Default::default()
        };
        assert_eq!(found(spec), vec!["a.txt", "sub/b.txt"]);
    }

    #[test]
    fn text_is_searched_in_files() {
        let dir = tree();
        let spec = FindSpec {
            root: dir.path().to_path_buf(),
            text: Some("needle".into()),
            ..Default::default()
        };
        assert_eq!(found(spec), vec!["skip/d.txt", "sub/b.txt"]);
    }

    #[test]
    fn folders_are_found_by_name() {
        let dir = tree();
        let spec = FindSpec {
            root: dir.path().to_path_buf(),
            names: pattern_list("deep"),
            ..Default::default()
        };
        assert_eq!(found(spec), vec!["sub/deep"]);
    }

    #[test]
    fn a_stopped_job_ends_early_and_keeps_its_hits() {
        let dir = tree();
        let job = FindJob::default();
        job.stop();
        run(
            &FindSpec {
                root: dir.path().to_path_buf(),
                ..Default::default()
            },
            &job,
        );
        assert!(job.is_done());
        assert_eq!(job.hit_count(), 0);
    }
}
