//! Listing storages and folders, stat, and path resolution.

use std::io::ErrorKind;

use nf_core::vfs::{Vfs, VfsKind};
use nf_mtp::PhoneError;

use crate::support::*;

#[test]
fn root_lists_the_storages_as_folders() {
    let t = test_phone("root");
    let entries = t.phone.list("/").unwrap();
    let names: Vec<_> = entries.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["Internal shared storage", "SD card"]);
    assert!(entries.iter().all(|e| e.is_dir && e.size.is_none()));
}

#[test]
fn identity_and_title_strip() {
    let t = test_phone("identity");
    assert_eq!(t.phone.kind(), VfsKind::Phone);
    assert_eq!(t.phone.display_name(), "Pixel 8");
    assert_eq!(t.phone.id(), &t.id);
    assert_eq!(
        t.phone.display_url("/Internal shared storage/DCIM"),
        "mtp://Pixel 8/Internal shared storage/DCIM"
    );
    assert_eq!(t.phone.display_url("/"), "mtp://Pixel 8/");
}

#[test]
fn folders_list_with_sizes_and_dates() {
    let t = test_phone("folders");
    assert_eq!(names(&t.phone, INTERNAL), ["DCIM", "Download", "Music"]);
    assert_eq!(names(&t.phone, SD_CARD), ["Movies"]);
    assert!(names(&t.phone, "/Internal shared storage/Music").is_empty());

    let camera = t
        .phone
        .list("/Internal shared storage/DCIM/Camera")
        .unwrap();
    assert_eq!(camera.len(), 1);
    let photo = &camera[0];
    assert_eq!(photo.name, "IMG_0001.jpg");
    assert!(!photo.is_dir);
    assert_eq!(photo.size, Some(17));
    assert_eq!(photo.modified.map(mtime_secs), Some(PHOTO_TIME));

    let clip = t.phone.list("/SD card/Movies").unwrap();
    assert_eq!(clip[0].size, Some(5000));
}

#[test]
fn stat_items_folders_and_storages() {
    let t = test_phone("stat");
    let photo = t
        .phone
        .stat("/Internal shared storage/DCIM/Camera/IMG_0001.jpg")
        .unwrap();
    assert_eq!(photo.name, "IMG_0001.jpg");
    assert_eq!(photo.size, Some(17));
    assert!(!photo.is_dir);

    let dcim = t.phone.stat("/Internal shared storage/DCIM").unwrap();
    assert!(dcim.is_dir);
    assert_eq!(dcim.size, None);

    let storage = t.phone.stat("/SD card").unwrap();
    assert_eq!(storage.name, "SD card");
    assert!(storage.is_dir);
    assert!(t.phone.stat("/").unwrap().is_dir);
}

#[test]
fn paths_resolve_ignoring_letter_case_and_extra_slashes() {
    let t = test_phone("case");
    assert_eq!(
        names(&t.phone, "/internal shared storage/dcim/camera/"),
        ["IMG_0001.jpg"]
    );
    assert_eq!(names(&t.phone, "//SD card//Movies"), ["clip.mp4"]);
}

#[test]
fn missing_items_are_not_found() {
    let t = test_phone("missing");
    for path in [
        "/Internal shared storage/Nope",
        "/Internal shared storage/DCIM/Camera/IMG_0001.jpg/inside",
        "/USB stick",
    ] {
        let err = t.phone.list(path).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::NotFound, "{path}: {err}");
        assert!(matches!(phone_error(&err), PhoneError::NotFound { .. }));
    }
    let err = t.phone.stat("/Internal shared storage/Nope").unwrap_err();
    assert_eq!(err.kind(), ErrorKind::NotFound);
}

#[test]
fn listing_a_file_is_not_a_folder() {
    let t = test_phone("notafolder");
    let err = t
        .phone
        .list("/Internal shared storage/Download/readme.txt")
        .unwrap_err();
    assert_eq!(err.kind(), ErrorKind::NotADirectory);
    assert!(err.to_string().contains("readme.txt"), "{err}");
}

#[test]
fn space_reports_the_storage_size() {
    let t = test_phone("space");
    assert_eq!(t.phone.space("/").unwrap(), None);
    let space = t.phone.space("/SD card/Movies").unwrap().unwrap();
    assert_eq!(space.total, 32 << 30);
    assert!(space.free <= space.total);
}

#[test]
fn discovery_does_not_list_virtual_or_absent_phones() {
    // Discovery reads the real USB registry only; with no phone attached
    // to the build machine it finds nothing, and the registered virtual
    // phone is not a USB device.
    let _t = test_phone("discovery");
    let phones = nf_mtp::list_devices();
    assert!(phones.iter().all(|p| !p.id.as_str().contains("nf-mtp-")));
}
