//! Mounted volumes: the boot volume plus everything in `/Volumes`.

use std::borrow::Cow;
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
    /// The mount is flagged `nobrowse` (installer images, simulator
    /// runtimes, ...), which Finder hides too.
    pub no_browse: bool,
}

/// Whether the item `a` is on the volume of the folder `b`: a drop between
/// them moves (00-decisions #2). Links count where they are for `a` and
/// where they lead for `b`. Blocks on the file system.
pub fn same_volume(a: &Path, b: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    match (fs::symlink_metadata(a), fs::metadata(b)) {
        (Ok(a), Ok(b)) => a.dev() == b.dev(),
        _ => false,
    }
}

/// List mounted volumes. Blocks on the file system: call it off the UI thread.
pub fn list_volumes() -> Vec<Volume> {
    let root = Path::new("/Volumes");
    let items = match fs::read_dir(root) {
        Ok(read) => read
            .filter_map(|e| e.ok())
            .map(|e| {
                let path = e.path();
                let links_to_root = links_to_root(&e);
                let no_browse = !links_to_root && is_no_browse(&path);
                VolumesDirItem {
                    name: e.file_name().to_string_lossy().into_owned(),
                    links_to_root,
                    no_browse,
                }
            })
            .collect(),
        Err(err) => {
            log::warn!("can't read /Volumes: {err}");
            Vec::new()
        }
    };
    volumes_from_items(root, items)
}

/// The item is the startup disk's link in `/Volumes`.
fn links_to_root(item: &fs::DirEntry) -> bool {
    item.file_type().is_ok_and(|t| t.is_symlink())
        && fs::canonicalize(item.path()).is_ok_and(|target| target == Path::new("/"))
}

/// The startup disk's link in `/Volumes` ("/Volumes/Macintosh HD"), which
/// leads to `/`. Blocks on the file system: call it off the UI thread.
pub fn boot_link() -> Option<PathBuf> {
    fs::read_dir("/Volumes")
        .ok()?
        .filter_map(|e| e.ok())
        .find(links_to_root)
        .map(|e| e.path())
}

/// `path` without the detour over the startup disk's link `boot_link`:
/// "/Volumes/Macintosh HD/Users" is "/Users". Decided from the paths alone.
pub fn direct_path<'a>(path: &'a Path, boot_link: Option<&Path>) -> Cow<'a, Path> {
    match boot_link.and_then(|link| path.strip_prefix(link).ok()) {
        Some(rest) => Path::new("/").join(rest).into(),
        None => path.into(),
    }
}

#[cfg(target_os = "macos")]
fn is_no_browse(path: &Path) -> bool {
    use std::ffi::CString;
    use std::os::unix::ffi::OsStrExt;
    let Ok(cpath) = CString::new(path.as_os_str().as_bytes()) else {
        return false;
    };
    // SAFETY: `cpath` is NUL-terminated and `buf` is a valid out-parameter.
    let mut buf: libc::statfs = unsafe { std::mem::zeroed() };
    let rc = unsafe { libc::statfs(cpath.as_ptr(), &mut buf) };
    rc == 0 && (buf.f_flags & libc::MNT_DONTBROWSE as u32) != 0
}

#[cfg(not(target_os = "macos"))]
fn is_no_browse(_path: &Path) -> bool {
    false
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
        .filter(|i| !i.links_to_root && !i.no_browse && !i.name.starts_with('.'))
        .map(|i| Volume {
            path: volumes_dir.join(&i.name),
            name: i.name,
            is_boot: false,
        })
        .collect();
    others.sort_by(|a, b| crate::natural::natural_cmp(&a.name, &b.name));
    let mut all = vec![Volume {
        name: boot_name,
        path: PathBuf::from("/"),
        is_boot: true,
    }];
    all.extend(others);
    all
}

/// Where the file system mounted at `path` comes from (`statfs`'s
/// `f_mntfromname`): `//user@server/share` for SMB shares, `/dev/disk3s1`
/// for disks. Blocks: call it off the UI thread.
#[cfg(target_os = "macos")]
pub fn mount_source(path: &Path) -> Option<String> {
    use std::ffi::{CStr, CString};
    use std::os::unix::ffi::OsStrExt;
    let cpath = CString::new(path.as_os_str().as_bytes()).ok()?;
    // SAFETY: `cpath` is NUL-terminated and `buf` is a valid out-parameter.
    let mut buf: libc::statfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statfs(cpath.as_ptr(), &mut buf) } != 0 {
        return None;
    }
    // SAFETY: statfs NUL-terminates f_mntfromname.
    let source = unsafe { CStr::from_ptr(buf.f_mntfromname.as_ptr()) };
    Some(source.to_string_lossy().into_owned())
}

#[cfg(not(target_os = "macos"))]
pub fn mount_source(_path: &Path) -> Option<String> {
    None
}

/// Whether the file system at `path` is local (internal or external disk,
/// disk image) rather than a network share, per `statfs`'s `MNT_LOCAL`.
/// A mount point that can't be stat'd counts as not local (spec 40 F11).
/// Blocks: call it off the UI thread.
pub fn is_local_mount(path: &Path) -> bool {
    crate::space::space_info(path).is_ok_and(|info| info.is_local)
}

/// The name of the drive that holds `path`, `None` for the startup disk or
/// when it can't be asked. Blocks: call it off the UI thread.
pub fn drive_name(path: &Path) -> Option<String> {
    let mounted_at = crate::space::space_info(path).ok()?.mount_point;
    // The startup disk consists of several volumes: "/", and the one with
    // the user's files below /System/Volumes.
    let is_startup_disk = mounted_at == Path::new("/") || mounted_at.starts_with("/System/Volumes");
    (!is_startup_disk).then(|| crate::entry::display_name(&mounted_at))
}

/// Split a volume list into Devices (the boot volume and local mounts)
/// and Servers (network shares), keeping the order (spec 40 F11).
pub fn split_by_locality(
    volumes: Vec<Volume>,
    is_local: impl Fn(&Volume) -> bool,
) -> (Vec<Volume>, Vec<Volume>) {
    volumes
        .into_iter()
        .partition(|volume| volume.is_boot || is_local(volume))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str, links_to_root: bool) -> VolumesDirItem {
        VolumesDirItem {
            name: name.to_string(),
            links_to_root,
            no_browse: false,
        }
    }

    #[test]
    fn boot_volume_first_named_after_its_alias() {
        let vols = volumes_from_items(
            Path::new("/Volumes"),
            vec![
                item("USB Stick", false),
                item("Work SSD", true),
                item(".timemachine", false),
                item("Backup", false),
            ],
        );
        let names: Vec<_> = vols.iter().map(|v| v.name.as_str()).collect();
        assert_eq!(names, vec!["Work SSD", "Backup", "USB Stick"]);
        assert!(vols[0].is_boot);
        assert_eq!(vols[0].path, PathBuf::from("/"));
        assert_eq!(vols[1].path, PathBuf::from("/Volumes/Backup"));
    }

    #[test]
    fn no_browse_mounts_are_hidden() {
        let mut sim = item("iOS Simulator", false);
        sim.no_browse = true;
        let vols = volumes_from_items(Path::new("/Volumes"), vec![sim, item("USB", false)]);
        assert_eq!(vols.len(), 2);
        assert_eq!(vols[1].name, "USB");
    }

    #[test]
    fn split_devices_and_servers() {
        let vols = volumes_from_items(
            Path::new("/Volumes"),
            vec![
                item("Share", false),
                item("USB", false),
                item("Backup", false),
            ],
        );
        let (devices, servers) = split_by_locality(vols, |v| v.name != "Share");
        let names = |list: &[Volume]| list.iter().map(|v| v.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(&devices), vec!["Macintosh HD", "Backup", "USB"]);
        assert_eq!(names(&servers), vec!["Share"]);
    }

    #[test]
    fn root_is_local_and_missing_is_not() {
        assert!(is_local_mount(Path::new("/")));
        assert!(!is_local_mount(Path::new("/Volumes/nf-does-not-exist")));
    }

    #[test]
    fn the_startup_disk_is_not_named() {
        for path in ["/", "/Users", "/private/tmp", "/nf-does-not-exist"] {
            assert_eq!(drive_name(Path::new(path)), None, "{path}");
        }
    }

    #[test]
    fn the_startup_disks_link_is_no_detour() {
        let link = Path::new("/Volumes/Macintosh HD");
        let direct = |path: &str| direct_path(Path::new(path), Some(link)).into_owned();
        assert_eq!(direct("/Volumes/Macintosh HD"), Path::new("/"));
        assert_eq!(direct("/Volumes/Macintosh HD/Users"), Path::new("/Users"));
        for other in ["/", "/Users", "/Volumes", "/Volumes/Macintosh HD 2/Users"] {
            assert_eq!(direct(other), Path::new(other));
        }
        // Not known (yet): the path stays as it is.
        assert_eq!(direct_path(link, None), link);
    }

    #[test]
    fn the_boot_link_leads_to_the_root() {
        // There is none on some Macs (CI runners).
        if let Some(link) = boot_link() {
            assert_eq!(link.parent(), Some(Path::new("/Volumes")));
            assert_eq!(fs::canonicalize(link).unwrap(), Path::new("/"));
        }
    }

    #[test]
    fn a_missing_item_is_on_no_volume() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.txt");
        fs::write(&file, "x").unwrap();
        assert!(same_volume(&file, dir.path()));
        assert!(!same_volume(&dir.path().join("gone"), dir.path()));
        assert!(!same_volume(&file, Path::new("/dev")));
    }

    #[test]
    fn default_boot_name() {
        let vols = volumes_from_items(Path::new("/Volumes"), vec![]);
        assert_eq!(vols.len(), 1);
        assert_eq!(vols[0].name, DEFAULT_BOOT_NAME);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn the_boot_volume_has_a_mount_source() {
        let source = mount_source(Path::new("/")).expect("statfs /");
        assert!(source.starts_with("/dev/"), "{source}");
        assert_eq!(mount_source(Path::new("/no/such/path")), None);
    }
}
