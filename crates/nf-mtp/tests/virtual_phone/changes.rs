//! Creating, renaming and deleting on the phone, and keeping the handle
//! cache honest when the phone changes by itself.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use mtp_rs::virtual_device::{rekey_virtual_object, rescan_virtual_device};
use nf_core::vfs::Vfs;
use nf_mtp::PhoneError;

use crate::support::*;

#[test]
fn create_folders_and_empty_files() {
    let t = test_phone("create");
    let trip = t.phone.create_dir(INTERNAL, "Trip").unwrap();
    assert_eq!(trip, "/Internal shared storage/Trip");
    let nested = t.phone.create_dir(&trip, "Day 1").unwrap();
    assert_eq!(nested, "/Internal shared storage/Trip/Day 1");
    let notes = t.phone.create_file(&nested, "notes.txt").unwrap();
    assert_eq!(notes, "/Internal shared storage/Trip/Day 1/notes.txt");

    let entry = t.phone.stat(&notes).unwrap();
    assert!(!entry.is_dir);
    assert_eq!(entry.size, Some(0));
    assert_eq!(names(&t.phone, &trip), ["Day 1"]);
    assert!(t.internal_dir().join("Trip/Day 1/notes.txt").is_file());
}

#[test]
fn created_names_must_be_free_and_valid() {
    let t = test_phone("create-errors");
    let err = t.phone.create_dir(INTERNAL, "DCIM").unwrap_err();
    assert_eq!(err.kind(), ErrorKind::AlreadyExists);
    // Android ignores letter case, so this name is taken too.
    let err = t.phone.create_file(INTERNAL, "dcim").unwrap_err();
    assert_eq!(err.kind(), ErrorKind::AlreadyExists);
    let err = t.phone.create_dir(INTERNAL, "a/b").unwrap_err();
    assert!(matches!(phone_error(&err), PhoneError::InvalidName { .. }));
    let err = t.phone.create_dir("/", "Loose folder").unwrap_err();
    assert!(matches!(
        phone_error(&err),
        PhoneError::NotAllowedHere { .. }
    ));
    let err = t
        .phone
        .create_dir("/Internal shared storage/Download/readme.txt", "x")
        .unwrap_err();
    assert_eq!(err.kind(), ErrorKind::NotADirectory);
}

#[test]
fn rename_files_and_folders() {
    let t = test_phone("rename");
    let renamed = t
        .phone
        .rename("/Internal shared storage/Download/readme.txt", "README.md")
        .unwrap();
    assert_eq!(renamed, "/Internal shared storage/Download/README.md");
    assert_eq!(
        names(&t.phone, "/Internal shared storage/Download"),
        ["README.md"]
    );

    // A renamed folder's contents are reachable under the new name.
    let pictures = t
        .phone
        .rename("/Internal shared storage/DCIM", "Pictures")
        .unwrap();
    assert_eq!(
        names(&t.phone, &format!("{pictures}/Camera")),
        ["IMG_0001.jpg"]
    );
    let err = t.phone.list("/Internal shared storage/DCIM").unwrap_err();
    assert_eq!(err.kind(), ErrorKind::NotFound);
    assert!(t
        .internal_dir()
        .join("Pictures/Camera/IMG_0001.jpg")
        .is_file());

    // Changing only the letter case is allowed.
    let upper = t.phone.rename(&pictures, "PICTURES").unwrap();
    assert_eq!(upper, "/Internal shared storage/PICTURES");
}

#[test]
fn rename_never_replaces_an_existing_item() {
    let t = test_phone("rename-errors");
    let err = t
        .phone
        .rename("/Internal shared storage/Music", "download")
        .unwrap_err();
    assert_eq!(err.kind(), ErrorKind::AlreadyExists);
    assert_eq!(names(&t.phone, INTERNAL), ["DCIM", "Download", "Music"]);
    let err = t.phone.rename(SD_CARD, "Card").unwrap_err();
    assert!(matches!(
        phone_error(&err),
        PhoneError::NotAllowedHere { .. }
    ));
    let err = t
        .phone
        .rename("/Internal shared storage/Music", "")
        .unwrap_err();
    assert_eq!(err.kind(), ErrorKind::InvalidInput);
}

#[test]
fn a_phone_without_rename_says_so() {
    let t = test_phone_with("no-rename", |config| config.supports_rename = false);
    let err = t
        .phone
        .rename("/Internal shared storage/Music", "Songs")
        .unwrap_err();
    assert_eq!(err.kind(), ErrorKind::Unsupported);
    assert!(err.to_string().contains("renaming"), "{err}");
    assert_eq!(names(&t.phone, INTERNAL), ["DCIM", "Download", "Music"]);
}

#[test]
fn delete_files_and_whole_folders() {
    let t = test_phone("delete");
    t.phone
        .delete("/Internal shared storage/Download/readme.txt")
        .unwrap();
    assert!(names(&t.phone, "/Internal shared storage/Download").is_empty());

    // A folder with a subfolder and a file goes in one call.
    t.phone.delete("/Internal shared storage/DCIM").unwrap();
    assert_eq!(names(&t.phone, INTERNAL), ["Download", "Music"]);
    assert!(!t.internal_dir().join("DCIM").exists());

    let err = t.phone.delete("/Internal shared storage/DCIM").unwrap_err();
    assert_eq!(err.kind(), ErrorKind::NotFound);
    let err = t.phone.delete(SD_CARD).unwrap_err();
    assert!(matches!(
        phone_error(&err),
        PhoneError::NotAllowedHere { .. }
    ));
    let err = t.phone.delete("/").unwrap_err();
    assert!(matches!(
        phone_error(&err),
        PhoneError::NotAllowedHere { .. }
    ));
}

#[test]
fn changes_made_on_the_phone_show_up() {
    let t = test_phone("external");
    // Warm the cache.
    assert_eq!(
        names(&t.phone, "/Internal shared storage/DCIM/Camera"),
        ["IMG_0001.jpg"]
    );

    // The phone takes a photo and someone deletes the Music folder.
    write_file(&t.internal_dir().join("DCIM/Camera/IMG_0002.jpg"), b"new");
    fs::remove_dir(t.internal_dir().join("Music")).unwrap();
    rescan_virtual_device(&t.serial).unwrap();

    assert_eq!(
        names(&t.phone, "/Internal shared storage/DCIM/Camera"),
        ["IMG_0001.jpg", "IMG_0002.jpg"]
    );
    assert_eq!(names(&t.phone, INTERNAL), ["DCIM", "Download"]);
    let err = t.phone.list("/Internal shared storage/Music").unwrap_err();
    assert_eq!(err.kind(), ErrorKind::NotFound);
}

#[test]
fn re_keyed_handles_are_resolved_again() {
    let t = test_phone("rekey");
    assert_eq!(
        names(&t.phone, "/Internal shared storage/DCIM/Camera"),
        ["IMG_0001.jpg"]
    );
    // Android re-keys objects after a media rescan; the cached handle of
    // DCIM is now wrong.
    rekey_virtual_object(&t.serial, Path::new("DCIM")).unwrap();
    assert_eq!(names(&t.phone, "/Internal shared storage/DCIM"), ["Camera"]);

    rekey_virtual_object(&t.serial, Path::new("DCIM/Camera")).unwrap();
    let created = t
        .phone
        .create_dir("/Internal shared storage/DCIM/Camera", "Edited")
        .unwrap();
    assert_eq!(created, "/Internal shared storage/DCIM/Camera/Edited");
    assert!(t.internal_dir().join("DCIM/Camera/Edited").is_dir());
}

#[test]
fn a_read_only_storage_refuses_changes() {
    let t = test_phone_with("readonly", |config| config.storages[1].read_only = true);
    let err = t.phone.create_dir(SD_CARD, "New").unwrap_err();
    assert_eq!(err.kind(), ErrorKind::PermissionDenied);
    assert!(matches!(phone_error(&err), PhoneError::AccessDenied { .. }));
    assert!(err.to_string().contains("Pixel 8"), "{err}");
    let err = t.phone.delete("/SD card/Movies").unwrap_err();
    assert!(matches!(phone_error(&err), PhoneError::AccessDenied { .. }));
    // Reading still works, and nothing was deleted.
    assert_eq!(names(&t.phone, SD_CARD), ["Movies"]);
    assert_eq!(names(&t.phone, "/SD card/Movies"), ["clip.mp4"]);
}
