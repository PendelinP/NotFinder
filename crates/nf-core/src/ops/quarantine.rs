//! The download protection of extracted files (spec 20 "Extract Here"):
//! what comes out of a downloaded archive is as untrusted as the archive,
//! so it gets the archive's `com.apple.quarantine` and Gatekeeper still
//! checks it. `tar` doesn't do this, and `ditto` changes the value: it drops
//! the app and the time of the download, and on some Macs it adds a flag
//! (#73). Blocking.

use std::ffi::CStr;
use std::fs::{self, Permissions};
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use crate::xattr::{self, Links};

const QUARANTINE: &CStr = c"com.apple.quarantine";

/// Give everything in `tree`, the folder itself included, the quarantine
/// of `archive`. Does nothing when the archive has none.
pub(super) fn pass_on(archive: &Path, tree: &Path) -> io::Result<()> {
    match xattr::get(archive, QUARANTINE, Links::Follow)? {
        Some(value) => mark(tree, &value),
        None => Ok(()),
    }
}

/// Symlinks are left out: opening one checks the file it leads to.
fn mark(path: &Path, value: &[u8]) -> io::Result<()> {
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_dir() && !meta.is_file() {
        return Ok(());
    }
    // Attributes can only be set on what its owner can write, and a folder
    // must be readable to go through it.
    let mode = meta.permissions().mode() & 0o7777;
    let needed = if meta.is_dir() { 0o700 } else { 0o200 };
    let locked = mode & needed != needed;
    if locked {
        fs::set_permissions(path, Permissions::from_mode(mode | needed))?;
    }
    let result = xattr::set(path, QUARANTINE, value).and_then(|()| {
        if meta.is_dir() {
            for child in fs::read_dir(path)? {
                mark(&child?.path(), value)?;
            }
        }
        Ok(())
    });
    if locked {
        fs::set_permissions(path, Permissions::from_mode(mode))?;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    const VALUE: &[u8] = b"0081;65000000;Safari;11111111-2222-3333-4444-555555555555";

    fn value(path: &Path) -> Option<Vec<u8>> {
        xattr::get(path, QUARANTINE, Links::Keep).unwrap()
    }

    #[test]
    fn reaches_everything_and_keeps_the_modes() {
        let dir = tempfile::tempdir().unwrap();
        let archive = dir.path().join("a.tar");
        fs::write(&archive, "x").unwrap();
        let tree = dir.path().join("tree");
        fs::create_dir_all(tree.join("closed")).unwrap();
        fs::write(tree.join("closed/read-only"), "x").unwrap();
        fs::write(tree.join("tool"), "x").unwrap();
        std::os::unix::fs::symlink("/etc/hosts", tree.join("link")).unwrap();
        let modes = [("closed/read-only", 0o444), ("tool", 0o4755), ("closed", 0)];
        for (name, mode) in modes {
            fs::set_permissions(tree.join(name), Permissions::from_mode(mode)).unwrap();
        }

        // Not a download: nothing is marked.
        pass_on(&archive, &tree).unwrap();
        assert_eq!(value(&tree.join("tool")), None);

        xattr::set(&archive, QUARANTINE, VALUE).unwrap();
        pass_on(&archive, &tree).unwrap();
        let mode = |name: &str| {
            let meta = fs::symlink_metadata(tree.join(name)).unwrap();
            meta.permissions().mode() & 0o7777
        };
        assert_eq!(mode("closed"), 0);
        assert_eq!(mode("tool"), 0o4755);
        fs::set_permissions(tree.join("closed"), Permissions::from_mode(0o755)).unwrap();
        assert_eq!(mode("closed/read-only"), 0o444);
        for name in ["", "tool", "closed", "closed/read-only"] {
            assert_eq!(value(&tree.join(name)).as_deref(), Some(VALUE), "{name}");
        }
        assert_eq!(value(&tree.join("link")), None);
    }
}
