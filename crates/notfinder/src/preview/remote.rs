//! Previews of items on servers and phones (spec 32 §8): images and PDFs up
//! to 40 MB are downloaded to a per-file temporary copy (a fresh copy each
//! time) and previewed like local files.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;

use nf_core::vfs::Vfs;

use super::choose::remote_previewable;
use super::content::{build as build_local, BuildRequest, PreviewContent};

/// The folder that holds the temporary copy of `remote_path`: unique per
/// connection and path, so the original file name (and extension) is kept.
fn copy_dir(vfs: &dyn Vfs, remote_path: &str) -> PathBuf {
    let mut hasher = DefaultHasher::new();
    vfs.display_url(remote_path).hash(&mut hasher);
    std::env::temp_dir()
        .join("NotFinder Previews")
        .join(format!("{:016x}", hasher.finish()))
}

/// Download and build. `request.path` is the remote path; `size` the
/// listing's size. Oversized, unsupported or failed items give "No
/// preview".
pub fn build(vfs: &dyn Vfs, mut request: BuildRequest, size: Option<u64>) -> PreviewContent {
    if !remote_previewable(&request.name, size) {
        return PreviewContent::NoPreview;
    }
    let remote_path = crate::remote::guard::remote_path(&request.path)
        .unwrap_or_else(|| request.path.to_string_lossy().into_owned());
    let dir = copy_dir(vfs, &remote_path);
    // A fresh copy each time: the remote may have changed.
    let _ = std::fs::remove_dir_all(&dir);
    if let Err(e) = std::fs::create_dir_all(&dir) {
        log::debug!("can't create {}: {e}", dir.display());
        return PreviewContent::NoPreview;
    }
    match vfs.download(&remote_path, &dir, &|_| {}) {
        Ok(local) => {
            request.path = local;
            request.remote = true;
            build_local(&request)
        }
        Err(e) => {
            log::debug!("preview download of {remote_path} failed: {e}");
            PreviewContent::NoPreview
        }
    }
}
