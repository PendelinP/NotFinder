//! What kind of data a file is, for the colours of the disk usage map
//! (docs/specs/40-extended-features.md F28 "Colours").
//!
//! Decided by the file's extension, except that everything inside a
//! developer folder (`node_modules`, `target`, `.git`, `DerivedData`, …)
//! counts as Developer: those are the folders that grow quietly and can be
//! rebuilt.
//!
//! The app also uses it to tell which copied documents are images.

use nf_i18n::{tr, tr_in};

use crate::entry::extension_of;

/// The categories, in legend order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Category {
    Video,
    Image,
    Audio,
    Document,
    /// Archives and disk images (`.zip`, `.dmg`, `.iso`, …).
    Archive,
    /// Apps and other packages that run (`.app`, `.framework`, …).
    App,
    Developer,
    Other,
}

impl Category {
    pub const COUNT: usize = 8;

    pub const ALL: [Category; Category::COUNT] = [
        Category::Video,
        Category::Image,
        Category::Audio,
        Category::Document,
        Category::Archive,
        Category::App,
        Category::Developer,
        Category::Other,
    ];

    /// The label in the legend.
    pub fn label(self) -> &'static str {
        match self {
            Category::Video => tr("Videos"),
            Category::Image => tr("Images"),
            Category::Audio => tr("Audio"),
            Category::Document => tr("Documents"),
            Category::Archive => tr("Archives and disk images"),
            Category::App => tr("Apps"),
            Category::Developer => tr_in("kind of files", "Developer"),
            Category::Other => tr("Other"),
        }
    }

    pub fn index(self) -> usize {
        self as usize
    }
}

const VIDEO: &[&str] = &[
    "mov", "mp4", "m4v", "mkv", "avi", "wmv", "webm", "mpg", "mpeg", "mts", "m2ts", "3gp", "braw",
    "r3d", "prproj",
];
const IMAGE: &[&str] = &[
    "jpg", "jpeg", "png", "gif", "heic", "heif", "tif", "tiff", "bmp", "webp", "raw", "cr2", "cr3",
    "nef", "arw", "dng", "orf", "raf", "psd", "psb", "ai", "svg", "ico", "icns", "sketch", "fig",
    "xcf", "afphoto", "afdesign", "pxd", "pxm",
];
const AUDIO: &[&str] = &[
    "mp3", "m4a", "aac", "wav", "aif", "aiff", "flac", "alac", "ogg", "opus", "caf", "mid", "midi",
    "m4b", "m4p",
];
const DOCUMENT: &[&str] = &[
    "pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "odt", "ods", "odp", "rtf", "txt", "md",
    "csv", "epub", "mobi", "azw3", "eml", "emlx", "mbox", "tex",
];
const ARCHIVE: &[&str] = &[
    "zip",
    "dmg",
    "iso",
    "img",
    "tar",
    "gz",
    "tgz",
    "bz2",
    "xz",
    "zst",
    "7z",
    "rar",
    "xip",
    "pkg",
    "mpkg",
    "sparseimage",
    "vdi",
    "vmdk",
    "qcow2",
    "vhd",
    "vhdx",
    "ipsw",
    "jar",
    "whl",
    "cab",
];
const DEVELOPER: &[&str] = &[
    "rs",
    "py",
    "js",
    "mjs",
    "cjs",
    "ts",
    "tsx",
    "jsx",
    "c",
    "cc",
    "cpp",
    "h",
    "hpp",
    "m",
    "mm",
    "go",
    "java",
    "kt",
    "rb",
    "swift",
    "zig",
    "sh",
    "json",
    "toml",
    "yaml",
    "yml",
    "html",
    "css",
    "scss",
    "o",
    "a",
    "dylib",
    "so",
    "rlib",
    "rmeta",
    "d",
    "class",
    "pyc",
    "wasm",
    "map",
    "lock",
    "sqlite",
    "db",
    "log",
    "pch",
    "pcm",
    "swiftmodule",
    "swiftdoc",
    "dia",
    "dat",
    "idx",
    "pack",
];

/// Packages counted by what they hold rather than as apps.
const PACKAGE_CATEGORIES: &[(&str, Category)] = &[
    ("photoslibrary", Category::Image),
    ("photolibrary", Category::Image),
    ("fcpbundle", Category::Video),
    ("imovielibrary", Category::Video),
    ("tvlibrary", Category::Video),
    ("musiclibrary", Category::Audio),
    ("logicx", Category::Audio),
    ("band", Category::Audio),
    ("rtfd", Category::Document),
    ("pages", Category::Document),
    ("numbers", Category::Document),
    ("key", Category::Document),
    ("sparsebundle", Category::Archive),
    ("pkg", Category::Archive),
    ("mpkg", Category::Archive),
    ("xcodeproj", Category::Developer),
    ("xcworkspace", Category::Developer),
    ("xcarchive", Category::Developer),
    ("playground", Category::Developer),
    ("dsym", Category::Developer),
    ("docset", Category::Developer),
];

/// Folders whose contents count as Developer, wherever they are.
const DEVELOPER_DIRS: &[&str] = &[
    "node_modules",
    ".git",
    "target",
    "DerivedData",
    "CoreSimulator",
    "Pods",
    "Carthage",
    ".build",
    "__pycache__",
    "venv",
    ".venv",
    "site-packages",
    ".gradle",
    ".m2",
    ".cargo",
    ".rustup",
    ".npm",
    ".pnpm-store",
    ".yarn",
    ".nvm",
    ".pyenv",
    ".conda",
    "bower_components",
    ".next",
    ".nuxt",
    ".turbo",
    ".cache",
];

fn has(list: &[&str], ext: &str) -> bool {
    list.iter().any(|e| e.eq_ignore_ascii_case(ext))
}

/// Whether everything below a folder of this name counts as Developer.
pub fn is_developer_dir(name: &str) -> bool {
    DEVELOPER_DIRS.contains(&name)
}

/// The category of a file named `name`; `in_developer` when one of its
/// folders is a developer folder.
pub fn of_file(name: &str, in_developer: bool) -> Category {
    if in_developer {
        return Category::Developer;
    }
    let Some(ext) = extension_of(name) else {
        return Category::Other;
    };
    if has(VIDEO, &ext) {
        Category::Video
    } else if has(IMAGE, &ext) {
        Category::Image
    } else if has(AUDIO, &ext) {
        Category::Audio
    } else if has(DOCUMENT, &ext) {
        Category::Document
    } else if has(ARCHIVE, &ext) {
        Category::Archive
    } else if has(DEVELOPER, &ext) {
        Category::Developer
    } else {
        Category::Other
    }
}

/// The category of a package (a folder shown as one item) named `name`.
pub fn of_package(name: &str, in_developer: bool) -> Category {
    if in_developer {
        return Category::Developer;
    }
    let ext = extension_of(name).unwrap_or_default();
    PACKAGE_CATEGORIES
        .iter()
        .find(|(e, _)| e.eq_ignore_ascii_case(&ext))
        .map(|(_, c)| *c)
        .unwrap_or(Category::App)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_by_extension() {
        assert_eq!(of_file("Urlaub.MOV", false), Category::Video);
        assert_eq!(of_file("shot.heic", false), Category::Image);
        assert_eq!(of_file("Poster.pxd", false), Category::Image);
        assert_eq!(of_file("song.flac", false), Category::Audio);
        assert_eq!(of_file("Steuer.pdf", false), Category::Document);
        assert_eq!(of_file("macOS.dmg", false), Category::Archive);
        assert_eq!(of_file("main.rs", false), Category::Developer);
        assert_eq!(of_file("README", false), Category::Other);
        assert_eq!(of_file(".zshrc", false), Category::Other);
    }

    #[test]
    fn developer_folders_win() {
        assert!(is_developer_dir("node_modules"));
        assert!(!is_developer_dir("Movies"));
        assert_eq!(of_file("logo.png", true), Category::Developer);
        assert_eq!(of_package("Helper.app", true), Category::Developer);
    }

    #[test]
    fn packages_by_what_they_hold() {
        assert_eq!(of_package("Safari.app", false), Category::App);
        assert_eq!(
            of_package("Photos Library.photoslibrary", false),
            Category::Image
        );
        assert_eq!(of_package("Projects.fcpbundle", false), Category::Video);
        assert_eq!(
            of_package("NotFinder.xcodeproj", false),
            Category::Developer
        );
    }

    #[test]
    fn legend_order_matches_indices() {
        for (i, c) in Category::ALL.iter().enumerate() {
            assert_eq!(c.index(), i);
        }
    }
}
