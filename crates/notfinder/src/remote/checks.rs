//! End-to-end checks of remote items through the app's own code, against
//! a real `sftp` talking to macOS's local `sftp-server` over pipes (no ssh,
//! no network). Skipped when `sftp-server` isn't there.

use std::path::{Path, PathBuf};

use nf_core::vfs::Vfs;

use super::guard::entry_path;
use crate::preview::content::{BuildRequest, PreviewContent};

const SFTP_SERVER: &str = "/usr/libexec/sftp-server";

fn local_sftp() -> Option<nf_remote::SftpVfs> {
    if !Path::new(SFTP_SERVER).exists() {
        return None;
    }
    let options = nf_remote::Options {
        use_ssh_config: false,
        socket_dir: std::env::temp_dir(),
        askpass: None,
        sftp_server: Some(PathBuf::from(SFTP_SERVER)),
    };
    Some(nf_remote::SftpVfs::new(
        nf_remote::ServerConfig::new("localhost", "", None),
        options,
    ))
}

fn request(path: PathBuf, name: &str) -> BuildRequest {
    BuildRequest {
        path,
        name: name.into(),
        folders: true,
        pdf_pages: false,
        dark: false,
        remote: false,
    }
}

#[test]
fn remote_previews_download_the_item_behind_its_listing_path() {
    let Some(vfs) = local_sftp() else {
        return;
    };
    let dir = std::env::temp_dir().join(format!("nf-remote-check-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let root = dir.canonicalize().unwrap();
    let remote_dir = root.to_string_lossy().into_owned();
    image::RgbImage::from_pixel(64, 48, image::Rgb([200, 30, 30]))
        .save(root.join("red.png"))
        .unwrap();
    std::fs::write(root.join("notes.txt"), "text").unwrap();
    let listing = vfs.list(&remote_dir).unwrap();
    let png = listing.iter().find(|e| e.name == "red.png").unwrap();

    // The listing entry's path is under /dev/null; the preview fetches the
    // remote file behind it and builds an image.
    let content = crate::preview::remote::build(
        &vfs,
        request(entry_path(&remote_dir, "red.png"), "red.png"),
        png.size,
    );
    assert!(
        matches!(content, PreviewContent::Image(_)),
        "no image preview: {}",
        match content {
            PreviewContent::NoPreview => "NoPreview",
            _ => "something else",
        }
    );
    // Only images and PDFs are fetched; other files show no preview.
    let content = crate::preview::remote::build(
        &vfs,
        request(entry_path(&remote_dir, "notes.txt"), "notes.txt"),
        Some(4),
    );
    assert!(matches!(content, PreviewContent::NoPreview));
    // Too big (over 40 MB by the listing's size): not downloaded.
    let content = crate::preview::remote::build(
        &vfs,
        request(entry_path(&remote_dir, "red.png"), "red.png"),
        Some(50_000_000),
    );
    let _ = std::fs::remove_dir_all(&dir);
    assert!(matches!(content, PreviewContent::NoPreview));
}
