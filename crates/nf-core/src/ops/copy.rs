//! Copying one item (file, symlink or whole folder tree) into a hidden
//! staging name (spec 20 "Transfer engine guarantees"): clone the whole
//! tree on APFS when possible, otherwise copy file by file with `copyfile`
//! (clone flag, metadata and all dates kept), files of a folder in
//! parallel, a folder's own metadata and dates after its children.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, SystemTime};

use rayon::prelude::*;

use super::flush;
use super::naming;
use super::progress::{tree_bytes, CancelToken, Progress};
use super::remove::remove_tree;
use super::sys::{self, Snapshot};

/// Worker threads for copying the files of one folder in parallel
/// (small-file-heavy trees are latency-bound).
const COPY_THREADS: usize = 4;
/// Staging items older than this, whose process is gone, are swept.
const STALE_STAGING_AGE: Duration = Duration::from_secs(24 * 60 * 60);

fn pool() -> &'static rayon::ThreadPool {
    static POOL: OnceLock<rayon::ThreadPool> = OnceLock::new();
    POOL.get_or_init(|| {
        rayon::ThreadPoolBuilder::new()
            .num_threads(COPY_THREADS)
            .thread_name(|i| format!("nf-copy-{i}"))
            .build()
            .expect("copy thread pool")
    })
}

/// How a copy is made.
pub(crate) struct CopyContext<'a> {
    pub progress: &'a Progress,
    pub cancel: &'a CancelToken,
    /// Flush every written file and folder, never clone (cross-volume
    /// moves, where the copy must be on the medium before sources go).
    pub flush: bool,
    /// Records what every copied source looked like when it was read.
    pub record: Option<&'a Mutex<Vec<(PathBuf, Snapshot)>>>,
    /// Sockets, FIFOs and device files that were left out.
    pub skipped_special: &'a AtomicUsize,
}

pub(crate) fn cancelled() -> io::Error {
    io::Error::new(io::ErrorKind::Interrupted, "cancelled")
}

/// Copy `src` (a final symlink is not followed) to `dst`, which must not
/// exist. On failure the caller removes `dst`.
pub(crate) fn copy_item(src: &Path, dst: &Path, ctx: &CopyContext) -> io::Result<()> {
    let meta = fs::symlink_metadata(src)?;
    if ctx.cancel.is_cancelled() {
        return Err(cancelled());
    }
    if !ctx.flush && ctx.record.is_none() && (meta.is_dir() || meta.is_file()) {
        match sys::clone(src, dst) {
            Ok(()) => {
                if meta.is_dir() {
                    // Cloned folders get "now" as their dates.
                    restore_dir_times(src, dst);
                }
                ctx.progress.add_done(tree_bytes(dst));
                return Ok(());
            }
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => return Err(e),
            Err(e) => {
                if !sys::clone_unsupported(&e) {
                    log::debug!("clone of {} failed ({e}); copying instead", src.display());
                }
                if sys::exists(dst) {
                    remove_tree(dst)?;
                }
            }
        }
    }
    copy_node(src, dst, &meta, ctx)
}

fn copy_node(src: &Path, dst: &Path, meta: &fs::Metadata, ctx: &CopyContext) -> io::Result<()> {
    if ctx.cancel.is_cancelled() {
        return Err(cancelled());
    }
    let file_type = meta.file_type();
    let is_special = !(file_type.is_symlink() || file_type.is_file() || file_type.is_dir());
    if is_special {
        ctx.skipped_special.fetch_add(1, Ordering::Relaxed);
        return Ok(());
    }
    if let Some(record) = ctx.record {
        record
            .lock()
            .expect("record lock")
            .push((src.to_path_buf(), Snapshot::from_meta(meta)));
    }
    if !file_type.is_dir() {
        let reported = sys::copy_file(src, dst, &mut |bytes| {
            ctx.progress.add_done(bytes);
            !ctx.cancel.is_cancelled()
        })?;
        sys::set_created(dst, meta);
        if file_type.is_file() {
            ctx.progress.add_done(meta.len().saturating_sub(reported));
            if ctx.flush {
                flush::fsync(dst)?;
            }
        }
        return Ok(());
    }

    // Owner-writable while the children are written; the real mode comes
    // with the folder's metadata afterwards.
    {
        use std::os::unix::fs::DirBuilderExt;
        fs::DirBuilder::new().mode(0o700).create(dst)?;
    }
    let mut files = Vec::new();
    let mut dirs = Vec::new();
    for child in fs::read_dir(src)? {
        let child = child?;
        let child_meta = fs::symlink_metadata(child.path())?;
        if child_meta.is_dir() {
            dirs.push((child.path(), child.file_name(), child_meta));
        } else {
            files.push((child.path(), child.file_name(), child_meta));
        }
    }
    pool().install(|| {
        files.par_iter().try_for_each(|(path, name, child_meta)| {
            copy_node(path, &dst.join(name), child_meta, ctx)
        })
    })?;
    for (path, name, child_meta) in &dirs {
        copy_node(path, &dst.join(name), child_meta, ctx)?;
    }
    if ctx.flush {
        flush::fsync(dst)?;
    }
    sys::copy_dir_metadata(src, dst, meta)
}

/// Give every folder of a cloned tree the dates of its source folder,
/// children before parents.
fn restore_dir_times(src: &Path, dst: &Path) {
    let Ok(meta) = fs::symlink_metadata(src) else {
        return;
    };
    if !meta.is_dir() {
        return;
    }
    if let Ok(children) = fs::read_dir(dst) {
        for child in children.flatten() {
            if child.file_type().is_ok_and(|t| t.is_dir()) {
                restore_dir_times(&src.join(child.file_name()), &child.path());
            }
        }
    }
    if let Err(e) = sys::set_times(dst, &meta) {
        log::debug!("can't restore the dates of {}: {e}", dst.display());
    }
    sys::set_created(dst, &meta);
}

/// Remove staging items in `dir` that are more than a day old (by
/// status-change time) and whose creating process no longer runs.
/// Staging items of live processes are never touched.
pub(crate) fn sweep_stale_staging(dir: &Path) {
    use std::os::unix::fs::MetadataExt;
    let Ok(children) = fs::read_dir(dir) else {
        return;
    };
    let now = SystemTime::now();
    for child in children.flatten() {
        let name = child.file_name().to_string_lossy().into_owned();
        let Some(pid) = naming::staging_pid(&name) else {
            continue;
        };
        if pid == std::process::id() || sys::pid_alive(pid) {
            continue;
        }
        let Ok(meta) = fs::symlink_metadata(child.path()) else {
            continue;
        };
        let changed = SystemTime::UNIX_EPOCH + Duration::from_secs(meta.ctime().max(0) as u64);
        if now.duration_since(changed).unwrap_or_default() > STALE_STAGING_AGE {
            log::info!("removing stale staging item {}", child.path().display());
            if let Err(e) = remove_tree(&child.path()) {
                log::warn!("can't remove {}: {e}", child.path().display());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{MetadataExt, PermissionsExt};

    fn ctx<'a>(
        progress: &'a Progress,
        cancel: &'a CancelToken,
        skipped: &'a AtomicUsize,
        flush: bool,
    ) -> CopyContext<'a> {
        CopyContext {
            progress,
            cancel,
            flush,
            record: None,
            skipped_special: skipped,
        }
    }

    fn sample_tree(root: &Path) {
        fs::create_dir_all(root.join("sub/deeper")).unwrap();
        fs::write(root.join("a.txt"), "alpha").unwrap();
        fs::write(root.join("sub/b.txt"), "beta").unwrap();
        fs::write(root.join("sub/deeper/c.txt"), "gamma").unwrap();
        std::os::unix::fs::symlink("a.txt", root.join("link")).unwrap();
    }

    fn check_tree(root: &Path) {
        assert_eq!(fs::read_to_string(root.join("a.txt")).unwrap(), "alpha");
        assert_eq!(
            fs::read_to_string(root.join("sub/deeper/c.txt")).unwrap(),
            "gamma"
        );
        let link = fs::symlink_metadata(root.join("link")).unwrap();
        assert!(link.file_type().is_symlink());
        assert_eq!(
            fs::read_link(root.join("link")).unwrap(),
            Path::new("a.txt")
        );
    }

    #[test]
    fn clones_and_copies_trees_with_dates() {
        for flush in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            let src = dir.path().join("src");
            sample_tree(&src);
            let old = filetime_of(&src.join("sub"));
            let (p, c, s) = (
                Progress::default(),
                CancelToken::default(),
                AtomicUsize::new(0),
            );
            let dst = dir.path().join("dst");
            copy_item(&src, &dst, &ctx(&p, &c, &s, flush)).unwrap();
            check_tree(&dst);
            assert_eq!(filetime_of(&dst.join("sub")), old, "flush={flush}");
            assert_eq!(p.snapshot().done, 14);
        }
    }

    #[test]
    fn copies_keep_the_creation_date() {
        use std::os::macos::fs::MetadataExt as _;
        let created = |path: &Path| {
            let m = fs::symlink_metadata(path).unwrap();
            (m.st_birthtime(), m.st_birthtime_nsec())
        };
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("src");
        sample_tree(&src);
        let locked = |root: &Path, on: bool| {
            let path = sys::c_path(&root.join("sub/b.txt")).unwrap();
            let flags = if on { libc::UF_IMMUTABLE } else { 0 };
            // SAFETY: a valid path.
            assert_eq!(unsafe { libc::chflags(path.as_ptr(), flags) }, 0);
        };
        // Created long before they were last changed.
        let names = ["", "a.txt", "link", "sub", "sub/b.txt", "sub/deeper"];
        for (i, name) in names.iter().enumerate() {
            let old = 1_500_000_000 + i as i64;
            sys::set_created_raw(
                &src.join(name),
                libc::timespec {
                    tv_sec: old,
                    tv_nsec: 5,
                },
            )
            .unwrap();
            assert_eq!(created(&src.join(name)), (old, 5));
        }
        locked(&src, true);
        // Cloned, and copied file by file as to another disk.
        for flush in [false, true] {
            let (p, c, s) = (
                Progress::default(),
                CancelToken::default(),
                AtomicUsize::new(0),
            );
            let dst = dir.path().join(format!("dst-{flush}"));
            copy_item(&src, &dst, &ctx(&p, &c, &s, flush)).unwrap();
            for name in names {
                let (from, to) = (src.join(name), dst.join(name));
                assert_eq!(created(&to), created(&from), "{name} flush={flush}");
                assert_eq!(filetime_of(&to), filetime_of(&from), "{name}");
            }
            // The copy of a locked file is still locked.
            let copy = fs::symlink_metadata(dst.join("sub/b.txt")).unwrap();
            assert_ne!(copy.st_flags() & libc::UF_IMMUTABLE, 0);
            locked(&dst, false);
        }
        locked(&src, false);
    }

    fn filetime_of(path: &Path) -> (i64, i64) {
        let m = fs::symlink_metadata(path).unwrap();
        (m.mtime(), m.mtime_nsec())
    }

    #[test]
    fn read_only_folders_keep_their_mode() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("ro");
        fs::create_dir(&src).unwrap();
        fs::write(src.join("f"), "x").unwrap();
        fs::set_permissions(&src, fs::Permissions::from_mode(0o555)).unwrap();
        let (p, c, s) = (
            Progress::default(),
            CancelToken::default(),
            AtomicUsize::new(0),
        );
        let dst = dir.path().join("copy");
        copy_item(&src, &dst, &ctx(&p, &c, &s, true)).unwrap();
        assert_eq!(
            fs::metadata(&dst).unwrap().permissions().mode() & 0o777,
            0o555
        );
        assert_eq!(fs::read_to_string(dst.join("f")).unwrap(), "x");
        remove_tree(&dst).unwrap();
        fs::set_permissions(&src, fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[test]
    fn cancelled_copies_stop() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("src");
        sample_tree(&src);
        let (p, c, s) = (
            Progress::default(),
            CancelToken::default(),
            AtomicUsize::new(0),
        );
        c.cancel();
        let err = copy_item(&src, &dir.path().join("dst"), &ctx(&p, &c, &s, true)).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::Interrupted);
    }

    #[test]
    fn records_sources_and_skips_specials() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("src");
        sample_tree(&src);
        let fifo = sys::c_path(&src.join("pipe")).unwrap();
        // SAFETY: a valid path.
        assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o644) }, 0);
        let (p, c, s) = (
            Progress::default(),
            CancelToken::default(),
            AtomicUsize::new(0),
        );
        let record = Mutex::new(Vec::new());
        let context = CopyContext {
            record: Some(&record),
            ..ctx(&p, &c, &s, true)
        };
        copy_item(&src, &dir.path().join("dst"), &context).unwrap();
        assert_eq!(s.load(Ordering::Relaxed), 1);
        assert_eq!(record.lock().unwrap().len(), 7);
        assert!(!dir.path().join("dst/pipe").exists());
    }

    #[test]
    fn stale_staging_of_dead_processes_is_swept() {
        let dir = tempfile::tempdir().unwrap();
        let mine = dir.path().join(naming::staging_name("mine"));
        fs::create_dir(&mine).unwrap();
        // A staging item of a process that doesn't exist, but it is fresh.
        let fresh = dir.path().join(".nf-staging-999999-1-x");
        fs::write(&fresh, "").unwrap();
        sweep_stale_staging(dir.path());
        assert!(mine.exists() && fresh.exists());
    }
}
