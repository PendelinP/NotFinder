//! Volume facts from `statfs`: free and total space, whether a volume is
//! local (Devices) or a network share (Servers), and whether a path is the
//! root of its volume.
//!
//! Calls touch the file system and can stall on a dead network share: call
//! these off the UI thread, unless they say that they don't block.

use std::ffi::{CStr, CString};
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

/// What `statfs` reports about the volume that holds a path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpaceInfo {
    /// Total size of the volume in bytes.
    pub total: u64,
    /// Bytes available to the user (what `df` shows as "Avail").
    pub available: u64,
    /// The volume is local (internal or external disk, disk image) rather
    /// than a network share (`MNT_LOCAL`).
    pub is_local: bool,
    /// Read-only volume (`MNT_RDONLY`), such as the sealed system volume.
    pub read_only: bool,
    /// Where the volume is mounted (`/` for the boot volume).
    pub mount_point: PathBuf,
    /// File system type, such as `apfs`, `msdos`, `smbfs`.
    pub fs_type: String,
}

/// `statfs` for `path`.
pub fn space_info(path: &Path) -> io::Result<SpaceInfo> {
    let cpath = CString::new(path.as_os_str().as_bytes())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "path contains a NUL byte"))?;
    // SAFETY: `cpath` is NUL-terminated and `buf` is a valid out-parameter.
    let mut buf: libc::statfs = unsafe { std::mem::zeroed() };
    let rc = unsafe { libc::statfs(cpath.as_ptr(), &mut buf) };
    if rc != 0 {
        return Err(io::Error::last_os_error());
    }
    let block = buf.f_bsize as u64;
    // SAFETY: statfs fills these fixed-size arrays with NUL-terminated strings.
    let mount_point = unsafe { CStr::from_ptr(buf.f_mntonname.as_ptr()) };
    let fs_type = unsafe { CStr::from_ptr(buf.f_fstypename.as_ptr()) };
    Ok(SpaceInfo {
        total: buf.f_blocks.saturating_mul(block),
        available: buf.f_bavail.saturating_mul(block),
        is_local: buf.f_flags & libc::MNT_LOCAL as u32 != 0,
        read_only: buf.f_flags & libc::MNT_RDONLY as u32 != 0,
        mount_point: PathBuf::from(std::ffi::OsStr::from_bytes(mount_point.to_bytes())),
        fs_type: fs_type.to_string_lossy().into_owned(),
    })
}

/// Every mount point with its `MNT_*` flags. Answers from what the system
/// already knows (`MNT_NOWAIT`), so a drive or share that stopped answering
/// doesn't hold it up.
fn mounts() -> Vec<(PathBuf, u32)> {
    // SAFETY: a null buffer asks for the number of mounts only.
    let count = unsafe { libc::getfsstat(std::ptr::null_mut(), 0, libc::MNT_NOWAIT) };
    let Ok(count) = usize::try_from(count) else {
        return Vec::new();
    };
    // A few spare slots for drives mounted meanwhile.
    // SAFETY: all-zero bytes are a valid `statfs`.
    let mut mounts: Vec<libc::statfs> = vec![unsafe { std::mem::zeroed() }; count + 8];
    let bytes = std::mem::size_of_val(mounts.as_slice()) as libc::c_int;
    // SAFETY: the buffer is `bytes` long.
    let filled = unsafe { libc::getfsstat(mounts.as_mut_ptr(), bytes, libc::MNT_NOWAIT) };
    mounts.truncate(usize::try_from(filled).unwrap_or(0));
    mounts
        .iter()
        .map(|m| {
            // SAFETY: getfsstat fills the array with a NUL-terminated string.
            let path = unsafe { CStr::from_ptr(m.f_mntonname.as_ptr()) };
            let path = PathBuf::from(std::ffi::OsStr::from_bytes(path.to_bytes()));
            (path, m.f_flags)
        })
        .collect()
}

/// The [`mounts`] directly under `/Volumes`.
fn mounts_in_volumes() -> Vec<(PathBuf, u32)> {
    let mut mounts = mounts();
    mounts.retain(|(path, _)| path.parent() == Some(Path::new("/Volumes")));
    mounts
}

/// Takes the drives out of `paths`: disks, disk images and network shares,
/// each at the folder it is mounted at. Returns them and the rest. Doesn't
/// block, also not on a drive that stopped answering.
pub fn split_off_drives(paths: Vec<PathBuf>) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let mounts = mounts();
    paths
        .into_iter()
        .partition(|path| mounts.iter().any(|(mount, _)| mount == path))
}

/// The mount points of the local drives under `/Volumes` (external disks,
/// USB sticks, disk images) that can be written to and that Finder shows.
/// Doesn't block on a drive that stopped answering.
pub fn local_drives() -> Vec<PathBuf> {
    let skip = (libc::MNT_RDONLY | libc::MNT_DONTBROWSE) as u32;
    mounts_in_volumes()
        .into_iter()
        .filter(|(_, flags)| flags & libc::MNT_LOCAL as u32 != 0 && flags & skip == 0)
        .map(|(path, _)| path)
        .collect()
}

/// The mount points under `/Volumes` that Finder doesn't show (`nobrowse`:
/// the Recovery volume, installer images, simulator runtimes, ...).
/// Doesn't block on a drive that stopped answering.
pub fn hidden_volumes() -> Vec<PathBuf> {
    mounts_in_volumes()
        .into_iter()
        .filter(|(_, flags)| flags & libc::MNT_DONTBROWSE as u32 != 0)
        .map(|(path, _)| path)
        .collect()
}

/// Whether `path` is the root of a drive as the user sees it: `/` (the boot
/// volume, even though the data volume is mounted elsewhere) or a mount
/// point under `/Volumes`.
pub fn is_volume_root(path: &Path) -> bool {
    if path == Path::new("/") {
        return true;
    }
    if path.parent() != Some(Path::new("/Volumes")) {
        return false;
    }
    match space_info(path) {
        Ok(info) => info.mount_point == path,
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_drives_are_mounts_below_volumes() {
        // Which ones depends on the Mac; the boot disk is never one.
        for drive in local_drives() {
            assert_eq!(drive.parent(), Some(Path::new("/Volumes")));
            assert!(space_info(&drive).unwrap().is_local);
            assert!(!hidden_volumes().contains(&drive));
        }
    }

    #[test]
    fn root_is_a_local_volume_with_space() {
        let info = space_info(Path::new("/")).expect("statfs /");
        assert!(info.total > 0);
        assert!(info.available <= info.total);
        assert!(info.is_local);
        assert_eq!(info.mount_point, Path::new("/"));
    }

    #[test]
    fn volume_roots() {
        assert!(is_volume_root(Path::new("/")));
        assert!(!is_volume_root(Path::new("/Users")));
        assert!(!is_volume_root(Path::new("/Volumes/does-not-exist-nf")));
        assert!(space_info(Path::new("/does/not/exist/nf")).is_err());
    }
}
