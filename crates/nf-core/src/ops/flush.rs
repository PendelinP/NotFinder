//! Flushing a file or folder to the medium, as hard as its volume allows.
//! A move across volumes does this before it deletes the original.

use std::io;
use std::path::Path;

use super::sys::check;

/// True for errors that mean "this volume has no `F_FULLFSYNC`" (network
/// file systems such as `smbfs` answer `ENOTSUP`), as opposed to a real
/// failure to write the data, which must never be hidden.
fn full_fsync_unsupported(err: &io::Error) -> bool {
    matches!(
        err.raw_os_error(),
        Some(libc::ENOTSUP) | Some(libc::EINVAL) | Some(libc::ENOTTY) | Some(libc::ENOSYS)
    )
}

/// True for errors that mean "not through this handle": an SMB server with
/// Apple's full sync refuses to flush a handle that was opened without write
/// access. Only a read-only handle can get this answer for that reason.
fn flush_refused(err: &io::Error) -> bool {
    matches!(err.raw_os_error(), Some(libc::EACCES) | Some(libc::EPERM))
}

/// Flush `fd` as hard as its volume allows: `F_FULLFSYNC` (the data is on
/// the medium, not just in the drive's cache), and only where the volume
/// doesn't support that, or refuses it because `fd` isn't `writable`, POSIX
/// `fsync(2)`. Any other error is returned.
fn flush_fd(fd: std::os::fd::RawFd, writable: bool) -> io::Result<()> {
    loop {
        // SAFETY: `fd` is a valid open descriptor owned by the caller.
        if unsafe { libc::fcntl(fd, libc::F_FULLFSYNC) } == 0 {
            return Ok(());
        }
        // Read errno right away, before anything else can change it.
        let err = io::Error::last_os_error();
        if err.kind() == io::ErrorKind::Interrupted {
            continue;
        }
        if !may_fall_back(&err, writable) {
            return Err(err);
        }
        break;
    }
    loop {
        // SAFETY: as above.
        match check(unsafe { libc::fsync(fd) }) {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            other => return other,
        }
    }
}

/// Whether `fsync(2)` may stand in for an `F_FULLFSYNC` that failed.
fn may_fall_back(err: &io::Error, writable: bool) -> bool {
    full_fsync_unsupported(err) || (!writable && flush_refused(err))
}

/// Open `path` to flush it, for writing where possible (see
/// [`flush_refused`]). Folders and read-only or locked files can only be
/// opened for reading. The flag tells which one it was.
fn open_to_flush(path: &Path) -> io::Result<(std::fs::File, bool)> {
    // Without `create` or `truncate` this changes nothing in the file.
    match std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)
    {
        Ok(file) => Ok((file, true)),
        Err(_) => Ok((std::fs::File::open(path)?, false)),
    }
}

/// fsync a file or folder with a full flush where the volume supports it.
///
/// `File::sync_all()` would do `F_FULLFSYNC` only and fail with `ENOTSUP`
/// ("operation not supported") on network volumes such as `smbfs`, which
/// made every move onto an SMB share fail after the copy was written. On
/// shares that do support it, flushing a file opened read-only fails with
/// `EACCES` ("permission denied").
pub fn fsync(path: &Path) -> io::Result<()> {
    use std::os::fd::AsRawFd;
    let (file, writable) = open_to_flush(path)?;
    flush_fd(file.as_raw_fd(), writable)
}

/// A full barrier on `dir`: `F_FULLFSYNC` (data really on the medium),
/// falling back to `fsync(2)` where the volume doesn't support it.
pub fn full_fsync(dir: &Path) -> io::Result<()> {
    fsync(dir)
}

#[cfg(test)]
mod tests {
    use super::super::sys::{c_path, unlock, Snapshot};
    use super::*;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn only_missing_barrier_support_allows_the_fsync_fallback() {
        for code in [libc::ENOTSUP, libc::EINVAL, libc::ENOTTY, libc::ENOSYS] {
            assert!(full_fsync_unsupported(&io::Error::from_raw_os_error(code)));
        }
        // Real write failures must surface, never fall back.
        for code in [libc::EIO, libc::ENOSPC, libc::EACCES, libc::EBADF] {
            assert!(!full_fsync_unsupported(&io::Error::from_raw_os_error(code)));
        }
    }

    #[test]
    fn a_refused_flush_falls_back_only_on_a_read_only_handle() {
        for code in [libc::EACCES, libc::EPERM] {
            let err = io::Error::from_raw_os_error(code);
            assert!(may_fall_back(&err, false));
            assert!(!may_fall_back(&err, true));
        }
        for code in [libc::EIO, libc::ENOSPC, libc::EBADF] {
            let err = io::Error::from_raw_os_error(code);
            assert!(!may_fall_back(&err, false) && !may_fall_back(&err, true));
        }
        let unsupported = io::Error::from_raw_os_error(libc::ENOTSUP);
        assert!(may_fall_back(&unsupported, false) && may_fall_back(&unsupported, true));
    }

    #[test]
    fn files_are_opened_for_writing_to_flush_them() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.txt");
        fs::write(&file, "data").unwrap();
        let before = Snapshot::of(&file).unwrap();
        // SMB servers with full sync refuse a flush on a read-only handle.
        assert!(open_to_flush(&file).unwrap().1);
        fsync(&file).unwrap();
        // Flushing changes neither the content nor the dates.
        assert_eq!(Snapshot::of(&file).unwrap(), before);
        assert_eq!(fs::read_to_string(&file).unwrap(), "data");
        // What can't be opened for writing is still flushed.
        assert!(!open_to_flush(dir.path()).unwrap().1);
        fs::set_permissions(&file, fs::Permissions::from_mode(0o444)).unwrap();
        assert!(!open_to_flush(&file).unwrap().1);
        fsync(&file).unwrap();
        let locked = c_path(&file).unwrap();
        // SAFETY: a valid path.
        assert_eq!(
            unsafe { libc::chflags(locked.as_ptr(), libc::UF_IMMUTABLE) },
            0
        );
        assert!(!open_to_flush(&file).unwrap().1);
        fsync(&file).unwrap();
        unlock(&file).unwrap();
    }

    #[test]
    fn files_and_folders_can_be_flushed() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.txt");
        fs::write(&file, "data").unwrap();
        fsync(&file).unwrap();
        fsync(dir.path()).unwrap();
        full_fsync(dir.path()).unwrap();
        assert!(fsync(&dir.path().join("missing")).is_err());
    }
}
