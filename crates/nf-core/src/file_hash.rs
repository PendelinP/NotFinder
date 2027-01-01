//! The SHA-256 of files, to find out whether they have the same contents:
//! for Find Duplicates (spec 40 F29) and for comparing folders by contents
//! (spec 44).

use std::fs::{File, OpenOptions};
use std::io::{self, Read};
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::io::AsRawFd;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use sha2::{Digest as _, Sha256};

/// Bytes read per call.
const CHUNK: usize = 1024 * 1024;

pub(crate) type Digest = [u8; 32];

thread_local! {
    static BUFFER: std::cell::RefCell<Vec<u8>> = std::cell::RefCell::new(vec![0; CHUNK]);
}

fn open(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)
}

/// SHA-256 of the first `limit` bytes; with `to_end`, the file must end
/// there (it is hashed whole).
pub(crate) fn hash_file(
    path: &Path,
    limit: u64,
    to_end: bool,
    cancel: &AtomicBool,
) -> Option<Digest> {
    let mut file = open(path).ok()?;
    hash_from(&mut file, limit, to_end, cancel, &|_| {})
}

/// SHA-256 of a whole file of `len` bytes, read past the file cache.
/// `progress` hears about the bytes read; when the hash fails it is also
/// told the bytes left unread, so the file counts in full either way.
pub(crate) fn hash_whole(
    path: &Path,
    len: u64,
    cancel: &AtomicBool,
    progress: &(dyn Fn(u64) + Sync),
) -> Option<Digest> {
    let read = std::cell::Cell::new(0u64);
    let count = |n: u64| {
        read.set(read.get() + n);
        progress(n);
    };
    let digest = open(path)
        .ok()
        .and_then(|mut file| hash_open(&mut file, len, cancel, &count));
    if digest.is_none() {
        progress(len.saturating_sub(read.get()));
    }
    digest
}

/// SHA-256 of a file of `len` bytes that was just opened, read past the file
/// cache. `None` if it can't be read, has another length, or on `cancel`.
pub(crate) fn hash_open(
    file: &mut File,
    len: u64,
    cancel: &AtomicBool,
    progress: &dyn Fn(u64),
) -> Option<Digest> {
    // SAFETY: a valid descriptor; F_NOCACHE only changes caching.
    unsafe { libc::fcntl(file.as_raw_fd(), libc::F_NOCACHE, 1) };
    hash_from(file, len, true, cancel, progress)
}

fn hash_from(
    file: &mut File,
    limit: u64,
    to_end: bool,
    cancel: &AtomicBool,
    progress: &dyn Fn(u64),
) -> Option<Digest> {
    let mut hasher = Sha256::new();
    let mut left = limit;
    let complete = BUFFER.with(|buffer| {
        let mut buffer = buffer.borrow_mut();
        while left > 0 {
            if cancel.load(Ordering::Relaxed) {
                return false;
            }
            let want = buffer
                .len()
                .min(usize::try_from(left).unwrap_or(usize::MAX));
            match file.read(&mut buffer[..want]) {
                Ok(0) => return false, // Shorter than it was.
                Ok(n) => {
                    hasher.update(&buffer[..n]);
                    left -= n as u64;
                    progress(n as u64);
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(_) => return false,
            }
        }
        if to_end {
            // Longer than it was: not the file the walk measured.
            let mut probe = [0u8; 1];
            loop {
                match file.read(&mut probe) {
                    Ok(0) => break,
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                    _ => return false,
                }
            }
        }
        true
    });
    complete.then(|| hasher.finalize().into())
}
