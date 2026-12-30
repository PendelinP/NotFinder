//! Removing items for good: Delete Immediately (spec 20) and the engine's
//! own staging items.
//!
//! Everything here blocks; call it from a background thread.

use std::io;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

use nf_i18n::tf;

use super::sys::{flags_lock, unlock, Identity};

/// Remove `path` and everything in it, even folders that have become
/// read-only (they get owner permissions back first). Never follows
/// symlinks. Used to clean up staging items and for Delete Immediately.
/// Drives and what is on them stay, also those mounted somewhere in `path`:
/// they fail with a message (issue #117).
pub fn remove_tree(path: &Path) -> io::Result<()> {
    remove_tree_with(path, None, &mut LockedItems::Fail)
}

/// [`remove_tree`], except that locked items (Finder's Locked, the
/// `uchg` flag) and everything in a locked folder stay: their paths are
/// added to `locked`, and the folders that still hold them stay too.
pub fn remove_tree_except_locked(path: &Path, locked: &mut Vec<PathBuf>) -> io::Result<()> {
    remove_tree_with(path, None, &mut LockedItems::Keep(locked))
}

/// [`remove_tree`] that unlocks locked items first. Only for items the
/// user agreed to delete although they are locked.
pub fn remove_tree_unlocking(path: &Path) -> io::Result<()> {
    remove_tree_with(path, None, &mut LockedItems::Unlock)
}

/// What [`remove_tree_with`] does with a locked item.
enum LockedItems<'a> {
    /// Try to delete it anyway (and fail).
    Fail,
    Keep(&'a mut Vec<PathBuf>),
    Unlock,
}

impl LockedItems<'_> {
    fn kept(&self) -> usize {
        match self {
            LockedItems::Keep(list) => list.len(),
            LockedItems::Fail | LockedItems::Unlock => 0,
        }
    }
}

/// `parent_dev` is the device of the folder `path` was found in.
fn remove_tree_with(
    path: &Path,
    parent_dev: Option<u64>,
    locked: &mut LockedItems,
) -> io::Result<()> {
    let meta = std::fs::symlink_metadata(path)?;
    // Only the first item on another device can be a drive.
    if meta.is_dir() && parent_dev != Some(meta.dev()) && is_drive(path, &meta)? {
        let name = crate::entry::display_name(path);
        return Err(io::Error::other(tf!("“{name}” is a drive; eject it first")));
    }
    if flags_lock(&meta) {
        match locked {
            LockedItems::Keep(list) => {
                list.push(path.to_path_buf());
                return Ok(());
            }
            LockedItems::Unlock => unlock(path)?,
            LockedItems::Fail => {}
        }
    }
    if !meta.is_dir() {
        return std::fs::remove_file(path);
    }
    if meta.permissions().mode() & 0o700 != 0o700 {
        let mode = meta.permissions().mode() | 0o700;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))?;
    }
    let kept_before = locked.kept();
    let mut first_error = None;
    for child in std::fs::read_dir(path)? {
        let child = child?;
        if let Err(e) = remove_child(&child.path(), meta.dev(), locked) {
            first_error.get_or_insert(e);
        }
    }
    match first_error {
        Some(e) => Err(e),
        None if locked.kept() > kept_before => Ok(()),
        None => std::fs::remove_dir(path),
    }
}

/// [`remove_tree_with`] for something that was found in a folder. It may be
/// gone by now: disks without extended attributes, such as exFAT, keep them
/// in a "._" file that disappears together with the file it belongs to.
fn remove_child(path: &Path, parent_dev: u64, locked: &mut LockedItems) -> io::Result<()> {
    match remove_tree_with(path, Some(parent_dev), locked) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

/// Whether the folder `path` is where a drive, a disk image or a network
/// share is mounted. Compares the folders, not their paths, which can be
/// written in several ways.
fn is_drive(path: &Path, meta: &std::fs::Metadata) -> io::Result<bool> {
    let mount_point = crate::space::space_info(path)?.mount_point;
    Ok(Identity::of(&mount_point)? == Identity::from_meta(meta))
}

#[cfg(test)]
#[path = "remove_tests.rs"]
mod tests;
