//! Which items can share one icon image.
//!
//! Rendering an icon is slow, so the app caches them. Most files look the
//! same as every other file with their extension, and most folders look like
//! every other folder. Some items have their own icon and are cached by
//! path: apps and other packages, folders with a system icon (Desktop,
//! Applications, volumes, ...), and anything with a custom icon.

use std::path::{Path, PathBuf};

use crate::entry::Entry;
use crate::places::has_special_folder_icon;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum IconKey {
    /// An item with its own icon.
    Path(PathBuf),
    /// A plain folder.
    Folder,
    /// A file with this lowercase extension.
    Extension(String),
    /// A file without an extension that has an execute bit.
    Executable,
    /// A file without an extension.
    Document,
    /// A computer on the network (spec 40 F34), by the model code it
    /// announces over Bonjour; empty for an unknown model.
    Computer(String),
}

/// The cache key for `entry`'s icon. `home` is the user's home folder.
pub fn icon_key(entry: &Entry, home: &Path) -> IconKey {
    if entry.has_custom_icon {
        return IconKey::Path(entry.path.clone());
    }
    // Apps have their own icons; other packages look like their document
    // type and share an icon per extension (spec 40 F23).
    if entry.is_package {
        return match entry.extension() {
            Some(ext) if !crate::package::has_own_icon(&ext) => IconKey::Extension(ext),
            _ => IconKey::Path(entry.path.clone()),
        };
    }
    if entry.is_dir {
        // Links to folders get the alias badge, so they are cached per path.
        if entry.is_symlink || has_special_folder_icon(&entry.path, home) {
            return IconKey::Path(entry.path.clone());
        }
        return IconKey::Folder;
    }
    match entry.extension() {
        Some(ext) => IconKey::Extension(ext),
        None if entry.is_executable() => IconKey::Executable,
        None => IconKey::Document,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(path: &str, is_dir: bool) -> Entry {
        let mut e = Entry::synthetic(path.rsplit('/').next().unwrap(), is_dir);
        e.path = PathBuf::from(path);
        e
    }

    #[test]
    fn files_share_by_extension() {
        let home = Path::new("/Users/me");
        assert_eq!(
            icon_key(&entry("/x/a.PDF", false), home),
            IconKey::Extension("pdf".into())
        );
        assert_eq!(
            icon_key(&entry("/x/README", false), home),
            IconKey::Document
        );
        let mut tool = entry("/x/tool", false);
        tool.mode = 0o755;
        assert_eq!(icon_key(&tool, home), IconKey::Executable);
    }

    #[test]
    fn pdfs_in_different_folders_share_an_icon() {
        let home = Path::new("/Users/me");
        assert_eq!(
            icon_key(&entry("/a/one.pdf", false), home),
            icon_key(&entry("/b/two.PDF", false), home)
        );
    }

    #[test]
    fn folders_share_unless_special() {
        let home = Path::new("/Users/me");
        assert_eq!(
            icon_key(&entry("/Users/me/Projects", true), home),
            IconKey::Folder
        );
        assert_eq!(
            icon_key(&entry("/Users/me/Downloads", true), home),
            IconKey::Path(PathBuf::from("/Users/me/Downloads"))
        );
    }

    #[test]
    fn packages_and_custom_icons_are_per_path() {
        let home = Path::new("/Users/me");
        let mut app = entry("/Applications/Safari.app", true);
        app.is_package = true;
        assert_eq!(
            icon_key(&app, home),
            IconKey::Path(PathBuf::from("/Applications/Safari.app"))
        );
        let mut other_app = entry("/Applications/Notes.app", true);
        other_app.is_package = true;
        assert_ne!(icon_key(&app, home), icon_key(&other_app, home));
        let mut doc = entry("/x/Report.pages", true);
        doc.is_package = true;
        assert_eq!(icon_key(&doc, home), IconKey::Extension("pages".into()));
        let mut custom = entry("/x/Pretty", true);
        custom.has_custom_icon = true;
        assert!(matches!(icon_key(&custom, home), IconKey::Path(_)));
    }
}
