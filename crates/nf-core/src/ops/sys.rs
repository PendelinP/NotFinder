//! Thin wrappers around the kernel primitives the engine relies on:
//! exclusive rename (`renamex_np` + `RENAME_EXCL`), `clonefile`,
//! `copyfile` with progress and cancellation, flushing, dates.
//!
//! Everything here blocks; call it from a background thread.

use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

use nf_i18n::{language, tr, Language};

/// `clonefile` flags (sys/clonefile.h).
const CLONE_NOFOLLOW: u32 = 0x0001;
/// Where macOS notes which app made an item. Only the system can change it.
const PROVENANCE: &[u8] = b"com.apple.provenance";

/// A path as a C string; an embedded NUL is rejected with a message.
pub fn c_path(path: &Path) -> io::Result<CString> {
    CString::new(path.as_os_str().as_bytes()).map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            tr("the path contains an invalid character"),
        )
    })
}

pub(super) fn check(rc: c_int) -> io::Result<()> {
    if rc == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

/// True if `path` exists (without following a final symlink).
pub fn exists(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok()
}

/// Rename `from` to `to`, failing with `AlreadyExists` instead of
/// replacing anything. Volumes without exclusive rename fall back to a
/// check-then-rename that still refuses a taken name.
pub fn rename_excl(from: &Path, to: &Path) -> io::Result<()> {
    let (f, t) = (c_path(from)?, c_path(to)?);
    // SAFETY: both arguments are valid NUL-terminated paths.
    let rc = unsafe { libc::renamex_np(f.as_ptr(), t.as_ptr(), libc::RENAME_EXCL) };
    if rc == 0 {
        return Ok(());
    }
    let err = io::Error::last_os_error();
    match err.raw_os_error() {
        Some(libc::ENOTSUP) | Some(libc::EINVAL) if !is_bad_target(from, to) => {
            if exists(to) {
                return Err(io::Error::from_raw_os_error(libc::EEXIST));
            }
            // SAFETY: as above.
            check(unsafe { libc::rename(f.as_ptr(), t.as_ptr()) })
        }
        _ => Err(err),
    }
}

/// `EINVAL` also means "a folder into itself"; never fall back then.
fn is_bad_target(from: &Path, to: &Path) -> bool {
    to.starts_with(from)
}

/// Exclusive rename that also works for a folder its owner can't write:
/// macOS refuses to rename such a folder, so the owner gets write
/// permission for the rename and the original mode is restored right
/// afterwards (Finder does the same).
pub fn rename_excl_any(from: &Path, to: &Path) -> io::Result<()> {
    match rename_excl(from, to) {
        Err(e) if e.raw_os_error() == Some(libc::EACCES) => {
            let meta = std::fs::symlink_metadata(from)?;
            let mode = meta.permissions().mode();
            if !meta.is_dir() || mode & 0o200 != 0 {
                return Err(e);
            }
            std::fs::set_permissions(from, std::fs::Permissions::from_mode(mode | 0o200))?;
            let result = rename_excl(from, to);
            let now = if result.is_ok() { to } else { from };
            let _ = std::fs::set_permissions(now, std::fs::Permissions::from_mode(mode));
            result
        }
        other => other,
    }
}

/// `clonefile` of a file or a whole folder tree (APFS). Never follows a
/// symlink at `from`; fails if `to` exists.
pub fn clone(from: &Path, to: &Path) -> io::Result<()> {
    let (f, t) = (c_path(from)?, c_path(to)?);
    // SAFETY: both arguments are valid NUL-terminated paths.
    check(unsafe { libc::clonefile(f.as_ptr(), t.as_ptr(), CLONE_NOFOLLOW) })
}

/// True for errors that mean "cloning isn't possible here, copy instead".
pub fn clone_unsupported(err: &io::Error) -> bool {
    matches!(
        err.raw_os_error(),
        Some(libc::EXDEV) | Some(libc::ENOTSUP) | Some(libc::EINVAL) | Some(libc::ENOSYS)
    )
}

struct CallbackContext<'a> {
    on_bytes: &'a mut dyn FnMut(u64) -> bool,
    reported: u64,
}

extern "C" fn copy_callback(
    what: c_int,
    stage: c_int,
    state: libc::copyfile_state_t,
    _src: *const c_char,
    _dst: *const c_char,
    ctx: *mut c_void,
) -> c_int {
    if what == libc::COPYFILE_COPY_DATA && stage == libc::COPYFILE_ERR {
        // "Continue" would repeat the failed write, on a full disk forever.
        // Quitting keeps `errno`, so `copyfile` returns the real error.
        return libc::COPYFILE_QUIT;
    }
    if what != libc::COPYFILE_COPY_DATA || stage != libc::COPYFILE_PROGRESS || ctx.is_null() {
        return libc::COPYFILE_CONTINUE;
    }
    // SAFETY: `ctx` is the `CallbackContext` passed by `copy_file`, alive for
    // the whole `copyfile` call; copyfile calls back on the same thread.
    let ctx = unsafe { &mut *(ctx as *mut CallbackContext) };
    let mut copied: libc::off_t = 0;
    // SAFETY: `state` is the live copyfile state; COPIED writes an off_t.
    unsafe {
        libc::copyfile_state_get(
            state,
            libc::COPYFILE_STATE_COPIED as u32,
            &mut copied as *mut libc::off_t as *mut c_void,
        )
    };
    let copied = copied.max(0) as u64;
    let delta = copied.saturating_sub(ctx.reported);
    ctx.reported = copied;
    if (ctx.on_bytes)(delta) {
        libc::COPYFILE_CONTINUE
    } else {
        libc::COPYFILE_QUIT
    }
}

/// Copy one file or symlink (not followed) to `to`, which must not exist,
/// with all metadata (extended attributes, ACLs, mode, flags, dates).
/// Clones where the volume allows it. `on_bytes` receives copied byte
/// deltas while data is copied and returns `false` to cancel (the error is
/// then `Interrupted`). Returns how many bytes were reported through
/// `on_bytes` (none after a clone), so the caller can count the rest.
pub fn copy_file(from: &Path, to: &Path, on_bytes: &mut dyn FnMut(u64) -> bool) -> io::Result<u64> {
    let (f, t) = (c_path(from)?, c_path(to)?);
    let mut ctx = CallbackContext {
        on_bytes,
        reported: 0,
    };
    // SAFETY: the state is freed below; the callback and its context stay
    // valid for the duration of the copyfile call.
    unsafe {
        let state = libc::copyfile_state_alloc();
        // The status callback is passed as the function pointer itself.
        let callback: extern "C" fn(
            c_int,
            c_int,
            libc::copyfile_state_t,
            *const c_char,
            *const c_char,
            *mut c_void,
        ) -> c_int = copy_callback;
        libc::copyfile_state_set(
            state,
            libc::COPYFILE_STATE_STATUS_CB as u32,
            callback as *const c_void,
        );
        libc::copyfile_state_set(
            state,
            libc::COPYFILE_STATE_STATUS_CTX as u32,
            &mut ctx as *mut CallbackContext as *const c_void,
        );
        let flags = libc::COPYFILE_METADATA
            | libc::COPYFILE_DATA
            | libc::COPYFILE_EXCL
            | libc::COPYFILE_NOFOLLOW
            | libc::COPYFILE_CLONE;
        let rc = libc::copyfile(f.as_ptr(), t.as_ptr(), state, flags);
        let err = (rc != 0).then(io::Error::last_os_error);
        libc::copyfile_state_free(state);
        match err {
            Some(e) if e.raw_os_error() == Some(libc::ECANCELED) => {
                Err(io::Error::new(io::ErrorKind::Interrupted, "cancelled"))
            }
            Some(e) => Err(e),
            None => Ok(ctx.reported),
        }
    }
}

/// Leaves `com.apple.provenance` out of a metadata copy.
extern "C" fn skip_provenance(
    what: c_int,
    stage: c_int,
    state: libc::copyfile_state_t,
    _src: *const c_char,
    _dst: *const c_char,
    _ctx: *mut c_void,
) -> c_int {
    if what != libc::COPYFILE_COPY_XATTR || stage != libc::COPYFILE_START {
        return libc::COPYFILE_CONTINUE;
    }
    let mut name: *const c_char = std::ptr::null();
    // SAFETY: `state` is the live copyfile state; XATTRNAME writes a pointer
    // to a string that lives until the callback returns.
    let is_provenance = unsafe {
        libc::copyfile_state_get(
            state,
            libc::COPYFILE_STATE_XATTRNAME as u32,
            &mut name as *mut *const c_char as *mut c_void,
        ) == 0
            && !name.is_null()
            && CStr::from_ptr(name).to_bytes() == PROVENANCE
    };
    if is_provenance {
        libc::COPYFILE_SKIP
    } else {
        libc::COPYFILE_CONTINUE
    }
}

/// Copy a folder's own metadata (mode, flags, extended attributes, ACLs)
/// onto an existing folder, then its dates.
///
/// `com.apple.provenance` is left out. macOS keeps it itself and may have
/// given the new folder its own already. SMB servers refuse to overwrite an
/// attribute of a hidden item ("permission denied"), and every folder with a
/// leading dot is hidden there, including the staging folder.
pub fn copy_dir_metadata(from: &Path, to: &Path, meta: &std::fs::Metadata) -> io::Result<()> {
    let (f, t) = (c_path(from)?, c_path(to)?);
    // SAFETY: valid paths; the state is freed below and the callback needs
    // no context.
    unsafe {
        let state = libc::copyfile_state_alloc();
        let callback: extern "C" fn(
            c_int,
            c_int,
            libc::copyfile_state_t,
            *const c_char,
            *const c_char,
            *mut c_void,
        ) -> c_int = skip_provenance;
        libc::copyfile_state_set(
            state,
            libc::COPYFILE_STATE_STATUS_CB as u32,
            callback as *const c_void,
        );
        let result = check(libc::copyfile(
            f.as_ptr(),
            t.as_ptr(),
            state,
            libc::COPYFILE_METADATA | libc::COPYFILE_NOFOLLOW,
        ));
        libc::copyfile_state_free(state);
        result?;
    }
    set_times(to, meta)?;
    set_created(to, meta);
    Ok(())
}

/// Set the access and modification dates of `path` (not following a
/// symlink) to those in `meta`.
pub fn set_times(path: &Path, meta: &std::fs::Metadata) -> io::Result<()> {
    let p = c_path(path)?;
    let times = [
        libc::timespec {
            tv_sec: meta.atime(),
            tv_nsec: meta.atime_nsec(),
        },
        libc::timespec {
            tv_sec: meta.mtime(),
            tv_nsec: meta.mtime_nsec(),
        },
    ];
    // SAFETY: valid path and a two-element timespec array.
    check(unsafe {
        libc::utimensat(
            libc::AT_FDCWD,
            p.as_ptr(),
            times.as_ptr(),
            libc::AT_SYMLINK_NOFOLLOW,
        )
    })
}

/// Give a copy (a symlink itself, not its original) the creation date in
/// `meta`: `copyfile` keeps the other dates but not this one. Comes after
/// [`set_times`], because a modification date older than the creation date
/// moves that back too. Not every disk can store it, so a copy without it
/// is still a good copy.
pub fn set_created(path: &Path, meta: &std::fs::Metadata) {
    use std::os::macos::fs::MetadataExt as _;
    let created = libc::timespec {
        tv_sec: meta.st_birthtime(),
        tv_nsec: meta.st_birthtime_nsec(),
    };
    // What a disk without creation dates reports.
    if matches!(created.tv_sec, 0 | -1) && created.tv_nsec == 0 {
        return;
    }
    let result = match set_created_raw(path, created) {
        // The copy of a locked file is locked as well.
        Err(e) if e.raw_os_error() == Some(libc::EPERM) => {
            unlocked(path, || set_created_raw(path, created))
        }
        other => other,
    };
    if let Err(e) = result {
        log::debug!("can't set the creation date of {}: {e}", path.display());
    }
}

pub(super) fn set_created_raw(path: &Path, created: libc::timespec) -> io::Result<()> {
    let p = c_path(path)?;
    // SAFETY: an all-zero attrlist is a valid, empty one.
    let mut attrs: libc::attrlist = unsafe { std::mem::zeroed() };
    attrs.bitmapcount = libc::ATTR_BIT_MAP_COUNT;
    attrs.commonattr = libc::ATTR_CMN_CRTIME;
    let mut created = created;
    // SAFETY: a valid path, and the buffer is the one timespec that
    // ATTR_CMN_CRTIME asks for.
    check(unsafe {
        libc::setattrlist(
            p.as_ptr(),
            (&mut attrs as *mut libc::attrlist).cast(),
            (&mut created as *mut libc::timespec).cast(),
            std::mem::size_of::<libc::timespec>(),
            libc::FSOPT_NOFOLLOW,
        )
    })
}

/// Run `change` on a locked file or folder with its lock taken off for the
/// moment. Fails like `change` did when something else is in the way.
fn unlocked(path: &Path, change: impl FnOnce() -> io::Result<()>) -> io::Result<()> {
    use std::os::macos::fs::MetadataExt as _;
    let meta = std::fs::symlink_metadata(path)?;
    let flags = meta.st_flags();
    if flags & libc::UF_IMMUTABLE == 0 || meta.is_symlink() {
        return Err(io::Error::from_raw_os_error(libc::EPERM));
    }
    let p = c_path(path)?;
    // SAFETY: a valid path.
    check(unsafe { libc::chflags(p.as_ptr(), flags & !libc::UF_IMMUTABLE) })?;
    let result = change();
    // SAFETY: as above.
    check(unsafe { libc::chflags(p.as_ptr(), flags) })?;
    result
}

/// True if a process with this id is running.
pub fn pid_alive(pid: u32) -> bool {
    // SAFETY: signal 0 only checks for existence.
    let rc = unsafe { libc::kill(pid as libc::pid_t, 0) };
    rc == 0 || io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

/// Remove `path` and everything in it, even folders that have become
/// read-only (they get owner permissions back first). Never follows
/// symlinks. Used to clean up staging items and for Delete Immediately.
pub fn remove_tree(path: &Path) -> io::Result<()> {
    remove_tree_with(path, &mut LockedItems::Fail)
}

/// [`remove_tree`], except that locked items (Finder's Locked, the
/// `uchg` flag) and everything in a locked folder stay: their paths are
/// added to `locked`, and the folders that still hold them stay too.
pub fn remove_tree_except_locked(path: &Path, locked: &mut Vec<PathBuf>) -> io::Result<()> {
    remove_tree_with(path, &mut LockedItems::Keep(locked))
}

/// [`remove_tree`] that unlocks locked items first. Only for items the
/// user agreed to delete although they are locked.
pub fn remove_tree_unlocking(path: &Path) -> io::Result<()> {
    remove_tree_with(path, &mut LockedItems::Unlock)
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

fn remove_tree_with(path: &Path, locked: &mut LockedItems) -> io::Result<()> {
    let meta = std::fs::symlink_metadata(path)?;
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
        if let Err(e) = remove_child(&child.path(), locked) {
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
fn remove_child(path: &Path, locked: &mut LockedItems) -> io::Result<()> {
    match remove_tree_with(path, locked) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

fn flags_lock(meta: &std::fs::Metadata) -> bool {
    std::os::macos::fs::MetadataExt::st_flags(meta) & libc::UF_IMMUTABLE != 0
}

/// True if `path` is locked (Finder's Get Info → Locked, the `uchg` flag):
/// it can't be changed, renamed, moved or deleted until unlocked.
pub fn is_locked(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|meta| flags_lock(&meta))
}

/// Unlock `path` (clear `uchg`), leaving its other flags as they are.
pub fn unlock(path: &Path) -> io::Result<()> {
    let flags = std::os::macos::fs::MetadataExt::st_flags(&std::fs::symlink_metadata(path)?);
    let p = c_path(path)?;
    // SAFETY: `p` is a valid NUL-terminated path.
    check(unsafe { libc::lchflags(p.as_ptr(), flags & !libc::UF_IMMUTABLE) })
}

/// [`reason`] for a failure on `path`: names the lock when that is what
/// refused it.
pub fn reason_at(err: &io::Error, path: &Path) -> String {
    if err.kind() == io::ErrorKind::PermissionDenied && is_locked(path) {
        tr("it is locked").into()
    } else {
        reason(err)
    }
}

/// True if the volume of `folder` tells names apart by case
/// (`pathconf(_PC_CASE_SENSITIVE)`). False when it can't be asked.
pub fn case_sensitive(folder: &Path) -> bool {
    let Ok(path) = c_path(folder) else {
        return false;
    };
    // SAFETY: `path` is a valid NUL-terminated path.
    unsafe { libc::pathconf(path.as_ptr(), libc::_PC_CASE_SENSITIVE) == 1 }
}

/// The identity of an item: device and inode.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Identity {
    pub dev: u64,
    pub ino: u64,
}

impl Identity {
    pub fn of(path: &Path) -> io::Result<Identity> {
        Ok(Identity::from_meta(&std::fs::symlink_metadata(path)?))
    }

    pub fn from_meta(meta: &std::fs::Metadata) -> Identity {
        Identity {
            dev: meta.dev(),
            ino: meta.ino(),
        }
    }
}

/// What a source looked like when it was read: enough to tell later
/// whether it changed (spec 20 cross-volume moves).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Snapshot {
    pub identity: Identity,
    pub size: u64,
    pub mtime: (i64, i64),
    pub ctime: (i64, i64),
    pub file_type: u32,
}

impl Snapshot {
    pub fn from_meta(meta: &std::fs::Metadata) -> Snapshot {
        Snapshot {
            identity: Identity::from_meta(meta),
            size: meta.size(),
            mtime: (meta.mtime(), meta.mtime_nsec()),
            ctime: (meta.ctime(), meta.ctime_nsec()),
            file_type: meta.mode() & libc::S_IFMT as u32,
        }
    }

    pub fn of(path: &Path) -> io::Result<Snapshot> {
        Ok(Snapshot::from_meta(&std::fs::symlink_metadata(path)?))
    }
}

/// The device of the volume that holds `path`.
pub fn device_of(path: &Path) -> io::Result<u64> {
    Ok(std::fs::metadata(path)?.dev())
}

/// A short reason for an error, as used in messages ("permission denied").
pub fn reason(err: &io::Error) -> String {
    match err.raw_os_error() {
        Some(libc::EACCES) | Some(libc::EPERM) => tr("permission denied").into(),
        Some(libc::EEXIST) => tr("an item with that name already exists").into(),
        Some(libc::ENOENT) => tr("it no longer exists").into(),
        Some(libc::ENOSPC) => tr("the disk is full").into(),
        Some(libc::EROFS) => tr("the disk is read-only").into(),
        Some(libc::ENAMETOOLONG) => tr("the name is too long").into(),
        Some(libc::EBUSY) => tr("it is in use").into(),
        // The system's own words, here so that they can be translated.
        Some(libc::EIO) => tr("input/output error").into(),
        Some(libc::EINVAL) => tr("invalid argument").into(),
        Some(libc::ENOTSUP) => tr("operation not supported").into(),
        Some(libc::ENOTEMPTY) => tr("directory not empty").into(),
        Some(libc::ETIMEDOUT) => tr("operation timed out").into(),
        Some(libc::EHOSTDOWN) => tr("host is down").into(),
        Some(libc::EHOSTUNREACH) => tr("no route to host").into(),
        _ if err.kind() == io::ErrorKind::Interrupted => tr("cancelled").into(),
        _ => {
            let text = err.to_string();
            // "Permission denied (os error 13)" → "Permission denied"
            let text = text.split(" (os error").next().unwrap_or(&text);
            let mut chars = text.chars();
            match chars.next() {
                // German nouns keep their capital.
                _ if language() != Language::ENGLISH => text.to_string(),
                Some(c) => c.to_lowercase().chain(chars).collect(),
                None => text.to_string(),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn folder_metadata_keeps_other_extended_attributes() {
        use crate::xattr::{get, set, Links};
        let dir = tempfile::tempdir().unwrap();
        let (from, to) = (dir.path().join("from"), dir.path().join(".to"));
        fs::create_dir(&from).unwrap();
        fs::create_dir(&to).unwrap();
        fs::set_permissions(&from, fs::Permissions::from_mode(0o750)).unwrap();
        set(&from, c"nf.note", b"hello").unwrap();
        let meta = fs::symlink_metadata(&from).unwrap();
        copy_dir_metadata(&from, &to, &meta).unwrap();
        let note = get(&to, c"nf.note", Links::Keep).unwrap();
        assert_eq!(note.as_deref(), Some(&b"hello"[..]));
        let copy = fs::symlink_metadata(&to).unwrap();
        assert_eq!(copy.permissions().mode() & 0o777, 0o750);
        assert_eq!(copy.mtime_nsec(), meta.mtime_nsec());
    }

    /// A file locked the way Finder's Get Info → Locked does it.
    fn lock(path: &Path) {
        let p = c_path(path).unwrap();
        // SAFETY: valid NUL-terminated path.
        assert_eq!(unsafe { libc::lchflags(p.as_ptr(), libc::UF_IMMUTABLE) }, 0);
    }

    #[test]
    fn locked_items_are_seen_and_unlocked() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("f");
        fs::write(&file, "x").unwrap();
        assert!(!is_locked(&file));
        lock(&file);
        assert!(is_locked(&file));
        assert!(fs::remove_file(&file).is_err());
        unlock(&file).unwrap();
        assert!(!is_locked(&file));
        fs::remove_file(&file).unwrap();
    }

    #[test]
    fn failures_on_locked_items_say_so() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("f");
        fs::write(&file, "x").unwrap();
        lock(&file);
        let err = fs::remove_file(&file).unwrap_err();
        assert_eq!(reason_at(&err, &file), "it is locked");
        unlock(&file).unwrap();
        assert_eq!(reason_at(&err, &file), reason(&err));
    }

    #[test]
    fn removing_a_tree_keeps_locked_items() {
        let dir = tempfile::tempdir().unwrap();
        let top = dir.path().join("top");
        fs::create_dir_all(top.join("sub")).unwrap();
        fs::create_dir_all(top.join("locked dir")).unwrap();
        fs::write(top.join("plain"), "x").unwrap();
        fs::write(top.join("sub/locked"), "x").unwrap();
        fs::write(top.join("locked dir/inside"), "x").unwrap();
        lock(&top.join("sub/locked"));
        lock(&top.join("locked dir"));
        let mut locked = Vec::new();
        remove_tree_except_locked(&top, &mut locked).unwrap();
        locked.sort();
        assert_eq!(locked, vec![top.join("locked dir"), top.join("sub/locked")]);
        assert!(!top.join("plain").exists());
        assert!(top.join("sub/locked").exists());
        assert!(top.join("locked dir/inside").exists());
        remove_tree_unlocking(&top).unwrap();
        assert!(!top.exists());
    }

    #[test]
    fn case_sensitivity_matches_the_volume() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("a"), "").unwrap();
        let finds_other_case = dir.path().join("A").exists();
        assert_eq!(case_sensitive(dir.path()), !finds_other_case);
        assert!(!case_sensitive(&dir.path().join("missing")));
    }

    #[test]
    fn exclusive_rename_never_replaces() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (dir.path().join("a"), dir.path().join("b"));
        fs::write(&a, "a").unwrap();
        fs::write(&b, "b").unwrap();
        let err = rename_excl(&a, &b).unwrap_err();
        assert_eq!(err.raw_os_error(), Some(libc::EEXIST));
        assert_eq!(fs::read_to_string(&b).unwrap(), "b");
        rename_excl(&a, &dir.path().join("c")).unwrap();
        assert!(!a.exists());
    }

    #[test]
    fn read_only_folders_can_be_renamed() {
        let dir = tempfile::tempdir().unwrap();
        let ro = dir.path().join("ro");
        let other = dir.path().join("sub");
        fs::create_dir(&ro).unwrap();
        fs::create_dir(&other).unwrap();
        fs::set_permissions(&ro, fs::Permissions::from_mode(0o555)).unwrap();
        let to = other.join("ro");
        rename_excl_any(&ro, &to).unwrap();
        let mode = fs::metadata(&to).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o555);
        fs::set_permissions(&to, fs::Permissions::from_mode(0o755)).unwrap();
    }

    #[test]
    fn copies_keep_metadata_and_report_progress() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("src.bin");
        fs::write(&src, vec![7u8; 3_000_000]).unwrap();
        fs::set_permissions(&src, fs::Permissions::from_mode(0o640)).unwrap();
        let dst = dir.path().join("dst.bin");
        let mut seen = 0u64;
        copy_file(&src, &dst, &mut |n| {
            seen += n;
            true
        })
        .unwrap();
        assert_eq!(fs::read(&dst).unwrap().len(), 3_000_000);
        assert_eq!(
            fs::metadata(&dst).unwrap().permissions().mode() & 0o777,
            0o640
        );
        // Never over an existing file.
        let err = copy_file(&src, &dst, &mut |_| true).unwrap_err();
        assert_eq!(err.raw_os_error(), Some(libc::EEXIST));
        assert!(seen <= 3_000_000);
    }

    /// On a full disk a copy once went on forever, without an error: after a
    /// failed write, "continue" makes `copyfile` try the same write again.
    #[test]
    fn a_failed_write_ends_the_copy() {
        let answer = |what, stage| {
            let (state, path) = (std::ptr::null_mut(), std::ptr::null());
            copy_callback(what, stage, state, path, path, std::ptr::null_mut())
        };
        assert_eq!(
            answer(libc::COPYFILE_COPY_DATA, libc::COPYFILE_ERR),
            libc::COPYFILE_QUIT
        );
        // An attribute the other disk can't keep doesn't fail the copy.
        assert_eq!(
            answer(libc::COPYFILE_COPY_XATTR, libc::COPYFILE_ERR),
            libc::COPYFILE_CONTINUE
        );
    }

    #[test]
    fn a_creation_date_can_be_passed_on() {
        use std::os::macos::fs::MetadataExt as _;
        let dir = tempfile::tempdir().unwrap();
        let (old, new) = (dir.path().join("old"), dir.path().join("new"));
        fs::write(&old, "x").unwrap();
        // Written anew, not cloned: as after a copy to another disk.
        fs::write(&new, "x").unwrap();
        let date = libc::timespec {
            tv_sec: 1_500_000_000,
            tv_nsec: 5,
        };
        set_created_raw(&old, date).unwrap();
        set_created(&new, &fs::metadata(&old).unwrap());
        let meta = fs::metadata(&new).unwrap();
        assert_eq!(meta.st_birthtime(), 1_500_000_000);
        assert_eq!(meta.st_birthtime_nsec(), 5);
    }

    #[test]
    fn remove_tree_handles_read_only_folders() {
        let dir = tempfile::tempdir().unwrap();
        let top = dir.path().join("top");
        fs::create_dir_all(top.join("inner")).unwrap();
        fs::write(top.join("inner/f"), "x").unwrap();
        fs::set_permissions(top.join("inner"), fs::Permissions::from_mode(0o500)).unwrap();
        remove_tree(&top).unwrap();
        assert!(!top.exists());
    }

    /// On exFAT, deleting "a" also deletes "._a", which was listed too. The
    /// hidden staging folder of a failed copy stayed behind because of that.
    #[test]
    fn a_child_that_is_gone_already_does_not_stop_the_cleanup() {
        let dir = tempfile::tempdir().unwrap();
        let gone = dir.path().join("._a");
        remove_child(&gone, &mut LockedItems::Fail).unwrap();
        // Asked for directly, it is still an error.
        let err = remove_tree(&gone).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::NotFound);
    }

    #[test]
    fn nul_bytes_are_rejected() {
        use std::os::unix::ffi::OsStrExt;
        let bad = Path::new(std::ffi::OsStr::from_bytes(b"a\0b"));
        assert!(c_path(bad).is_err());
    }

    #[test]
    fn reasons_read_well() {
        assert_eq!(
            reason(&io::Error::from_raw_os_error(libc::EACCES)),
            "permission denied"
        );
        assert_eq!(
            reason(&io::Error::from_raw_os_error(libc::ENOSPC)),
            "the disk is full"
        );
    }
}
