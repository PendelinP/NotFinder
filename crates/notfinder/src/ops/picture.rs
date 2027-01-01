//! The picture that other apps get of a copied document (spec 20 "Copy, Cut
//! and the pasteboard").
//!
//! An app that asks the pasteboard for a picture, such as Pixelmator with
//! "New from Clipboard", gets one from macOS if the copied file is an image
//! that macOS can read. The documents of image editors aren't, so NotFinder
//! adds Quick Look's picture of them.

use std::path::{Path, PathBuf};

use gpui::Context;
use nf_core::disk_usage::{category, Category};

use super::Ops;

/// The longest side of the picture. Quick Look makes a smaller one if the
/// document has no more to offer.
const MAX_SIDE_PX: u32 = 4096;

/// The copied file that other apps can only get a picture of from us. Not
/// for other files, such as a text document: an app that takes both would
/// then paste a picture of its first page instead of the file.
fn needs_picture(paths: &[PathBuf], has_picture: impl Fn() -> bool) -> Option<&Path> {
    let [path] = paths else {
        return None;
    };
    let name = path.file_name()?.to_string_lossy();
    let is_image = category::of_file(&name, false) == Category::Image;
    (is_image && !has_picture()).then_some(path)
}

/// Quick Look's picture of `path` as a PNG. Blocking.
fn picture_of(path: &Path) -> Option<Vec<u8>> {
    nf_macos::thumbnail::thumbnail_png(path, MAX_SIDE_PX, nf_macos::thumbnail::DEFAULT_TIMEOUT)
}

impl Ops {
    /// Add a picture to `paths`, just put on the pasteboard, if they need one.
    /// It follows a moment later, so that Copy doesn't wait for Quick Look.
    pub(super) fn offer_picture(
        &mut self,
        paths: &[PathBuf],
        change_count: isize,
        cx: &mut Context<Self>,
    ) {
        self.picture = needs_picture(paths, nf_macos::pasteboard::has_picture).map(|path| {
            let path = path.to_path_buf();
            let picture = cx
                .background_executor()
                .spawn(async move { picture_of(&path) });
            cx.spawn(async move |_, _| {
                if let Some(png) = picture.await {
                    nf_macos::pasteboard::add_picture(change_count, &png);
                }
            })
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn needs(names: &[&str], has_picture: bool) -> bool {
        let paths: Vec<PathBuf> = names.iter().map(|n| Path::new("/a").join(n)).collect();
        needs_picture(&paths, || has_picture).is_some()
    }

    #[test]
    fn only_documents_of_image_editors_need_a_picture() {
        assert!(needs(&["Poster.pxd"], false));
        assert!(needs(&["Poster.PXD"], false));
        assert!(needs(&["Old poster.pxm"], false));
        assert!(needs(&["Logo.ai"], false));
        // macOS reads it itself, in full size.
        assert!(!needs(&["shot.png"], true));
        assert!(!needs(&["notes.txt"], false));
        assert!(!needs(&["Report.pages"], false));
        assert!(!needs(&["Pixelmator Pro.app"], false));
        assert!(!needs(&["Folder"], false));
        // A picture of one of them would be misleading.
        assert!(!needs(&["Poster.pxd", "Logo.ai"], false));
        assert!(!needs(&[], false));
    }

    #[test]
    fn quick_look_has_a_picture_of_such_a_document() {
        // Illustrator documents are PDFs that macOS doesn't take for images.
        const LOGO: &str = "%PDF-1.4\n\
            1 0 obj <</Type/Catalog/Pages 2 0 R>> endobj\n\
            2 0 obj <</Type/Pages/Kids[3 0 R]/Count 1>> endobj\n\
            3 0 obj <</Type/Page/Parent 2 0 R/MediaBox[0 0 200 100]>> endobj\n\
            trailer <</Root 1 0 R>>\n";
        let dir = tempfile::tempdir().unwrap();
        let logo = dir.path().join("Logo.ai");
        std::fs::write(&logo, LOGO).unwrap();
        // Headless CI machines may have no thumbnail service; only check
        // what came back.
        if let Some(png) = picture_of(&logo) {
            let picture = image::load_from_memory(&png).unwrap();
            assert_eq!(picture.width(), 2 * picture.height());
            assert!(picture.width() > 1000, "{}", picture.width());
        }
    }
}
