//! Which files Quick Actions apply to and what they write (spec 26).
//! Pure and tested.

use nf_core::entry::extension_of;
use nf_i18n::tf;

use crate::actions::image_tools::ImageFormat;

/// Image types for Quick Actions (case-insensitive extension).
pub const IMAGE_EXTENSIONS: &[&str] = &[
    "jpg", "jpeg", "png", "gif", "heic", "heif", "tiff", "tif", "bmp", "webp",
];

/// What a single item is, for Quick Actions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileType {
    /// A raster image in one of [`IMAGE_EXTENSIONS`].
    Image,
    Pdf,
    Other,
}

/// The Quick Actions type of an item named `name` (folders are `Other`).
pub fn file_type(name: &str, is_dir: bool) -> FileType {
    if is_dir {
        return FileType::Other;
    }
    match extension_of(name).as_deref() {
        Some("pdf") => FileType::Pdf,
        Some(ext) if IMAGE_EXTENSIONS.contains(&ext) => FileType::Image,
        _ => FileType::Other,
    }
}

impl ImageFormat {
    pub const ALL: [ImageFormat; 3] = [ImageFormat::Jpeg, ImageFormat::Png, ImageFormat::Heic];

    /// "JPEG", for "Convert to JPEG".
    pub fn label(self) -> &'static str {
        match self {
            ImageFormat::Jpeg => "JPEG",
            ImageFormat::Png => "PNG",
            ImageFormat::Heic => "HEIC",
        }
    }

    /// The extension of a converted file.
    pub fn extension(self) -> &'static str {
        match self {
            ImageFormat::Jpeg => "jpg",
            ImageFormat::Png => "png",
            ImageFormat::Heic => "heic",
        }
    }

    /// The format name `sips -s format` takes.
    pub fn sips_format(self) -> &'static str {
        match self {
            ImageFormat::Jpeg => "jpeg",
            ImageFormat::Png => "png",
            ImageFormat::Heic => "heic",
        }
    }

    /// Whether a file with extension `ext` (lowercase) is already in this
    /// format.
    fn is_format_of(self, ext: &str) -> bool {
        match self {
            ImageFormat::Jpeg => matches!(ext, "jpg" | "jpeg"),
            ImageFormat::Png => ext == "png",
            ImageFormat::Heic => matches!(ext, "heic" | "heif"),
        }
    }
}

/// The "Convert to …" entries for an image: every format except its own.
pub fn conversions_for(name: &str) -> Vec<ImageFormat> {
    let ext = extension_of(name).unwrap_or_default();
    ImageFormat::ALL
        .into_iter()
        .filter(|f| !f.is_format_of(&ext))
        .collect()
}

/// The file name without its extension ("photo" for "photo.jpg").
pub fn stem(name: &str) -> &str {
    match name.rfind('.') {
        Some(dot) if dot > 0 => &name[..dot],
        _ => name,
    }
}

/// The stem of Remove Background's result: "<stem> (no background)".
pub fn cutout_stem(name: &str) -> String {
    tf!("{} (no background)", stem(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_types() {
        assert_eq!(file_type("a.JPG", false), FileType::Image);
        assert_eq!(file_type("scan.tif", false), FileType::Image);
        assert_eq!(file_type("b.webp", false), FileType::Image);
        assert_eq!(file_type("doc.PDF", false), FileType::Pdf);
        assert_eq!(file_type("vector.svg", false), FileType::Other);
        assert_eq!(file_type("pics.png", true), FileType::Other);
        assert_eq!(file_type("png", false), FileType::Other);
    }

    #[test]
    fn conversions_skip_the_own_format() {
        use ImageFormat::*;
        assert_eq!(conversions_for("a.jpeg"), vec![Png, Heic]);
        assert_eq!(conversions_for("a.PNG"), vec![Jpeg, Heic]);
        assert_eq!(conversions_for("a.heif"), vec![Jpeg, Png]);
        assert_eq!(conversions_for("a.gif"), vec![Jpeg, Png, Heic]);
    }

    #[test]
    fn stems() {
        assert_eq!(stem("photo.jpg"), "photo");
        assert_eq!(stem("my.photo.png"), "my.photo");
        assert_eq!(stem(".hidden"), ".hidden");
        assert_eq!(stem("plain"), "plain");
        assert_eq!(cutout_stem("Cat.heic"), "Cat (no background)");
    }
}
