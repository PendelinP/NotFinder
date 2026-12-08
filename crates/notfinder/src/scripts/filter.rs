//! Which items a script action is offered for (spec 26 "Type filters").
//!
//! `@notfinder.types` is a comma-separated, case-insensitive list; an item
//! matches when *any* filter matches:
//!
//! * `any`, `*`, `all`: everything;
//! * `folder`, `folders`, `dir`, `directory`: folders; `file`, `files`:
//!   anything that isn't a folder;
//! * a kind word of the filter's `kind:` operator (spec 31): image, video,
//!   audio, pdf, doc/text, archive, code, app and their synonyms;
//! * otherwise a bare extension (`png`, `.md` and `*.md` work too).
//!
//! Packages (`.app`, `.pages`, …) count as files, as in the rest of
//! NotFinder: they open as one item. Pure and tested.

use nf_core::entry::extension_of;
use nf_core::kind::is_package_extension;

/// The `kind:` classes of spec 31 that can be used as script filters
/// (Folder is its own [`TypeFilter`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KindClass {
    Image,
    Video,
    Audio,
    Pdf,
    Document,
    Archive,
    Code,
    App,
}

impl KindClass {
    /// The class a (lowercase) kind word names, if any.
    pub fn from_word(word: &str) -> Option<Self> {
        Some(match word {
            "image" | "images" | "img" | "picture" | "photo" | "pic" => KindClass::Image,
            "video" | "videos" | "movie" | "movies" | "film" => KindClass::Video,
            "audio" | "music" | "sound" | "song" => KindClass::Audio,
            "pdf" | "pdfs" => KindClass::Pdf,
            "doc" | "docs" | "document" | "documents" | "text" => KindClass::Document,
            "archive" | "archives" | "zip" | "compressed" => KindClass::Archive,
            "code" | "source" | "src" => KindClass::Code,
            "app" | "apps" | "application" => KindClass::App,
            _ => return None,
        })
    }

    fn extensions(self) -> &'static [&'static str] {
        match self {
            KindClass::Image => &[
                "jpg", "jpeg", "png", "gif", "heic", "heif", "tiff", "tif", "bmp", "webp", "svg",
                "ico", "raw",
            ],
            KindClass::Video => &[
                "mp4", "mov", "avi", "mkv", "webm", "m4v", "mpg", "mpeg", "wmv", "flv",
            ],
            KindClass::Audio => &[
                "mp3", "wav", "flac", "aac", "m4a", "ogg", "aiff", "aif", "opus",
            ],
            KindClass::Pdf => &["pdf"],
            KindClass::Document => &[
                "doc", "docx", "txt", "md", "rtf", "pages", "key", "numbers", "xls", "xlsx", "ppt",
                "pptx", "odt", "csv", "tsv", "log",
            ],
            KindClass::Archive => &[
                "zip", "tar", "gz", "tgz", "bz2", "tbz", "xz", "txz", "7z", "rar",
            ],
            KindClass::Code => &[
                "rs", "go", "py", "js", "ts", "tsx", "jsx", "c", "cpp", "cc", "h", "hpp", "java",
                "swift", "zig", "rb", "php", "sh", "json", "toml", "yaml", "yml", "html", "css",
                "sql", "lua", "kt", "scala",
            ],
            KindClass::App => &["app"],
        }
    }
}

/// One entry of a script's type list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TypeFilter {
    Any,
    Folder,
    File,
    Kind(KindClass),
    /// A lowercase extension without the dot.
    Extension(String),
}

/// The item a filter is checked against: the right-clicked item.
#[derive(Clone, Copy, Debug)]
pub struct Item<'a> {
    pub name: &'a str,
    pub is_dir: bool,
}

impl Item<'_> {
    fn extension(&self) -> Option<String> {
        extension_of(self.name)
    }

    /// A folder you can go into (not a package).
    fn is_folder(&self) -> bool {
        self.is_dir
            && !self
                .extension()
                .is_some_and(|ext| is_package_extension(&ext))
    }
}

impl TypeFilter {
    /// One word of the list (already trimmed); `None` for an empty word.
    pub fn parse_word(word: &str) -> Option<Self> {
        let word = word.trim().to_lowercase();
        Some(match word.as_str() {
            "" => return None,
            "any" | "*" | "all" => TypeFilter::Any,
            "folder" | "folders" | "dir" | "directory" => TypeFilter::Folder,
            "file" | "files" => TypeFilter::File,
            other => match KindClass::from_word(other) {
                Some(class) => TypeFilter::Kind(class),
                None => {
                    let ext = other.trim_start_matches('*').trim_start_matches('.');
                    if ext.is_empty() {
                        return None;
                    }
                    TypeFilter::Extension(ext.to_string())
                }
            },
        })
    }

    pub fn matches(&self, item: &Item) -> bool {
        match self {
            TypeFilter::Any => true,
            TypeFilter::Folder => item.is_folder(),
            TypeFilter::File => !item.is_folder(),
            TypeFilter::Kind(KindClass::App) => item.extension().as_deref() == Some("app"),
            TypeFilter::Kind(class) => {
                !item.is_folder()
                    && item
                        .extension()
                        .is_some_and(|ext| class.extensions().contains(&ext.as_str()))
            }
            TypeFilter::Extension(ext) => item.extension().as_deref() == Some(ext.as_str()),
        }
    }
}

/// Parse a `@notfinder.types` list; no list (or only empty words) means
/// `any`.
pub fn parse_list(list: Option<&str>) -> Vec<TypeFilter> {
    let filters: Vec<TypeFilter> = list
        .unwrap_or("")
        .split(',')
        .filter_map(TypeFilter::parse_word)
        .collect();
    if filters.is_empty() {
        vec![TypeFilter::Any]
    } else {
        filters
    }
}

/// Whether any of `filters` matches `item`.
pub fn matches(filters: &[TypeFilter], item: &Item) -> bool {
    filters.iter().any(|f| f.matches(item))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str) -> Item<'_> {
        Item {
            name,
            is_dir: false,
        }
    }

    fn dir(name: &str) -> Item<'_> {
        Item { name, is_dir: true }
    }

    fn check(list: &str, item: Item) -> bool {
        matches(&parse_list(Some(list)), &item)
    }

    #[test]
    fn defaults_to_any() {
        assert_eq!(parse_list(None), vec![TypeFilter::Any]);
        assert_eq!(parse_list(Some(" , ,")), vec![TypeFilter::Any]);
        assert!(check("", file("a.txt")));
        assert!(check("", dir("Folder")));
    }

    #[test]
    fn any_words() {
        for word in ["any", "*", "ALL"] {
            assert!(check(word, file("x")));
            assert!(check(word, dir("y")));
        }
    }

    #[test]
    fn folders_and_files() {
        assert!(check("folder", dir("Projects")));
        assert!(check("Directory", dir("Projects")));
        assert!(!check("dir", file("notes.txt")));
        assert!(check("file", file("notes.txt")));
        assert!(!check("file", dir("Projects")));
        // A folder with a dot in its name is still a folder.
        assert!(check("folder", dir("v1.2")));
        // Packages count as files.
        assert!(!check("folder", dir("Safari.app")));
        assert!(check("file", dir("Report.pages")));
    }

    #[test]
    fn kind_words() {
        assert!(check("image", file("photo.PNG")));
        assert!(check("photo", file("a.heic")));
        assert!(!check("image", file("a.pdf")));
        assert!(check("pdf", file("a.pdf")));
        assert!(check("text", file("notes.md")));
        assert!(check("doc", file("Report.pages")));
        assert!(check("doc", dir("Report.pages")));
        assert!(check("zip", file("a.tar.gz")));
        assert!(check("src", file("main.rs")));
        assert!(check("movie", file("clip.mov")));
        assert!(check("music", file("song.flac")));
        // Classes other than App match files only.
        assert!(!check("image", dir("pics.png")));
        // App matches the bundle (a folder) and a stray file alike.
        assert!(check("app", dir("Safari.app")));
        assert!(check("apps", file("Broken.app")));
        assert!(!check("app", dir("Applications")));
    }

    #[test]
    fn extensions() {
        assert!(check("png", file("a.png")));
        assert!(check("PNG", file("a.png")));
        assert!(check(".md", file("README.MD")));
        assert!(check("*.md", file("x.md")));
        assert!(!check("md", file("md")));
        assert!(!check("png", file("a.jpg")));
        assert!(check("webloc", file("site.webloc")));
    }

    #[test]
    fn any_filter_in_the_list_matches() {
        assert!(check("folder, png", dir("Projects")));
        assert!(check("folder, png", file("a.png")));
        assert!(!check("folder, png", file("a.jpg")));
    }
}
