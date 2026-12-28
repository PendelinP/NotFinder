//! Icon packs (docs/specs/33-themes.md §6): a folder of images that
//! replace macOS icons. `folder.<img>` for folders, `file.<img>` for the
//! generic file, `<extension>.<img>` per extension and sidebar slugs
//! (`applications`, `desktop`, …) for the standard places.
//!
//! The icon cache asks [`image_for`] before rendering a macOS icon and
//! loads the image with [`load`].

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::{App, RenderImage};
use image::imageops::FilterType;
use nf_core::icon_key::IconKey;
use smallvec::SmallVec;

/// Image extensions, tried in this order; the first existing file wins.
pub const IMAGE_EXTENSIONS: [&str; 7] = ["png", "jpg", "jpeg", "gif", "tiff", "bmp", "webp"];

/// Pack images are decoded at this size (stretched to square), or larger
/// for larger icons.
pub const SIZE: u32 = 128;

/// The pack image named `stem` in `dir`, if there is one. Blocks.
pub fn find_image(dir: &Path, stem: &str) -> Option<PathBuf> {
    IMAGE_EXTENSIONS
        .iter()
        .map(|ext| dir.join(format!("{stem}.{ext}")))
        .find(|p| p.is_file())
}

/// The slug of a sidebar location.
pub fn place_slug(path: &Path, home: &Path) -> Option<&'static str> {
    if path == Path::new("/") {
        return Some("computer");
    }
    if path == Path::new("/Applications") {
        return Some("applications");
    }
    if path == home {
        return Some("home");
    }
    let rest = path.strip_prefix(home).ok()?;
    Some(match rest.to_str()? {
        "Desktop" => "desktop",
        "Documents" => "documents",
        "Downloads" => "downloads",
        "Pictures" => "pictures",
        "Music" => "music",
        "Movies" => "movies",
        _ => return None,
    })
}

/// The pack image names to try for an icon key, most specific first.
pub fn stems(key: &IconKey, home: &Path) -> Vec<String> {
    match key {
        IconKey::Folder => vec!["folder".into()],
        IconKey::Document | IconKey::Executable => vec!["file".into()],
        IconKey::Extension(ext) => vec![ext.to_lowercase()],
        IconKey::Computer(_) => Vec::new(),
        IconKey::Path(path) => place_slug(path, home)
            .map(|slug| vec![slug.to_string()])
            .unwrap_or_default(),
    }
}

/// The current pack folder, if one is chosen.
pub fn current(cx: &App) -> Option<PathBuf> {
    super::customization(cx).icon_pack.clone()
}

/// The pack image for `key`, if the current pack has one. Blocks briefly
/// (a few `stat` calls); the icon cache calls it off the main thread.
pub fn image_for(pack: &Path, key: &IconKey, home: &Path) -> Option<PathBuf> {
    stems(key, home)
        .iter()
        .find_map(|stem| find_image(pack, stem))
}

/// Decode a pack image for an icon `pixels` wide, at 128 × 128 or more.
/// Blocks.
pub fn load(path: &Path, pixels: u32) -> Option<Arc<RenderImage>> {
    let size = pixels.max(SIZE);
    let image = image::open(path)
        .map_err(|e| log::warn!("icon pack image {}: {e}", path.display()))
        .ok()?
        .resize_exact(size, size, FilterType::Lanczos3)
        .to_rgba8();
    // GPUI wants BGRA.
    let mut bgra = image;
    for px in bgra.pixels_mut() {
        px.0.swap(0, 2);
    }
    Some(Arc::new(RenderImage::new(SmallVec::from_elem(
        image::Frame::new(bgra),
        1,
    ))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugs() {
        let home = Path::new("/Users/me");
        assert_eq!(place_slug(Path::new("/"), home), Some("computer"));
        assert_eq!(place_slug(Path::new("/Users/me"), home), Some("home"));
        assert_eq!(
            place_slug(Path::new("/Users/me/Downloads"), home),
            Some("downloads")
        );
        assert_eq!(
            place_slug(Path::new("/Applications"), home),
            Some("applications")
        );
        assert_eq!(place_slug(Path::new("/Users/me/Code"), home), None);
    }

    #[test]
    fn names_per_key() {
        let home = Path::new("/Users/me");
        assert_eq!(stems(&IconKey::Folder, home), vec!["folder"]);
        assert_eq!(stems(&IconKey::Document, home), vec!["file"]);
        assert_eq!(stems(&IconKey::Extension("PDF".into()), home), vec!["pdf"]);
        assert!(stems(&IconKey::Path("/Applications/Mail.app".into()), home).is_empty());
    }

    #[test]
    fn finds_images_in_order() {
        let dir = std::env::temp_dir().join(format!("nf-icon-pack-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("folder.jpg"), b"x").unwrap();
        std::fs::write(dir.join("folder.webp"), b"x").unwrap();
        assert_eq!(find_image(&dir, "folder"), Some(dir.join("folder.jpg")));
        assert_eq!(find_image(&dir, "file"), None);
        let home = Path::new("/Users/me");
        assert_eq!(
            image_for(&dir, &IconKey::Folder, home),
            Some(dir.join("folder.jpg"))
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}
