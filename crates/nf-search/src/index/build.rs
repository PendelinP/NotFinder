//! Walking the home folder into an [`Index`] (spec 30 §1 "What is indexed",
//! "Limits").
//!
//! Directories are read in parallel on a dedicated pool (cores − 2, at
//! least 2) and their entries sent to the collecting thread. When a limit
//! is hit, the collector publishes what it has; the walk winds down on its
//! own threads without delaying the result.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::Index;

/// Build limits (spec 30 §1).
#[derive(Clone, Copy, Debug)]
pub struct BuildLimits {
    pub max_entries: usize,
    pub max_time: Duration,
    pub threads: usize,
}

impl Default for BuildLimits {
    fn default() -> Self {
        let cores = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4);
        BuildLimits {
            max_entries: 1_000_000,
            max_time: Duration::from_secs(300),
            threads: cores.saturating_sub(2).max(2),
        }
    }
}

/// Folders never descended into (and not entries themselves), at any depth.
const NOISE: &[&str] = &[
    "node_modules",
    "Library",
    "target",
    "build",
    "dist",
    "DerivedData",
    "Pods",
    "Carthage",
    "__pycache__",
    "vendor",
    "bower_components",
    "venv",
    "site-packages",
];

/// Where a folder sits, which decides what inside it is indexed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Scope {
    /// The home folder itself.
    Home,
    /// `~/Library`: only `CloudStorage` and `Mobile Documents`.
    Library,
    /// `~/Library/Mobile Documents`: only iCloud Drive.
    MobileDocuments,
    /// Everything else.
    Normal,
}

/// What to do with a sub-folder: `None` skips it; otherwise whether it is
/// an entry and the scope to walk it with.
fn folder_rule(scope: Scope, parent_name: &str, name: &str) -> Option<(bool, Scope)> {
    match scope {
        Scope::Home if name == "Library" => Some((false, Scope::Library)),
        Scope::Library => match name {
            "CloudStorage" => Some((true, Scope::Normal)),
            "Mobile Documents" => Some((false, Scope::MobileDocuments)),
            _ => None,
        },
        Scope::MobileDocuments => (name == "com~apple~CloudDocs").then_some((true, Scope::Normal)),
        _ if NOISE.contains(&name) => None,
        _ if name == "pkg" && parent_name == "go" => None,
        _ => Some((true, Scope::Normal)),
    }
}

/// Files are indexed everywhere except directly in the `Library` scopes.
fn files_indexed(scope: Scope) -> bool {
    matches!(scope, Scope::Home | Scope::Normal)
}

type Batch = Vec<(String, bool)>;

struct Walk {
    pool: rayon::ThreadPool,
    stop: AtomicBool,
}

struct Dir {
    path: PathBuf,
    rel: String,
    name: String,
    scope: Scope,
}

fn walk_dir(walk: Arc<Walk>, dir: Dir, tx: mpsc::Sender<Batch>) {
    if walk.stop.load(Ordering::Relaxed) {
        return;
    }
    let Ok(read) = std::fs::read_dir(&dir.path) else {
        return;
    };
    let mut batch: Batch = Vec::new();
    let mut children = Vec::new();
    for entry in read.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        let rel = if dir.rel.is_empty() {
            name.clone()
        } else {
            format!("{}/{name}", dir.rel)
        };
        if file_type.is_dir() {
            let Some((is_entry, scope)) = folder_rule(dir.scope, &dir.name, &name) else {
                continue;
            };
            if is_entry {
                batch.push((rel.clone(), true));
            }
            children.push(Dir {
                path: entry.path(),
                rel,
                name,
                scope,
            });
        } else if files_indexed(dir.scope) {
            // Symlinks are entries of their own; they are never followed.
            batch.push((rel, false));
        }
    }
    if !batch.is_empty() && tx.send(batch).is_err() {
        return;
    }
    for child in children {
        if walk.stop.load(Ordering::Relaxed) {
            return;
        }
        let (walk2, tx) = (walk.clone(), tx.clone());
        walk.pool.spawn(move || walk_dir(walk2, child, tx));
    }
}

/// Walk `home` and build an index. Blocks; run it on a background thread.
pub fn build(home: &Path, limits: BuildLimits) -> Index {
    let started = Instant::now();
    let pool = match rayon::ThreadPoolBuilder::new()
        .num_threads(limits.threads.max(1))
        .thread_name(|i| format!("nf-index-{i}"))
        .build()
    {
        Ok(pool) => pool,
        Err(e) => {
            log::error!("can't start the index walker: {e}");
            return Index::from_entries::<&str>(home, &[]);
        }
    };
    let walk = Arc::new(Walk {
        pool,
        stop: AtomicBool::new(false),
    });
    let (tx, rx) = mpsc::channel::<Batch>();
    let root = Dir {
        path: home.to_path_buf(),
        rel: String::new(),
        name: String::new(),
        scope: Scope::Home,
    };
    let first = walk.clone();
    walk.pool.spawn(move || walk_dir(first, root, tx));

    let mut entries: Batch = Vec::new();
    let mut partial = false;
    loop {
        match rx.recv_timeout(Duration::from_millis(200)) {
            Ok(batch) => entries.extend(batch),
            Err(mpsc::RecvTimeoutError::Timeout) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
        if entries.len() >= limits.max_entries || started.elapsed() >= limits.max_time {
            entries.truncate(limits.max_entries);
            partial = true;
            break;
        }
    }
    // A partial walk winds down by itself: the stop flag ends it and the
    // pool's threads exit once their current directory read returns.
    walk.stop.store(true, Ordering::Relaxed);
    drop(rx);
    let walked = started.elapsed();
    let mut index = Index::from_entries(home, &entries);
    index.set_build_info(partial, walked);
    log::info!(
        "indexed {} entries in {:?}{}",
        index.len(),
        started.elapsed(),
        if partial { " (partial)" } else { "" }
    );
    index
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn touch(root: &Path, rel: &str) {
        let path = root.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, b"x").unwrap();
    }

    fn rels(index: &Index) -> Vec<String> {
        let mut v: Vec<String> = (0..index.len()).map(|i| index.rel(i).to_string()).collect();
        v.sort();
        v
    }

    #[test]
    fn rules() {
        assert_eq!(folder_rule(Scope::Normal, "x", "node_modules"), None);
        assert_eq!(folder_rule(Scope::Normal, "go", "pkg"), None);
        assert_eq!(
            folder_rule(Scope::Normal, "src", "pkg"),
            Some((true, Scope::Normal))
        );
        assert_eq!(
            folder_rule(Scope::Home, "", "Library"),
            Some((false, Scope::Library))
        );
        assert_eq!(folder_rule(Scope::Normal, "x", "Library"), None);
        assert_eq!(folder_rule(Scope::Library, "Library", "Caches"), None);
    }

    #[test]
    fn walks_with_the_skip_rules() {
        let home = tempfile::tempdir().unwrap();
        let root = home.path();
        touch(root, "Documents/plan.pdf");
        touch(root, "Documents/.secret/x.txt");
        touch(root, ".hidden.txt");
        touch(root, "code/node_modules/dep/index.js");
        touch(root, "code/app/src/lib.rs");
        touch(root, "go/pkg/mod/x.go");
        touch(root, "src/pkg/y.go");
        touch(root, "Library/Caches/junk.bin");
        touch(root, "Library/CloudStorage/Dropbox/a.txt");
        touch(root, "Library/Mobile Documents/com~apple~CloudDocs/b.txt");
        touch(root, "Library/Mobile Documents/com~apple~Pages/c.txt");
        touch(root, "x/Library/d.txt");
        let index = build(
            root,
            BuildLimits {
                threads: 2,
                ..Default::default()
            },
        );
        assert!(!index.is_partial());
        assert_eq!(
            rels(&index),
            vec![
                "Documents",
                "Documents/plan.pdf",
                "Library/CloudStorage",
                "Library/CloudStorage/Dropbox",
                "Library/CloudStorage/Dropbox/a.txt",
                "Library/Mobile Documents/com~apple~CloudDocs",
                "Library/Mobile Documents/com~apple~CloudDocs/b.txt",
                "code",
                "code/app",
                "code/app/src",
                "code/app/src/lib.rs",
                "go",
                "src",
                "src/pkg",
                "src/pkg/y.go",
                "x",
            ]
        );
    }

    #[test]
    fn entry_limit_marks_partial() {
        let home = tempfile::tempdir().unwrap();
        for i in 0..50 {
            touch(home.path(), &format!("f{i}.txt"));
        }
        let index = build(
            home.path(),
            BuildLimits {
                max_entries: 10,
                threads: 2,
                ..Default::default()
            },
        );
        assert!(index.is_partial());
        assert_eq!(index.len(), 10);
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_are_not_followed() {
        let home = tempfile::tempdir().unwrap();
        touch(home.path(), "real/a.txt");
        std::os::unix::fs::symlink(home.path().join("real"), home.path().join("loop")).unwrap();
        std::os::unix::fs::symlink(home.path(), home.path().join("real/up")).unwrap();
        let index = build(
            home.path(),
            BuildLimits {
                threads: 2,
                ..Default::default()
            },
        );
        assert_eq!(rels(&index), vec!["loop", "real", "real/a.txt", "real/up"]);
        let link = (0..index.len()).find(|&i| index.rel(i) == "loop").unwrap();
        assert!(!index.is_dir(link));
    }
}
