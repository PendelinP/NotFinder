//! Transfers that work with any [`Vfs`] (SFTP servers and phones).

use std::io;
use std::path::{Path, PathBuf};

use nf_core::vfs::{Progress, Vfs};

use crate::local;

/// Download `path` into `local_dir` under a free name: its own name, or
/// "photo 2.jpg", "photo 3.jpg", … when that is taken (Finder's keep-both
/// rule). Nothing in `local_dir` is ever replaced. Returns the local path.
///
/// [`Vfs::download`] refuses taken names, so the item is first downloaded
/// into a hidden folder next to its destination (same volume) and then
/// moved into place.
pub fn download_keep_both(
    vfs: &dyn Vfs,
    path: &str,
    local_dir: &Path,
    progress: Progress<'_>,
) -> io::Result<PathBuf> {
    let staging = local::temp_path(local_dir);
    std::fs::create_dir(&staging)?;
    let result = vfs.download(path, &staging, progress).and_then(|placed| {
        let name = placed
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| nf_core::vfs::file_name(path).to_string());
        let is_dir = placed
            .symlink_metadata()
            .map(|m| m.is_dir())
            .unwrap_or(false);
        local::place_keep_both(&placed, local_dir, &name, is_dir)
    });
    local::remove_partial(&staging);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use nf_core::vfs::{VfsEntry, VfsKind};

    /// A Vfs whose every item is a file holding its own path.
    struct Fake;

    impl Vfs for Fake {
        fn kind(&self) -> VfsKind {
            VfsKind::Sftp
        }
        fn display_name(&self) -> String {
            "fake".into()
        }
        fn display_url(&self, path: &str) -> String {
            format!("fake://{path}")
        }
        fn list(&self, _: &str) -> io::Result<Vec<VfsEntry>> {
            Ok(Vec::new())
        }
        fn stat(&self, _: &str) -> io::Result<VfsEntry> {
            Err(io::ErrorKind::Unsupported.into())
        }
        fn download(&self, path: &str, dir: &Path, progress: Progress<'_>) -> io::Result<PathBuf> {
            let dest = dir.join(nf_core::vfs::file_name(path));
            std::fs::write(&dest, path)?;
            progress(path.len() as u64);
            Ok(dest)
        }
        fn upload(&self, _: &Path, _: &str, _: Progress<'_>) -> io::Result<String> {
            Err(io::ErrorKind::Unsupported.into())
        }
        fn create_dir(&self, _: &str, _: &str) -> io::Result<String> {
            Err(io::ErrorKind::Unsupported.into())
        }
        fn create_file(&self, _: &str, _: &str) -> io::Result<String> {
            Err(io::ErrorKind::Unsupported.into())
        }
        fn rename(&self, _: &str, _: &str) -> io::Result<String> {
            Err(io::ErrorKind::Unsupported.into())
        }
        fn delete(&self, _: &str) -> io::Result<()> {
            Err(io::ErrorKind::Unsupported.into())
        }
    }

    #[test]
    fn downloads_next_to_existing_items() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("photo.jpg"), "mine").unwrap();
        let reported = std::sync::Mutex::new(0);
        let progress = |n: u64| *reported.lock().unwrap() = n;
        let placed = download_keep_both(&Fake, "/DCIM/photo.jpg", dir.path(), &progress).unwrap();
        assert_eq!(placed, dir.path().join("photo 2.jpg"));
        assert_eq!(std::fs::read_to_string(&placed).unwrap(), "/DCIM/photo.jpg");
        assert_eq!(
            std::fs::read_to_string(dir.path().join("photo.jpg")).unwrap(),
            "mine"
        );
        assert_eq!(*reported.lock().unwrap(), 15);
        // No staging folder is left behind.
        let names: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names.len(), 2, "{names:?}");
    }
}
