//! Extended attributes of an item. An attribute it hasn't got, or a disk
//! that doesn't have any, is not an error. Everything here blocks.

use std::ffi::{c_int, CStr};
use std::io;
use std::path::Path;

use crate::ops::sys::c_path;

/// Whose attributes a symlink's are.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Links {
    /// Those of the item it leads to.
    Follow,
    /// The link's own.
    Keep,
}

impl Links {
    fn options(self) -> c_int {
        match self {
            Links::Follow => 0,
            Links::Keep => libc::XATTR_NOFOLLOW,
        }
    }
}

/// The attribute names of an item.
pub struct Names(Vec<u8>);

impl Names {
    pub fn has(&self, name: &CStr) -> bool {
        self.0.split(|&b| b == 0).any(|n| n == name.to_bytes())
    }
}

/// Which attributes the item has.
pub fn names(path: &Path, links: Links) -> io::Result<Names> {
    let path = c_path(path)?;
    // SAFETY: the path ends in NUL and `buf` has `buf.len()` bytes; an
    // empty one is passed as null, which asks for the size.
    let read = |buf: &mut [u8]| unsafe {
        let ptr = match buf.is_empty() {
            true => std::ptr::null_mut(),
            false => buf.as_mut_ptr().cast(),
        };
        libc::listxattr(path.as_ptr(), ptr, buf.len(), links.options())
    };
    read_all(read).map(|names| Names(names.unwrap_or_default()))
}

/// An attribute's value; `None` if the item hasn't got it.
pub fn get(path: &Path, name: &CStr, links: Links) -> io::Result<Option<Vec<u8>>> {
    let path = c_path(path)?;
    // SAFETY: both strings end in NUL; the buffer as in `names`.
    let read = |buf: &mut [u8]| unsafe {
        let ptr = match buf.is_empty() {
            true => std::ptr::null_mut(),
            false => buf.as_mut_ptr().cast(),
        };
        libc::getxattr(
            path.as_ptr(),
            name.as_ptr(),
            ptr,
            buf.len(),
            0,
            links.options(),
        )
    };
    read_all(read)
}

/// Call `read` with a buffer large enough for its answer. With an empty
/// buffer it answers the size.
fn read_all(read: impl Fn(&mut [u8]) -> isize) -> io::Result<Option<Vec<u8>>> {
    let mut buf = vec![0u8; 512];
    loop {
        let n = read(&mut buf);
        if n >= 0 {
            buf.truncate(n as usize);
            return Ok(Some(buf));
        }
        let err = io::Error::last_os_error();
        match err.raw_os_error() {
            Some(libc::ENOATTR) | Some(libc::ENOTSUP) => return Ok(None),
            Some(libc::ERANGE) => {
                // It may have grown or gone since: look again.
                let size = read(&mut []).max(0) as usize;
                buf.resize(size.max(buf.len() + 1), 0);
            }
            _ => return Err(err),
        }
    }
}

/// Set an attribute (a symlink's original gets it).
pub fn set(path: &Path, name: &CStr, value: &[u8]) -> io::Result<()> {
    let path = c_path(path)?;
    // SAFETY: both strings end in NUL and `value` has `value.len()` bytes.
    let rc = unsafe {
        libc::setxattr(
            path.as_ptr(),
            name.as_ptr(),
            value.as_ptr().cast(),
            value.len(),
            0,
            0,
        )
    };
    if rc == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

/// Take an attribute off (a symlink's original); not having it is fine.
pub fn remove(path: &Path, name: &CStr) -> io::Result<()> {
    let path = c_path(path)?;
    // SAFETY: both strings end in NUL.
    if unsafe { libc::removexattr(path.as_ptr(), name.as_ptr(), 0) } == 0 {
        return Ok(());
    }
    let err = io::Error::last_os_error();
    match err.raw_os_error() {
        Some(libc::ENOATTR) | Some(libc::ENOTSUP) => Ok(()),
        _ => Err(err),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::CString;

    #[test]
    fn names_values_and_what_is_not_there() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.txt");
        std::fs::write(&path, "x").unwrap();
        assert!(!names(&path, Links::Keep).unwrap().has(c"nf.a"));
        assert_eq!(get(&path, c"nf.a", Links::Keep).unwrap(), None);
        remove(&path, c"nf.a").unwrap();
        // More names and a longer value than the first buffer holds.
        let long = vec![7u8; 3000];
        for i in 0..100 {
            let name = CString::new(format!("nf.attribute.{i}")).unwrap();
            set(&path, &name, &long).unwrap();
        }
        let all = names(&path, Links::Keep).unwrap();
        assert!(all.has(c"nf.attribute.0") && all.has(c"nf.attribute.99"));
        assert!(!all.has(c"nf.attribute"));
        let value = get(&path, c"nf.attribute.50", Links::Follow).unwrap();
        assert_eq!(value, Some(long));
        let gone = names(&dir.path().join("gone"), Links::Keep).err().unwrap();
        assert_eq!(gone.kind(), io::ErrorKind::NotFound);
    }

    #[test]
    fn a_symlink_has_its_own_or_its_originals() {
        let dir = tempfile::tempdir().unwrap();
        let (path, link) = (dir.path().join("a.txt"), dir.path().join("link"));
        std::fs::write(&path, "x").unwrap();
        std::os::unix::fs::symlink(&path, &link).unwrap();
        set(&link, c"nf.a", b"1").unwrap();
        assert!(names(&path, Links::Keep).unwrap().has(c"nf.a"));
        assert!(names(&link, Links::Follow).unwrap().has(c"nf.a"));
        assert!(!names(&link, Links::Keep).unwrap().has(c"nf.a"));
    }
}
