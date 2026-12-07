//! Volume facts from `statfs`: free and total space, whether a volume is
//! local (Devices) or a network share (Servers), and whether a path is the
//! root of its volume.
//!
//! Every call touches the file system and can stall on a dead network share:
//! call these off the UI thread.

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
