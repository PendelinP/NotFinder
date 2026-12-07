//! `kind:` / `type:` classes (spec 31 §3).

/// A `kind:` class.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KindClass {
    Folder,
    Image,
    Video,
    Audio,
    Pdf,
    Document,
    Archive,
    Code,
    App,
}

const IMAGE: &[&str] = &[
    "jpg", "jpeg", "png", "gif", "heic", "heif", "tiff", "tif", "bmp", "webp", "svg", "ico", "raw",
];
const VIDEO: &[&str] = &[
    "mp4", "mov", "avi", "mkv", "webm", "m4v", "mpg", "mpeg", "wmv", "flv",
];
const AUDIO: &[&str] = &[
    "mp3", "wav", "flac", "aac", "m4a", "ogg", "aiff", "aif", "opus",
];
const DOCUMENT: &[&str] = &[
    "doc", "docx", "txt", "md", "rtf", "pages", "key", "numbers", "xls", "xlsx", "ppt", "pptx",
    "odt", "csv", "tsv", "log",
];
const ARCHIVE: &[&str] = &[
    "zip", "tar", "gz", "tgz", "bz2", "tbz", "xz", "txz", "7z", "rar",
];
const CODE: &[&str] = &[
    "rs", "go", "py", "js", "ts", "tsx", "jsx", "c", "cpp", "cc", "h", "hpp", "java", "swift",
    "zig", "rb", "php", "sh", "json", "toml", "yaml", "yml", "html", "css", "sql", "lua", "kt",
    "scala",
];

impl KindClass {
    /// The class for a `kind:` value (case-insensitive), or `None` for an
    /// unknown word (the token then stays plain text).
    pub fn parse(word: &str) -> Option<Self> {
        let class = match word.to_ascii_lowercase().as_str() {
            "folder" | "folders" | "dir" | "directory" => KindClass::Folder,
            "image" | "images" | "img" | "picture" | "photo" | "pic" => KindClass::Image,
            "video" | "videos" | "movie" | "movies" | "film" => KindClass::Video,
            "audio" | "music" | "sound" | "song" => KindClass::Audio,
            "pdf" | "pdfs" => KindClass::Pdf,
            "doc" | "docs" | "document" | "documents" | "text" => KindClass::Document,
            "archive" | "archives" | "zip" | "compressed" => KindClass::Archive,
            "code" | "source" | "src" => KindClass::Code,
            "app" | "apps" | "application" => KindClass::App,
            _ => return None,
        };
        Some(class)
    }

    /// Does an item match? `is_folder` is true for folders the user can
    /// enter (not packages); `ext` is the lowercase last extension.
    pub fn matches(self, is_folder: bool, ext: Option<&str>) -> bool {
        let in_list = |list: &[&str]| ext.is_some_and(|e| list.contains(&e));
        match self {
            KindClass::Folder => is_folder,
            KindClass::App => ext == Some("app"),
            _ if is_folder => false,
            KindClass::Image => in_list(IMAGE),
            KindClass::Video => in_list(VIDEO),
            KindClass::Audio => in_list(AUDIO),
            KindClass::Pdf => ext == Some("pdf"),
            KindClass::Document => in_list(DOCUMENT),
            KindClass::Archive => in_list(ARCHIVE),
            KindClass::Code => in_list(CODE),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words() {
        assert_eq!(KindClass::parse("PDF"), Some(KindClass::Pdf));
        assert_eq!(KindClass::parse("pictures"), None);
        assert_eq!(KindClass::parse("dir"), Some(KindClass::Folder));
        assert_eq!(KindClass::parse("spaceship"), None);
    }

    #[test]
    fn matching() {
        assert!(KindClass::Image.matches(false, Some("png")));
        assert!(!KindClass::Image.matches(true, Some("png")));
        assert!(KindClass::Folder.matches(true, None));
        assert!(!KindClass::Folder.matches(false, None));
        assert!(KindClass::App.matches(false, Some("app")));
        assert!(KindClass::Document.matches(false, Some("pages")));
        assert!(!KindClass::Code.matches(false, None));
    }
}
