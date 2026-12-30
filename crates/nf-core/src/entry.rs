//! One item in a folder listing.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use nf_i18n::tr;

/// A file, folder or link as shown in a listing.
///
/// Entries are produced on a background thread by [`crate::listing`] (local
/// folders) or converted from a [`crate::vfs::VfsEntry`] (remote locations).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// The item's own name, as shown to the user.
    pub name: String,
    /// Full path. For remote locations this is the remote path.
    pub path: PathBuf,
    /// True for folders, and for symlinks that point to a folder.
    pub is_dir: bool,
    pub is_symlink: bool,
    /// Dot files and items with the `UF_HIDDEN` flag.
    pub is_hidden: bool,
    /// A folder that behaves like a single file (`.app`, `.rtfd`, ...).
    pub is_package: bool,
    /// The item has a custom Finder icon (FinderInfo `kHasCustomIcon`).
    pub has_custom_icon: bool,
    /// Size in bytes. `None` for folders (until a size walk fills it in)
    /// and when unknown.
    pub size: Option<u64>,
    pub modified: Option<SystemTime>,
    pub created: Option<SystemTime>,
    /// When the item came into its folder (Finder's Date Added). `None` in
    /// the cheap first pass, for remote items and on disks that don't keep
    /// it.
    pub added: Option<SystemTime>,
    /// When the file was last opened (Spotlight's `kMDItemLastUsedDate`).
    /// Only Recents fills it in; folder listings leave it `None`.
    pub last_opened: Option<SystemTime>,
    /// Unix permission bits (`st_mode & 0o7777`), 0 when unknown.
    pub mode: u32,
    /// Human-readable kind ("Directory", "PNG Image", ...). Shared between
    /// entries of the same kind to keep large listings small.
    pub kind: Arc<str>,
    /// Date taken, dimensions, duration and pages (the metadata columns,
    /// spec 40 F30). `None` until read; listings fill it in on demand.
    pub media: Option<Arc<crate::media::MediaMeta>>,
    /// Finder tags in the order they were added (spec 40 F38). Empty in the
    /// cheap first pass and for remote items.
    pub tags: Vec<crate::tags::Tag>,
}

impl Entry {
    /// The lowercase extension of a file name, without the dot. Folders that
    /// are not packages have none.
    pub fn extension(&self) -> Option<String> {
        if self.is_dir && !self.is_package {
            return None;
        }
        extension_of(&self.name)
    }

    /// True for folders the user can navigate into (not packages).
    pub fn is_navigable_dir(&self) -> bool {
        self.is_dir && !self.is_package
    }

    /// True if any execute bit is set on a regular file.
    pub fn is_executable(&self) -> bool {
        !self.is_dir && self.mode & 0o111 != 0
    }

    /// A minimal entry for tests and synthetic rows.
    pub fn synthetic(name: &str, is_dir: bool) -> Self {
        Entry {
            name: name.to_string(),
            path: PathBuf::from("/").join(name),
            is_dir,
            is_symlink: false,
            is_hidden: name.starts_with('.'),
            is_package: false,
            has_custom_icon: false,
            size: if is_dir { None } else { Some(0) },
            modified: None,
            created: None,
            added: None,
            last_opened: None,
            mode: 0o644,
            kind: Arc::from(if is_dir {
                tr("Directory")
            } else {
                tr("Document")
            }),
            media: None,
            tags: Vec::new(),
        }
    }
}

/// The lowercase extension of `name` without the dot. Names like `.zshrc`
/// (a leading dot only) have no extension.
pub fn extension_of(name: &str) -> Option<String> {
    let dot = name.rfind('.')?;
    if dot == 0 || dot + 1 == name.len() {
        return None;
    }
    Some(name[dot + 1..].to_lowercase())
}

/// The display name of a path: its last component, or the path itself for
/// `/` and other roots.
pub fn display_name(path: &Path) -> String {
    match path.file_name() {
        Some(name) => name.to_string_lossy().into_owned(),
        None => path.to_string_lossy().into_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extensions() {
        assert_eq!(extension_of("a.TXT").as_deref(), Some("txt"));
        assert_eq!(extension_of("archive.tar.gz").as_deref(), Some("gz"));
        assert_eq!(extension_of(".zshrc"), None);
        assert_eq!(extension_of("README"), None);
        assert_eq!(extension_of("trailing."), None);
    }

    #[test]
    fn folders_have_no_extension_unless_package() {
        let mut e = Entry::synthetic("My.Folder", true);
        assert_eq!(e.extension(), None);
        e.is_package = true;
        assert_eq!(e.extension().as_deref(), Some("folder"));
    }

    #[test]
    fn display_names() {
        assert_eq!(display_name(Path::new("/Users/me/Documents")), "Documents");
        assert_eq!(display_name(Path::new("/")), "/");
    }

    #[test]
    fn executable_bits() {
        let mut e = Entry::synthetic("tool", false);
        assert!(!e.is_executable());
        e.mode = 0o755;
        assert!(e.is_executable());
    }
}
