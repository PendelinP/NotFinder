//! Choosing the preview type for a path (spec 32 §3). Pure.

use nf_core::archive::{archive_kind, ArchiveKind};
use nf_core::entry::extension_of;

const VIDEO: &[&str] = &["mov", "mp4", "m4v", "avi", "mkv", "webm", "3gp", "mts"];
const AUDIO: &[&str] = &[
    "mp3", "m4a", "aac", "wav", "flac", "aiff", "aif", "caf", "opus", "m4b", "alac",
];
/// AVFoundation can't play these.
const UNPLAYABLE: &[&str] = &["mkv", "webm", "opus"];
const MARKDOWN: &[&str] = &["md", "markdown", "mdown", "mkd"];
/// Images (spec 32 §8: the only remote previews besides PDF).
const IMAGES: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "bmp", "tif", "tiff", "webp", "heic", "heif", "ico", "icns",
    "svg", "avif",
];
/// Types Quick Look renders better than a text attempt (rule 7).
const QUICKLOOK_FIRST: &[&str] = &[
    "pdf", "doc", "docx", "xls", "xlsx", "xlsm", "xlsb", "ppt", "pptx", "pages", "numbers", "key",
    "rtf", "rtfd", "psd", "ai", "eps", "dng", "cr2", "cr3", "nef", "arw", "raf", "orf", "rw2",
    "usdz", "obj", "stl", "ttf", "otf", "ttc", "epub",
];

/// What kind of preview to build.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Plan {
    /// A folder: its listing.
    Folder,
    /// An app or other package: its Quick Look thumbnail (folder listing if
    /// Quick Look has none).
    Package,
    Archive(ArchiveKind),
    Media {
        video: bool,
        playable: bool,
    },
    /// Markdown if the file reads as text.
    Markdown,
    /// A CSV (`,`) or TSV (`\t`) table if the file reads as text.
    Table(u8),
    /// The continuous PDF view.
    Pdf,
    /// Skip the text attempt: Quick Look thumbnail.
    Thumbnail,
    /// Text if the file reads as text, else a Quick Look thumbnail.
    TextOrThumbnail,
}

/// Rules 2–9 of spec 32 §3 for an item that exists. `pdf_pages` is the
/// "Preview page controls" setting.
pub fn plan(name: &str, is_dir: bool, is_package: bool, pdf_pages: bool) -> Plan {
    if is_dir {
        return if is_package {
            Plan::Package
        } else {
            Plan::Folder
        };
    }
    if let Some(kind) = archive_kind(name) {
        return Plan::Archive(kind);
    }
    let ext = extension_of(name).unwrap_or_default();
    let ext = ext.as_str();
    let video = VIDEO.contains(&ext);
    if video || AUDIO.contains(&ext) {
        return Plan::Media {
            video,
            playable: !UNPLAYABLE.contains(&ext),
        };
    }
    match ext {
        e if MARKDOWN.contains(&e) => Plan::Markdown,
        "csv" => Plan::Table(b','),
        "tsv" => Plan::Table(b'\t'),
        "pdf" if pdf_pages => Plan::Pdf,
        e if IMAGES.contains(&e) || QUICKLOOK_FIRST.contains(&e) => Plan::Thumbnail,
        _ => Plan::TextOrThumbnail,
    }
}

/// Remote items: only images and PDFs up to 40 MB are previewed (spec 32
/// §8).
pub fn remote_previewable(name: &str, size: Option<u64>) -> bool {
    const LIMIT: u64 = 40 * 1000 * 1000;
    let ext = extension_of(name).unwrap_or_default();
    (ext == "pdf" || IMAGES.contains(&ext.as_str())) && size.is_some_and(|s| s <= LIMIT)
}

/// True for names that should get a white page behind their thumbnail
/// (documents whose pages may be transparent).
pub fn wants_white_page(name: &str) -> bool {
    extension_of(name).is_some_and(|e| e == "pdf" || e == "ai" || e == "eps")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_and_packages() {
        assert_eq!(plan("Docs", true, false, true), Plan::Folder);
        assert_eq!(plan("Safari.app", true, true, true), Plan::Package);
    }

    #[test]
    fn by_extension() {
        assert_eq!(
            plan("a.tar.gz", false, false, true),
            Plan::Archive(ArchiveKind::Tar)
        );
        assert_eq!(
            plan("clip.MOV", false, false, true),
            Plan::Media {
                video: true,
                playable: true
            }
        );
        assert_eq!(
            plan("clip.webm", false, false, true),
            Plan::Media {
                video: true,
                playable: false
            }
        );
        assert_eq!(
            plan("song.opus", false, false, true),
            Plan::Media {
                video: false,
                playable: false
            }
        );
        assert_eq!(plan("README.md", false, false, true), Plan::Markdown);
        assert_eq!(plan("data.csv", false, false, true), Plan::Table(b','));
        assert_eq!(plan("data.tsv", false, false, true), Plan::Table(b'\t'));
        assert_eq!(plan("doc.pdf", false, false, true), Plan::Pdf);
        assert_eq!(plan("doc.pdf", false, false, false), Plan::Thumbnail);
        assert_eq!(plan("photo.heic", false, false, true), Plan::Thumbnail);
        assert_eq!(plan("Report.docx", false, false, true), Plan::Thumbnail);
        assert_eq!(plan("main.rs", false, false, true), Plan::TextOrThumbnail);
        assert_eq!(plan("Makefile", false, false, true), Plan::TextOrThumbnail);
        assert_eq!(plan("a.gz", false, false, true), Plan::TextOrThumbnail);
    }

    #[test]
    fn remote_rules() {
        assert!(remote_previewable("a.jpg", Some(1000)));
        assert!(remote_previewable("a.PDF", Some(40_000_000)));
        assert!(!remote_previewable("a.pdf", Some(40_000_001)));
        assert!(!remote_previewable("a.txt", Some(10)));
        assert!(!remote_previewable("a.png", None));
    }
}
