//! Tests for `super`. Those for drives (issue #117) use real disk images:
//! only the system can mount something.

use std::fs;
use std::process::Command;
use std::time::{Duration, Instant};

use super::*;
use crate::ops::create::{delete_permanently, delete_permanently_unlocking};
use crate::ops::sys::{is_locked, reason};
use crate::space::split_off_drives;

/// `chflags uchg` locks an item the way Finder's Get Info › Locked does.
fn chflags(flags: &str, path: &Path) {
    let status = nf_process::status(Command::new("chflags").arg(flags).arg(path));
    assert!(status.unwrap().success());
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
    chflags("uchg", &top.join("sub/locked"));
    chflags("uchg", &top.join("locked dir"));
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
    remove_child(&gone, 0, &mut LockedItems::Fail).unwrap();
    // Asked for directly, it is still an error.
    let err = remove_tree(&gone).unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::NotFound);
}

/// A small disk image, mounted at a folder of the test and hidden from
/// Finder. Ejected again when dropped.
struct DiskImage {
    mount: PathBuf,
    /// Such as `/dev/disk9`.
    device: PathBuf,
}

impl DiskImage {
    /// `mount` is created; the image's file is kept in `dir`.
    fn mounted_at(mount: PathBuf, dir: &Path) -> DiskImage {
        fs::create_dir_all(&mount).unwrap();
        let file = dir.join("image.dmg");
        hdiutil(
            &["create", "-size", "4m", "-fs", "HFS+", "-volname", "NF"],
            &file,
        )
        .unwrap();
        let mount_arg = mount.to_str().unwrap();
        let attached = hdiutil(&["attach", "-nobrowse", "-mountpoint", mount_arg], &file).unwrap();
        // The whole disk comes first, then its volume.
        let mut words = attached.split_whitespace();
        let device = words.find(|word| word.starts_with("/dev/disk")).unwrap();
        let device = device.into();
        let image = DiskImage { mount, device };
        fs::create_dir(image.mount.join("Photos")).unwrap();
        fs::write(image.photo(), "x").unwrap();
        image
    }

    fn photo(&self) -> PathBuf {
        self.mount.join("Photos/a.txt")
    }
}

impl Drop for DiskImage {
    /// Only tidies up, so it says what went wrong, but fails no test. By the
    /// device: if the volume is unmounted, but the disk is still busy, the
    /// next try wouldn't find it by its folder.
    fn drop(&mut self) {
        if let Err(error) = hdiutil(&["detach", "-force"], &self.device) {
            eprintln!("{error}");
        }
    }
}

/// Runs `hdiutil` and returns its output. If it fails, it is tried again for
/// a while: the system can still be busy with a new image ("Resource busy"),
/// above all on the CI machines.
fn hdiutil(args: &[&str], path: &Path) -> Result<String, String> {
    let give_up = Instant::now() + Duration::from_secs(15);
    loop {
        let mut hdiutil = Command::new("/usr/bin/hdiutil");
        let output = nf_process::output(hdiutil.args(args).arg(path)).unwrap();
        if output.status.success() {
            return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
        }
        if Instant::now() >= give_up {
            return Err(format!("hdiutil {args:?}: {output:?}"));
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

fn temp_dir() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    // Without the detour over /var, as the system lists mount points.
    let path = fs::canonicalize(dir.path()).unwrap();
    (dir, path)
}

/// It once deleted everything on the drive, and only then failed.
#[test]
fn a_drive_keeps_its_files() {
    let (_dir, path) = temp_dir();
    let drive = DiskImage::mounted_at(path.join("NF Drive"), &path);

    let mut locked = Vec::new();
    let error = delete_permanently(&drive.mount, &mut locked).unwrap_err();
    assert!(drive.photo().exists());
    assert!(locked.is_empty());
    assert_eq!(reason(&error), "“NF Drive” is a drive; eject it first");
    delete_permanently_unlocking(&drive.mount).unwrap_err();
    assert!(drive.photo().exists());

    // Delete Immediately doesn't even ask about it.
    let photos = drive.mount.join("Photos");
    let (drives, rest) = split_off_drives(vec![drive.mount.clone(), photos.clone()]);
    assert_eq!(drives, std::slice::from_ref(&drive.mount));
    assert_eq!(rest, std::slice::from_ref(&photos));

    // What is on a drive can still be deleted.
    delete_permanently(&photos, &mut locked).unwrap();
    assert!(!photos.exists());
}

/// Such as a network share mounted in the home folder.
#[test]
fn a_drive_in_a_deleted_folder_keeps_its_files() {
    let (_dir, path) = temp_dir();
    let top = path.join("top");
    let drive = DiskImage::mounted_at(top.join("sub/NAS"), &path);
    fs::write(top.join("plain"), "x").unwrap();

    let error = delete_permanently(&top, &mut Vec::new()).unwrap_err();
    assert!(drive.photo().exists());
    assert!(!top.join("plain").exists());
    assert_eq!(reason(&error), "“NAS” is a drive; eject it first");
    delete_permanently_unlocking(&top).unwrap_err();
    assert!(drive.photo().exists());
}

/// A drive whose top folder is locked isn't asked about as a locked item.
#[test]
fn a_locked_drive_is_still_a_drive() {
    let (_dir, path) = temp_dir();
    let drive = DiskImage::mounted_at(path.join("NF Drive"), &path);
    chflags("uchg", &drive.mount);
    let mut locked = Vec::new();
    delete_permanently(&drive.mount, &mut locked).unwrap_err();
    delete_permanently_unlocking(&drive.mount).unwrap_err();
    assert!(locked.is_empty());
    assert!(is_locked(&drive.mount));
    assert!(drive.photo().exists());
    chflags("nouchg", &drive.mount);
}
