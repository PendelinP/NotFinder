//! What the folder picker lists: the visible subfolders of a folder (and
//! in file mode its files of the wanted types), and the places on its
//! left. Reads the disk; call `items` and `has_items` off the UI thread.

use std::path::{Path, PathBuf};

/// A place on the picker's left.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub label: String,
    pub path: PathBuf,
}

/// A row on the picker's right.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub name: String,
    pub is_dir: bool,
}

/// The folders in `dir` a person would open (not hidden, not packages,
/// links to folders included), then its files whose extension is one of
/// `extensions` (lower case; none lists no files). Each part sorted by
/// name, case ignored.
pub fn items(dir: &Path, extensions: &[&str]) -> Vec<Item> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut items: Vec<Item> = entries
        .flatten()
        .filter_map(|entry| item(&entry, extensions))
        .collect();
    items.sort_by_cached_key(|item| (!item.is_dir, item.name.to_lowercase()));
    items
}

/// Whether `items` would list anything in `dir`; stops at the first.
pub fn has_items(dir: &Path, extensions: &[&str]) -> bool {
    std::fs::read_dir(dir).is_ok_and(|entries| {
        entries
            .flatten()
            .any(|entry| item(&entry, extensions).is_some())
    })
}

fn item(entry: &std::fs::DirEntry, extensions: &[&str]) -> Option<Item> {
    let name = entry.file_name().to_string_lossy().into_owned();
    if name.starts_with('.') {
        return None;
    }
    let path = entry.path();
    let is_dir = path.is_dir() && !nf_core::package::is_package_dir(&path, &name);
    let wanted = is_dir || (path.is_file() && has_extension(&name, extensions));
    wanted.then_some(Item { name, is_dir })
}

fn has_extension(name: &str, extensions: &[&str]) -> bool {
    nf_core::entry::extension_of(name).is_some_and(|ext| extensions.contains(&ext.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scripts::testdir::TestDir;

    fn names(items: Vec<Item>) -> Vec<String> {
        items.into_iter().map(|item| item.name).collect()
    }

    fn tree() -> TestDir {
        let dir = TestDir::new("folder-picker");
        for folder in ["beta", "Alpha", ".hidden", "Tool.app"] {
            std::fs::create_dir(dir.path().join(folder)).unwrap();
        }
        for file in ["notes.txt", "B.PNG", "a.jpg", ".secret.png"] {
            std::fs::write(dir.path().join(file), "x").unwrap();
        }
        dir
    }

    #[test]
    fn lists_visible_folders_sorted_without_files_or_packages() {
        let dir = tree();
        assert_eq!(names(items(dir.path(), &[])), ["Alpha", "beta"]);
    }

    #[test]
    fn file_mode_adds_the_wanted_files_after_the_folders() {
        let dir = tree();
        let found = items(dir.path(), &["png", "jpg"]);
        assert_eq!(names(found.clone()), ["Alpha", "beta", "a.jpg", "B.PNG"]);
        assert!(!found[2].is_dir && found[1].is_dir);
    }

    #[test]
    fn an_unreadable_folder_lists_nothing() {
        assert!(items(Path::new("/no/such/folder"), &["png"]).is_empty());
        assert!(!has_items(Path::new("/no/such/folder"), &["png"]));
    }

    #[test]
    fn has_items_counts_only_what_would_be_listed() {
        let dir = TestDir::new("folder-picker-peek");
        std::fs::create_dir(dir.path().join(".hidden")).unwrap();
        std::fs::create_dir(dir.path().join("Tool.app")).unwrap();
        std::fs::write(dir.path().join("notes.txt"), "x").unwrap();
        assert!(!has_items(dir.path(), &[]));
        assert!(!has_items(dir.path(), &["png"]));
        assert!(has_items(dir.path(), &["txt"]));
        std::fs::create_dir(dir.path().join("Sub")).unwrap();
        assert!(has_items(dir.path(), &[]));
    }
}
