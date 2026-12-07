//! Mounted volumes: the boot volume plus everything in `/Volumes`.

use std::fs;
use std::path::{Path, PathBuf};

/// Name used for the boot volume when `/Volumes` has no link to `/`.
pub const DEFAULT_BOOT_NAME: &str = "Macintosh HD";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Volume {
    pub name: String,
    /// Mount point (`/` for the boot volume).
    pub path: PathBuf,
    pub is_boot: bool,
}

/// One raw item found in `/Volumes`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VolumesDirItem {
    pub name: String,
    /// The item is a symlink that resolves to `/` (the boot volume's alias).
    pub links_to_root: bool,
}

/// List mounted volumes. Blocks on the file system: call it off the UI thread.
pub fn list_volumes() -> Vec<Volume> {
    let root = Path::new("/Volumes");
    let items = match fs::read_dir(root) {
        Ok(read) => read
            .filter_map(|e| e.ok())
            .map(|e| {
                let path = e.path();
                let is_link = e.file_type().map(|t| t.is_symlink()).unwrap_or(false);
                let links_to_root = is_link && fs::canonicalize(&path).map(|p| p == Path::new("/")).unwrap_or(false);
                VolumesDirItem { name: e.file_name().to_string_lossy().into_owned(), links_to_root }
            })
            .collect(),
        Err(err) => {
            log::warn!("can't read /Volumes: {err}");
            Vec::new()
        }
    };
    volumes_from_items(root, items)
}

/// Turn the items of `/Volumes` into the volume list: the boot volume first
/// (named after its alias if there is one), then the others sorted by name.
/// Hidden items are skipped.
pub fn volumes_from_items(volumes_dir: &Path, items: Vec<VolumesDirItem>) -> Vec<Volume> {
    let boot_name = items
        .iter()
        .find(|i| i.links_to_root)
        .map(|i| i.name.clone())
        .unwrap_or_else(|| DEFAULT_BOOT_NAME.to_string());
    let mut others: Vec<Volume> = items
        .into_iter()
        .filter(|i| !i.links_to_root && !i.name.starts_with('.'))
        .map(|i| Volume { path: volumes_dir.join(&i.name), name: i.name, is_boot: false })
        .collect();
    others.sort_by(|a, b| crate::natural::natural_cmp(&a.name, &b.name));
    let mut all = vec![Volume { name: boot_name, path: PathBuf::from("/"), is_boot: true }];
    all.extend(others);
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str, links_to_root: bool) -> VolumesDirItem {
        VolumesDirItem { name: name.to_string(), links_to_root }
    }

    #[test]
    fn boot_volume_first_named_after_its_alias() {
        let vols = volumes_from_items(
            Path::new("/Volumes"),
            vec![item("USB Stick", false), item("Work SSD", true), item(".timemachine", false), item("Backup", false)],
        );
        let names: Vec<_> = vols.iter().map(|v| v.name.as_str()).collect();
        assert_eq!(names, vec!["Work SSD", "Backup", "USB Stick"]);
        assert!(vols[0].is_boot);
        assert_eq!(vols[0].path, PathBuf::from("/"));
        assert_eq!(vols[1].path, PathBuf::from("/Volumes/Backup"));
    }

    #[test]
    fn default_boot_name() {
        let vols = volumes_from_items(Path::new("/Volumes"), vec![]);
        assert_eq!(vols.len(), 1);
        assert_eq!(vols[0].name, DEFAULT_BOOT_NAME);
    }
}
