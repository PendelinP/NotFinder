//! A small virtual-file-system contract for locations that are not plain
//! local paths: SFTP servers (`nf-remote`) and Android phones over MTP
//! (`nf-mtp`).
//!
//! Every call is blocking. The UI runs them on a background executor and never
//! on the main thread. Paths are absolute, `/`-separated strings inside the
//! remote location (`/` is its root), never local `PathBuf`s.

use std::io;
use std::path::Path;
use std::time::SystemTime;

/// One item in a remote folder listing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VfsEntry {
    /// The item's own name (no slashes).
    pub name: String,
    pub is_dir: bool,
    /// Size in bytes; `None` for folders or when the remote doesn't say.
    pub size: Option<u64>,
    pub modified: Option<SystemTime>,
}

/// Reports transferred bytes. Called from the worker thread; keep it cheap.
pub type Progress<'a> = &'a (dyn Fn(u64) + Send + Sync);

/// What kind of remote a [`Vfs`] is. The UI uses it for icons and wording
/// (for example "Delete from Phone").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VfsKind {
    Sftp,
    Phone,
}

pub trait Vfs: Send + Sync {
    fn kind(&self) -> VfsKind;

    /// Human-readable name for tabs and the sidebar, e.g. "Pixel 8" or
    /// "deploy@example.com".
    fn display_name(&self) -> String;

    /// A URL-like string for the title strip, e.g. `sftp://user@host:22/srv`
    /// or `mtp://Pixel 8/Internal shared storage/DCIM`.
    fn display_url(&self, path: &str) -> String;

    /// List a folder. The order is unspecified; the UI sorts.
    fn list(&self, path: &str) -> io::Result<Vec<VfsEntry>>;

    /// Metadata for a single item.
    fn stat(&self, path: &str) -> io::Result<VfsEntry>;

    /// Copy a remote file or folder (recursively) into the local folder
    /// `local_dir`. Returns the local path of the placed item. Never
    /// overwrites: if the name is taken locally, fail with `AlreadyExists`.
    fn download(
        &self,
        path: &str,
        local_dir: &Path,
        progress: Progress<'_>,
    ) -> io::Result<std::path::PathBuf>;

    /// Copy a local file or folder (recursively) into the remote folder
    /// `remote_dir`. Returns the remote path of the placed item. Never
    /// overwrites: if the name is taken, fail with `AlreadyExists`.
    fn upload(&self, local: &Path, remote_dir: &str, progress: Progress<'_>) -> io::Result<String>;

    /// Create a folder `name` inside `parent`. Returns its path.
    fn create_dir(&self, parent: &str, name: &str) -> io::Result<String>;

    /// Create an empty file `name` inside `parent`. Returns its path.
    fn create_file(&self, parent: &str, name: &str) -> io::Result<String>;

    /// Rename an item in place (same folder). Returns the new path.
    fn rename(&self, path: &str, new_name: &str) -> io::Result<String>;

    /// Delete a file or a folder with everything in it. There is no trash on
    /// a remote, so the UI must confirm first.
    fn delete(&self, path: &str) -> io::Result<()>;
}

/// Join a remote folder path and a child name.
pub fn join(parent: &str, name: &str) -> String {
    if parent.ends_with('/') {
        format!("{parent}{name}")
    } else {
        format!("{parent}/{name}")
    }
}

/// The parent of a remote path (`/` stays `/`).
pub fn parent(path: &str) -> &str {
    let trimmed = path.trim_end_matches('/');
    match trimmed.rfind('/') {
        Some(0) | None => "/",
        Some(i) => &trimmed[..i],
    }
}

/// The last path component (empty for `/`).
pub fn file_name(path: &str) -> &str {
    path.trim_end_matches('/').rsplit('/').next().unwrap_or("")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn join_parent_and_name() {
        assert_eq!(join("/", "a"), "/a");
        assert_eq!(join("/a", "b"), "/a/b");
        assert_eq!(join("/a/", "b"), "/a/b");
        assert_eq!(parent("/a/b"), "/a");
        assert_eq!(parent("/a"), "/");
        assert_eq!(parent("/"), "/");
        assert_eq!(file_name("/a/b"), "b");
        assert_eq!(file_name("/"), "");
    }
}
