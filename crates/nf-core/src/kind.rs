//! Human-readable "Kind" descriptions and package detection by extension.
//!
//! This is a fast, offline approximation. A later version may ask
//! LaunchServices (UTType) through `nf-macos` for localized descriptions.

use std::borrow::Cow;

/// Extensions of folders that macOS treats as a single document or app.
const PACKAGE_EXTENSIONS: &[&str] = &[
    "app", "appex", "bundle", "framework", "plugin", "kext", "xpc", "prefpane", "qlgenerator",
    "mdimporter", "saver", "rtfd", "pages", "numbers", "key", "photoslibrary", "musiclibrary",
    "tvlibrary", "photolibrary", "xcodeproj", "xcworkspace", "playground", "xcarchive", "pkg",
    "mpkg", "lpdf", "scptd", "band", "logicx", "fcpbundle", "imovielibrary", "dSYM", "docset",
    "workflow", "action", "wdgt", "aplibrary", "fcpxml", "theater", "sparsebundle", "vmwarevm",
    "pvm", "utm",
];

/// True if a folder with this (lowercase) extension is a package.
pub fn is_package_extension(ext: &str) -> bool {
    PACKAGE_EXTENSIONS.iter().any(|p| p.eq_ignore_ascii_case(ext))
}

/// Kind for a file extension (lowercase, without dot), if well known.
fn known_kind(ext: &str) -> Option<&'static str> {
    Some(match ext {
        // Documents
        "pdf" => "PDF document",
        "txt" | "text" => "Plain Text",
        "rtf" => "Rich Text Format",
        "rtfd" => "Rich Text Document with attachments",
        "md" | "markdown" => "Markdown document",
        "doc" | "docx" => "Microsoft Word document",
        "xls" | "xlsx" => "Microsoft Excel spreadsheet",
        "ppt" | "pptx" => "Microsoft PowerPoint presentation",
        "pages" => "Pages document",
        "numbers" => "Numbers spreadsheet",
        "key" => "Keynote presentation",
        "csv" => "CSV document",
        "tsv" => "TSV document",
        "epub" => "EPUB book",
        "log" => "Log file",
        // Images
        "png" => "PNG image",
        "jpg" | "jpeg" => "JPEG image",
        "gif" => "GIF image",
        "heic" | "heif" => "HEIF image",
        "tif" | "tiff" => "TIFF image",
        "bmp" => "Windows BMP image",
        "webp" => "WebP image",
        "svg" => "SVG image",
        "ico" => "Windows icon image",
        "icns" => "Apple icon image",
        "psd" => "Adobe Photoshop file",
        "raw" | "dng" | "cr2" | "nef" | "arw" => "Raw image",
        // Audio / video
        "mp3" => "MP3 audio",
        "m4a" => "MPEG-4 audio",
        "aac" => "AAC audio",
        "wav" => "Waveform audio",
        "aif" | "aiff" => "AIFF audio",
        "flac" => "FLAC audio",
        "ogg" => "Ogg audio",
        "mp4" | "m4v" => "MPEG-4 movie",
        "mov" => "QuickTime movie",
        "avi" => "AVI movie",
        "mkv" => "Matroska video",
        "webm" => "WebM video",
        // Archives / disk images
        "zip" => "ZIP archive",
        "gz" | "tgz" => "gzip compressed archive",
        "tar" => "tar archive",
        "bz2" => "bzip2 compressed archive",
        "xz" => "XZ compressed archive",
        "7z" => "7-Zip archive",
        "rar" => "RAR archive",
        "dmg" => "Disk Image",
        "iso" => "ISO disk image",
        "pkg" | "mpkg" => "Installer package",
        // Code
        "rs" => "Rust source",
        "toml" => "TOML document",
        "json" => "JSON document",
        "yaml" | "yml" => "YAML document",
        "xml" => "XML document",
        "plist" => "Property List",
        "html" | "htm" => "HTML document",
        "css" => "CSS style sheet",
        "js" | "mjs" | "cjs" => "JavaScript script",
        "ts" | "tsx" => "TypeScript source",
        "py" => "Python script",
        "rb" => "Ruby script",
        "go" => "Go source",
        "swift" => "Swift source",
        "c" => "C source",
        "h" => "C header",
        "cpp" | "cc" | "cxx" => "C++ source",
        "hpp" => "C++ header",
        "m" => "Objective-C source",
        "java" => "Java source",
        "kt" => "Kotlin source",
        "sh" | "bash" | "zsh" => "Shell script",
        "sql" => "SQL script",
        "lock" => "Lock file",
        // Apps and system
        "app" => "Application",
        "framework" => "Framework",
        "bundle" | "plugin" => "Bundle",
        "kext" => "Kernel extension",
        "dylib" => "Dynamic library",
        "a" => "Static library",
        "o" => "Object file",
        "ttf" | "otf" | "ttc" => "Font",
        "webloc" => "Web location",
        "ics" => "iCalendar file",
        "vcf" => "vCard",
        "eml" => "Email message",
        _ => return None,
    })
}

/// Describe an item for the Kind column.
pub fn describe(name: &str, is_dir: bool, is_package: bool, is_executable: bool) -> Cow<'static, str> {
    let ext = crate::entry::extension_of(name);
    if is_dir && !is_package {
        return Cow::Borrowed("Folder");
    }
    match ext.as_deref() {
        Some(ext) => match known_kind(ext) {
            Some(kind) => Cow::Borrowed(kind),
            None if is_dir => Cow::Borrowed("Package"),
            None => Cow::Owned(format!("{} file", ext.to_uppercase())),
        },
        None if is_executable => Cow::Borrowed("Unix executable"),
        None => Cow::Borrowed("Document"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packages() {
        assert!(is_package_extension("app"));
        assert!(is_package_extension("APP"));
        assert!(is_package_extension("dsym"));
        assert!(!is_package_extension("txt"));
    }

    #[test]
    fn descriptions() {
        assert_eq!(describe("Docs", true, false, false), "Folder");
        assert_eq!(describe("Safari.app", true, true, false), "Application");
        assert_eq!(describe("photo.PNG", false, false, false), "PNG image");
        assert_eq!(describe("data.xyz", false, false, false), "XYZ file");
        assert_eq!(describe("Makefile", false, false, false), "Document");
        assert_eq!(describe("tool", false, false, true), "Unix executable");
        assert_eq!(describe("Thing.weird", true, true, false), "Package");
    }
}
