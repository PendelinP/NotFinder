//! Copying files and folders to and from the phone.

use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;
use std::sync::atomic::Ordering;

use nf_core::vfs::Vfs;
use nf_mtp::PhoneError;

use crate::support::*;

fn no_progress(_: u64) {}

#[test]
fn file_round_trip() {
    let t = test_phone("file-trip");
    let mac = tempfile::tempdir().unwrap();
    let original = mac.path().join("report.pdf");
    let contents: Vec<u8> = (0..3_500_000u32).map(|i| (i % 251) as u8).collect();
    write_file(&original, &contents);

    let (last, progress) = recorder();
    let remote = t
        .phone
        .upload(&original, "/Internal shared storage/Download", &progress)
        .unwrap();
    assert_eq!(remote, "/Internal shared storage/Download/report.pdf");
    assert_eq!(last.load(Ordering::SeqCst), contents.len());
    let entry = t.phone.stat(&remote).unwrap();
    assert_eq!(entry.size, Some(contents.len() as u64));
    assert_eq!(
        fs::read(t.internal_dir().join("Download/report.pdf")).unwrap(),
        contents
    );

    let back = tempfile::tempdir().unwrap();
    let (last, progress) = recorder();
    let local = t.phone.download(&remote, back.path(), &progress).unwrap();
    assert_eq!(local, back.path().join("report.pdf"));
    assert_eq!(fs::read(&local).unwrap(), contents);
    assert_eq!(last.load(Ordering::SeqCst), contents.len());
}

#[test]
fn empty_files_round_trip() {
    let t = test_phone("empty-trip");
    let mac = tempfile::tempdir().unwrap();
    let empty = mac.path().join(".nomedia");
    write_file(&empty, b"");
    let remote = t.phone.upload(&empty, INTERNAL, &no_progress).unwrap();
    let back = tempfile::tempdir().unwrap();
    let local = t
        .phone
        .download(&remote, back.path(), &no_progress)
        .unwrap();
    assert_eq!(fs::read(local).unwrap(), b"");
}

#[test]
fn uploads_never_overwrite() {
    let t = test_phone("upload-exists");
    let mac = tempfile::tempdir().unwrap();
    let readme = mac.path().join("README.TXT");
    write_file(&readme, b"other text");
    // "readme.txt" is already in Download; letter case doesn't matter.
    let err = t
        .phone
        .upload(&readme, "/Internal shared storage/Download", &no_progress)
        .unwrap_err();
    assert_eq!(err.kind(), ErrorKind::AlreadyExists);
    assert!(
        matches!(phone_error(&err), PhoneError::AlreadyExists { name } if name == "README.TXT")
    );
    assert_eq!(
        fs::read(t.internal_dir().join("Download/readme.txt")).unwrap(),
        b"hello phone"
    );

    let folder = mac.path().join("Music");
    fs::create_dir(&folder).unwrap();
    let err = t.phone.upload(&folder, INTERNAL, &no_progress).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::AlreadyExists);
}

#[test]
fn downloads_never_overwrite() {
    let t = test_phone("download-exists");
    let mac = tempfile::tempdir().unwrap();
    let local = mac.path().join("readme.txt");
    write_file(&local, b"keep me");
    let err = t
        .phone
        .download(
            "/Internal shared storage/Download/readme.txt",
            mac.path(),
            &no_progress,
        )
        .unwrap_err();
    assert_eq!(err.kind(), ErrorKind::AlreadyExists);
    assert_eq!(fs::read(&local).unwrap(), b"keep me");

    fs::create_dir(mac.path().join("DCIM")).unwrap();
    let err = t
        .phone
        .download("/Internal shared storage/DCIM", mac.path(), &no_progress)
        .unwrap_err();
    assert_eq!(err.kind(), ErrorKind::AlreadyExists);
    assert!(fs::read_dir(mac.path().join("DCIM"))
        .unwrap()
        .next()
        .is_none());
}

#[test]
fn folder_round_trip() {
    let t = test_phone("folder-trip");
    let mac = tempfile::tempdir().unwrap();
    let album = mac.path().join("Album");
    write_file(&album.join("cover.png"), &[1u8; 70_000]);
    write_file(&album.join("Side A/01 Intro.flac"), &[2u8; 1000]);
    write_file(&album.join("Side A/02 Song.flac"), &[3u8; 2000]);
    write_file(&album.join("Side B/Bonus/hidden.txt"), b"bonus");
    fs::create_dir(album.join("Empty")).unwrap();
    write_file(&album.join(".DS_Store"), b"finder junk");

    let (last, progress) = recorder();
    let remote = t
        .phone
        .upload(&album, "/Internal shared storage/Music", &progress)
        .unwrap();
    assert_eq!(remote, "/Internal shared storage/Music/Album");
    assert_eq!(last.load(Ordering::SeqCst), 70_000 + 1000 + 2000 + 5);
    assert_eq!(
        names(&t.phone, &remote),
        ["Empty", "Side A", "Side B", "cover.png"]
    );
    assert_eq!(
        names(&t.phone, &format!("{remote}/Side A")),
        ["01 Intro.flac", "02 Song.flac"]
    );

    let back = tempfile::tempdir().unwrap();
    let (last, progress) = recorder();
    let local = t.phone.download(&remote, back.path(), &progress).unwrap();
    assert_eq!(local, back.path().join("Album"));
    assert_eq!(last.load(Ordering::SeqCst), 70_000 + 1000 + 2000 + 5);

    fs::remove_file(album.join(".DS_Store")).unwrap();
    assert_eq!(tree(&local), tree(&album));
}

#[test]
fn a_whole_storage_can_be_downloaded() {
    let t = test_phone("storage-download");
    let back = tempfile::tempdir().unwrap();
    let local = t
        .phone
        .download(SD_CARD, back.path(), &no_progress)
        .unwrap();
    assert_eq!(local, back.path().join("SD card"));
    assert_eq!(
        fs::read(local.join("Movies/clip.mp4")).unwrap(),
        vec![7u8; 5000]
    );

    let err = t
        .phone
        .download("/", back.path(), &no_progress)
        .unwrap_err();
    assert!(matches!(
        phone_error(&err),
        PhoneError::NotAllowedHere { .. }
    ));
}

#[test]
fn dates_survive_the_round_trip() {
    let t = test_phone("dates");
    // The seeded photo is dated PHOTO_TIME on the phone.
    let back = tempfile::tempdir().unwrap();
    let photo = t
        .phone
        .download(
            "/Internal shared storage/DCIM/Camera/IMG_0001.jpg",
            back.path(),
            &no_progress,
        )
        .unwrap();
    assert_eq!(
        mtime_secs(fs::metadata(&photo).unwrap().modified().unwrap()),
        PHOTO_TIME
    );

    // An uploaded file keeps its local date on the phone.
    let mac = tempfile::tempdir().unwrap();
    let doc = mac.path().join("old.txt");
    write_file(&doc, b"from last summer");
    set_mtime(&doc, PHOTO_TIME + 3600);
    let remote = t.phone.upload(&doc, INTERNAL, &no_progress).unwrap();
    let entry = t.phone.stat(&remote).unwrap();
    assert_eq!(entry.modified.map(mtime_secs), Some(PHOTO_TIME + 3600));
}

#[test]
fn uploading_into_missing_or_odd_places_fails_cleanly() {
    let t = test_phone("upload-odd");
    let mac = tempfile::tempdir().unwrap();
    let file = mac.path().join("a.txt");
    write_file(&file, b"a");

    let err = t.phone.upload(&file, "/", &no_progress).unwrap_err();
    assert!(matches!(
        phone_error(&err),
        PhoneError::NotAllowedHere { .. }
    ));
    let err = t
        .phone
        .upload(&file, "/Internal shared storage/Nowhere", &no_progress)
        .unwrap_err();
    assert_eq!(err.kind(), ErrorKind::NotFound);
    let err = t
        .phone
        .upload(&mac.path().join("missing.txt"), INTERNAL, &no_progress)
        .unwrap_err();
    assert_eq!(err.kind(), ErrorKind::NotFound);
    assert_eq!(PhoneError::from_io(&err), None, "a local error stays local");

    let missing_dir = PathBuf::from("/definitely/not/here");
    let err = t
        .phone
        .download(
            "/Internal shared storage/Download/readme.txt",
            &missing_dir,
            &no_progress,
        )
        .unwrap_err();
    assert_eq!(err.kind(), ErrorKind::NotFound);
}
