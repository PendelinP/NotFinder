//! Reading a local folder into [`Entry`] values.
//!
//! Everything here blocks. Call it from a background executor, never from
//! the UI thread.

use std::collections::HashMap;
use std::fs::{self, Metadata};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use nf_i18n::{tf, tr};
use rayon::prelude::*;

use crate::entry::Entry;
use crate::kind;
use crate::smart_folder::SmartFolderProblem;

/// Why a folder could not be listed, in user-facing terms.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ListError {
    /// Unix permissions don't allow reading the folder (EACCES).
    PermissionDenied,
    /// A macOS privacy protection blocks the folder (EPERM): Desktop,
    /// Documents, Downloads, iCloud Drive, volumes, or Full Disk Access
    /// areas. See [`crate::privacy`] for what to switch on.
    BlockedByPrivacy,
    NotFound,
    NotADirectory,
    /// A Smart Folder that can't show what it finds (spec 40 F43).
    SmartFolder(SmartFolderProblem),
    Other(String),
}

impl ListError {
    pub fn from_io(err: &io::Error) -> Self {
        if err.raw_os_error() == Some(libc::EPERM) {
            return ListError::BlockedByPrivacy;
        }
        match err.kind() {
            io::ErrorKind::PermissionDenied => ListError::PermissionDenied,
            io::ErrorKind::NotFound => ListError::NotFound,
            _ if err.raw_os_error() == Some(libc::ENOTDIR) => ListError::NotADirectory,
            _ => ListError::Other(err.to_string()),
        }
    }

    /// A short headline for the error state of a listing.
    pub fn title(&self) -> String {
        match self {
            ListError::PermissionDenied => tr("No Permission").into(),
            ListError::BlockedByPrivacy => tr("macOS Blocked Access").into(),
            ListError::NotFound => tr("Folder Not Found").into(),
            ListError::NotADirectory => tr("Not a Folder").into(),
            ListError::SmartFolder(problem) => problem.title(),
            ListError::Other(_) => tr("Can't Open Folder").into(),
        }
    }

    /// A readable explanation mentioning the folder by name.
    pub fn message(&self, folder: &str) -> String {
        match self {
            ListError::PermissionDenied => tf!(
                "You don't have permission to see the contents of “{folder}”. \
                 Its owner can change that in Get Info › Sharing & Permissions."
            ),
            ListError::BlockedByPrivacy => tf!(
                "macOS doesn't let NotFinder see the contents of “{folder}” yet. \
                 Allow it in System Settings › Privacy & Security."
            ),
            ListError::NotFound => {
                tf!("“{folder}” can't be found. It may have been moved, renamed or deleted.")
            }
            ListError::NotADirectory => tf!("“{folder}” is not a folder."),
            ListError::SmartFolder(problem) => problem.message(folder),
            ListError::Other(detail) => tf!("“{folder}” can't be opened: {detail}"),
        }
    }
}

/// A listing holds at most this many entries; the rest is cut off.
pub const MAX_ENTRIES: usize = 500_000;

/// List the items of `dir`. Hidden items are included; the UI filters them.
pub fn list_dir(dir: &Path) -> Result<Vec<Entry>, ListError> {
    let read = fs::read_dir(dir).map_err(|e| ListError::from_io(&e))?;
    let raw: Vec<(PathBuf, String)> = read
        .filter_map(|res| res.ok())
        .take(MAX_ENTRIES)
        .map(|de| (de.path(), de.file_name().to_string_lossy().into_owned()))
        .collect();

    let kinds = KindInterner::default();
    let mut entries: Vec<Entry> = raw
        .into_par_iter()
        .filter_map(|(path, name)| {
            let meta = fs::symlink_metadata(&path).ok()?;
            Some(build_entry(path, name, &meta, &kinds))
        })
        .collect();
    hide_volumes(dir, &mut entries);
    Ok(entries)
}

/// In `/Volumes`, the volumes Finder doesn't show count as hidden items
/// (spec 25 "Go to Computer").
fn hide_volumes(dir: &Path, entries: &mut [Entry]) {
    if dir != Path::new("/Volumes") {
        return;
    }
    let hidden = crate::space::hidden_volumes();
    for entry in entries {
        entry.is_hidden |= hidden.contains(&entry.path);
    }
}

/// The cheap first pass (spec 12 "Reading a folder"): names and whether
/// each entry is a folder, from the directory entry type. Symlinks are
/// resolved with one stat. Sizes, dates and tags are left empty (shown as
/// `--`) until [`list_dir`] fills them in.
pub fn list_names(dir: &Path) -> Result<Vec<Entry>, ListError> {
    let read = fs::read_dir(dir).map_err(|e| ListError::from_io(&e))?;
    let kinds = KindInterner::default();
    let mut entries: Vec<Entry> = read
        .filter_map(|res| res.ok())
        .take(MAX_ENTRIES)
        .map(|de| {
            let name = de.file_name().to_string_lossy().into_owned();
            let path = de.path();
            let file_type = de.file_type().ok();
            let is_symlink = file_type.is_some_and(|t| t.is_symlink());
            let is_dir = if is_symlink {
                path.is_dir()
            } else {
                file_type.is_some_and(|t| t.is_dir())
            };
            let is_package = is_dir && crate::package::is_package_dir(&path, &name);
            Entry {
                is_hidden: name.starts_with('.'),
                has_custom_icon: false,
                size: None,
                modified: None,
                created: None,
                added: None,
                last_opened: None,
                mode: 0,
                kind: kinds.get(&name, is_dir, is_package),
                media: None,
                tags: Vec::new(),
                is_dir,
                is_symlink,
                is_package,
                name,
                path,
            }
        })
        .collect();
    hide_volumes(dir, &mut entries);
    Ok(entries)
}

/// `entries` of [`list_names`] with their Finder attributes: tags and the
/// custom-icon flag. `None` if no item has any.
pub fn with_finder_attributes(entries: &[Entry]) -> Option<Vec<Entry>> {
    let shown: Vec<_> = entries
        .par_iter()
        .map(|e| crate::tags::shown(&e.path, e.is_symlink))
        .collect();
    if shown.iter().all(|s| *s == Default::default()) {
        return None;
    }
    let mut entries = entries.to_vec();
    for (entry, shown) in entries.iter_mut().zip(shown) {
        entry.has_custom_icon = shown.custom_icon;
        entry.tags = shown.tags;
    }
    Some(entries)
}

/// Read a single item (for example to refresh one row or to resolve a path
/// typed by the user).
pub fn stat_entry(path: &Path) -> io::Result<Entry> {
    let meta = fs::symlink_metadata(path)?;
    let name = crate::entry::display_name(path);
    Ok(build_entry(
        path.to_path_buf(),
        name,
        &meta,
        &KindInterner::default(),
    ))
}

fn build_entry(path: PathBuf, name: String, meta: &Metadata, kinds: &KindInterner) -> Entry {
    let is_symlink = meta.file_type().is_symlink();
    // Follow links to learn whether they lead to a folder. Broken links are
    // shown as plain files.
    let target_meta = if is_symlink {
        fs::metadata(&path).ok()
    } else {
        None
    };
    let effective = target_meta.as_ref().unwrap_or(meta);
    let is_dir = effective.is_dir();
    let is_package = is_dir && crate::package::is_package_dir(&path, &name);
    let mode = unix_mode(effective);
    let kind = kinds.get(&name, is_dir, is_package);
    let finder = crate::tags::shown(&path, is_symlink);

    Entry {
        is_hidden: name.starts_with('.') || has_hidden_flag(meta),
        has_custom_icon: finder.custom_icon,
        size: if is_dir { None } else { Some(effective.len()) },
        modified: effective.modified().ok(),
        created: effective.created().ok(),
        added: date_added(&path),
        last_opened: None,
        mode,
        is_dir,
        is_symlink,
        is_package,
        kind,
        media: None,
        tags: finder.tags,
        name,
        path,
    }
}

/// When the item came into its folder, straight from the file system:
/// Spotlight's `kMDItemDateAdded` lags behind and is missing where nothing
/// is indexed. A symlink has a date of its own. `None` on disks that don't
/// keep it (FAT, exFAT).
#[cfg(target_os = "macos")]
fn date_added(path: &Path) -> Option<SystemTime> {
    /// The kernel's answer: packed, as it aligns to 4 bytes only.
    #[repr(C, packed(4))]
    struct Answer {
        length: u32,
        returned: libc::attribute_set_t,
        added: libc::timespec,
    }
    let path = crate::ops::sys::c_path(path).ok()?;
    // SAFETY: all-zero is valid for both; they hold only integers.
    let (mut attrs, mut answer): (libc::attrlist, Answer) = unsafe { std::mem::zeroed() };
    attrs.bitmapcount = libc::ATTR_BIT_MAP_COUNT;
    attrs.commonattr = libc::ATTR_CMN_RETURNED_ATTRS | libc::ATTR_CMN_ADDEDTIME;
    // SAFETY: the path ends in NUL, and the kernel writes at most the size
    // of `answer` into it.
    let result = unsafe {
        libc::getattrlist(
            path.as_ptr(),
            (&mut attrs as *mut libc::attrlist).cast(),
            (&mut answer as *mut Answer).cast(),
            std::mem::size_of::<Answer>(),
            libc::FSOPT_NOFOLLOW,
        )
    };
    let returned = answer.returned.commonattr;
    if result != 0 || returned & libc::ATTR_CMN_ADDEDTIME == 0 {
        return None;
    }
    let added = answer.added;
    let since_1970 = Duration::new(
        u64::try_from(added.tv_sec).ok().filter(|&s| s > 0)?,
        u32::try_from(added.tv_nsec).ok()?,
    );
    Some(SystemTime::UNIX_EPOCH + since_1970)
}

#[cfg(not(target_os = "macos"))]
fn date_added(_path: &Path) -> Option<SystemTime> {
    None
}

#[cfg(unix)]
fn unix_mode(meta: &Metadata) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode() & 0o7777
}

#[cfg(not(unix))]
fn unix_mode(_meta: &Metadata) -> u32 {
    0
}

#[cfg(target_os = "macos")]
fn has_hidden_flag(meta: &Metadata) -> bool {
    use std::os::macos::fs::MetadataExt;
    const UF_HIDDEN: u32 = 0x8000;
    meta.st_flags() & UF_HIDDEN != 0
}

#[cfg(not(target_os = "macos"))]
fn has_hidden_flag(_meta: &Metadata) -> bool {
    false
}

/// Shares one `Arc<str>` per distinct kind so 100,000 entries don't hold
/// 100,000 copies of "PNG image".
#[derive(Default)]
struct KindInterner {
    map: std::sync::Mutex<HashMap<String, Arc<str>>>,
}

impl KindInterner {
    fn get(&self, name: &str, is_dir: bool, is_package: bool) -> Arc<str> {
        let label = kind::describe(name, is_dir, is_package);
        let mut map = self.map.lock().unwrap_or_else(|e| e.into_inner());
        map.entry(label)
            .or_insert_with_key(|k| Arc::from(k.as_str()))
            .clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_files_and_folders() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("a.txt"), b"hello").unwrap();
        fs::write(dir.path().join(".hidden"), b"").unwrap();
        fs::create_dir(dir.path().join("Sub")).unwrap();
        fs::create_dir(dir.path().join("Tool.app")).unwrap();

        let mut entries = list_dir(dir.path()).unwrap();
        entries.sort_by(|a, b| a.name.cmp(&b.name));
        let names: Vec<_> = entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, vec![".hidden", "Sub", "Tool.app", "a.txt"]);

        let hidden = &entries[0];
        assert!(hidden.is_hidden);
        let sub = &entries[1];
        assert!(sub.is_dir && !sub.is_package && sub.size.is_none());
        assert_eq!(&*sub.kind, "Directory");
        let app = &entries[2];
        assert!(app.is_dir && app.is_package);
        assert_eq!(&*app.kind, "Application");
        let txt = &entries[3];
        assert_eq!(txt.size, Some(5));
        assert_eq!(&*txt.kind, "Text Document");
        assert!(txt.modified.is_some());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn volumes_finder_hides_are_hidden_items() {
        // Which ones there are depends on the Mac.
        let volumes = Path::new("/Volumes");
        let hidden = crate::space::hidden_volumes();
        for entries in [list_dir(volumes).unwrap(), list_names(volumes).unwrap()] {
            for entry in entries.iter().filter(|e| !e.name.starts_with('.')) {
                assert_eq!(entry.is_hidden, hidden.contains(&entry.path), "{entry:?}");
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_to_folders_are_navigable() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("real")).unwrap();
        std::os::unix::fs::symlink(dir.path().join("real"), dir.path().join("link")).unwrap();
        std::os::unix::fs::symlink(dir.path().join("missing"), dir.path().join("broken")).unwrap();
        let entries = list_dir(dir.path()).unwrap();
        let link = entries.iter().find(|e| e.name == "link").unwrap();
        assert!(link.is_symlink && link.is_dir);
        let broken = entries.iter().find(|e| e.name == "broken").unwrap();
        assert!(broken.is_symlink && !broken.is_dir);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn date_added_is_when_an_item_came_into_the_folder() {
        let dir = tempfile::tempdir().unwrap();
        let (from, to) = (dir.path().join("from"), dir.path().join("to"));
        fs::create_dir(&from).unwrap();
        fs::create_dir(&to).unwrap();
        let old = SystemTime::now() - Duration::from_secs(1_000_000);
        let file = fs::File::create(from.join("a.txt")).unwrap();
        file.set_modified(old).unwrap();
        fs::create_dir(from.join("Sub")).unwrap();
        std::os::unix::fs::symlink("a.txt", from.join("link")).unwrap();
        let before = stat_entry(&from.join("a.txt")).unwrap();
        if before.added.is_none() {
            return; // The temporary folder is on a disk that doesn't keep it.
        }
        std::thread::sleep(Duration::from_millis(20));
        for name in ["a.txt", "Sub", "link"] {
            fs::rename(from.join(name), to.join(name)).unwrap();
        }
        let moved = list_dir(&to).unwrap();
        assert_eq!(moved.len(), 3);
        for entry in &moved {
            assert!(entry.added > before.added, "{}", entry.name);
        }
        let file = moved.iter().find(|e| e.name == "a.txt").unwrap();
        assert_eq!(file.modified, before.modified);
        // A new name in the same folder keeps the date.
        fs::rename(to.join("a.txt"), to.join("b.txt")).unwrap();
        let renamed = stat_entry(&to.join("b.txt")).unwrap();
        assert_eq!(renamed.added, file.added);
        // The cheap pass doesn't read it.
        assert!(list_names(&to).unwrap().iter().all(|e| e.added.is_none()));
    }

    #[test]
    fn cheap_pass_has_names_and_folders() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("a.txt"), b"hello").unwrap();
        fs::create_dir(dir.path().join("Sub")).unwrap();
        let mut entries = list_names(dir.path()).unwrap();
        entries.sort_by(|a, b| a.name.cmp(&b.name));
        assert_eq!(entries.len(), 2);
        assert!(entries[0].is_dir && entries[0].name == "Sub");
        assert!(!entries[1].is_dir && entries[1].size.is_none() && entries[1].modified.is_none());
    }

    #[test]
    fn tags_come_with_the_full_pass() {
        use crate::tags::{save, Stored, Tag};
        let dir = tempfile::tempdir().unwrap();
        for name in ["plain.txt", "tagged.txt"] {
            fs::write(dir.path().join(name), b"x").unwrap();
        }
        let names = list_names(dir.path()).unwrap();
        assert_eq!(with_finder_attributes(&names), None);
        let tags = [Tag::new("Red", 6), Tag::new("Later", 0)];
        let tagged = dir.path().join("tagged.txt");
        save(&tagged, &Stored::from_tags(&tags)).unwrap();
        let names = list_names(dir.path()).unwrap();
        assert!(names.iter().all(|e| e.tags.is_empty()));
        let completed = with_finder_attributes(&names).unwrap();
        for entries in [completed, list_dir(dir.path()).unwrap()] {
            let of = |name: &str| &entries.iter().find(|e| e.name == name).unwrap().tags;
            assert_eq!(of("tagged.txt")[..], tags);
            assert!(of("plain.txt").is_empty());
        }
        assert_eq!(stat_entry(&tagged).unwrap().tags, tags);
    }

    #[test]
    fn packages_are_files_in_both_passes() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join("Tool.app/Contents")).unwrap();
        fs::create_dir(dir.path().join("Notes.rtfd")).unwrap();
        fs::write(dir.path().join("Notes.rtfd/TXT.rtf"), b"{}").unwrap();
        fs::create_dir(dir.path().join("release.v2")).unwrap();
        fs::create_dir(dir.path().join("Plain")).unwrap();
        fs::write(dir.path().join("a.txt"), b"x").unwrap();
        for entries in [
            list_names(dir.path()).unwrap(),
            list_dir(dir.path()).unwrap(),
        ] {
            let get = |name: &str| entries.iter().find(|e| e.name == name).unwrap();
            assert!(get("Tool.app").is_package && !get("Tool.app").is_navigable_dir());
            assert_eq!(&*get("Tool.app").kind, "Application");
            assert!(get("Notes.rtfd").is_package);
            assert!(get("release.v2").is_navigable_dir());
            assert!(get("Plain").is_navigable_dir());
            assert!(!get("a.txt").is_dir && !get("a.txt").is_package);
        }
    }

    #[test]
    fn errors_are_classified() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("nope");
        assert_eq!(list_dir(&missing).unwrap_err(), ListError::NotFound);
        let file = dir.path().join("file");
        fs::write(&file, b"").unwrap();
        assert_eq!(list_dir(&file).unwrap_err(), ListError::NotADirectory);
    }

    #[test]
    fn error_messages_mention_the_folder() {
        let msg = ListError::PermissionDenied.message("Secret");
        assert!(msg.contains("“Secret”"));
        assert!(msg.contains("permission"));
        assert_eq!(ListError::NotFound.title(), "Folder Not Found");
    }

    #[test]
    fn kinds_are_shared() {
        let interner = KindInterner::default();
        let a = interner.get("a.png", false, false);
        let b = interner.get("b.png", false, false);
        assert!(Arc::ptr_eq(&a, &b));
    }
}
