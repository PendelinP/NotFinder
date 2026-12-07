//! The "Kind" column and package detection, by extension
//! (docs/specs/12-listing-views.md, "Cell contents").

/// Extensions of folders that macOS treats as a single document or app.
/// Opening one launches it instead of entering it.
const PACKAGE_EXTENSIONS: &[&str] = &[
    "app",
    "appex",
    "bundle",
    "framework",
    "plugin",
    "kext",
    "xpc",
    "prefpane",
    "qlgenerator",
    "mdimporter",
    "saver",
    "rtfd",
    "pages",
    "numbers",
    "key",
    "photoslibrary",
    "musiclibrary",
    "tvlibrary",
    "photolibrary",
    "xcodeproj",
    "xcworkspace",
    "playground",
    "xcarchive",
    "pkg",
    "mpkg",
    "scptd",
    "band",
    "logicx",
    "fcpbundle",
    "imovielibrary",
    "dsym",
    "docset",
    "workflow",
    "action",
    "wdgt",
    "sparsebundle",
    "vmwarevm",
    "pvm",
    "utm",
];

/// True if a folder with this extension is a package.
pub fn is_package_extension(ext: &str) -> bool {
    PACKAGE_EXTENSIONS
        .iter()
        .any(|p| p.eq_ignore_ascii_case(ext))
}

const SOURCE_CODE: &[&str] = &[
    "rs", "py", "js", "ts", "tsx", "jsx", "c", "cpp", "h", "hpp", "go", "java", "rb", "swift",
    "zig", "sh", "json", "toml", "yaml", "yml", "html", "css",
];

/// Describe an item for the Kind column.
pub fn describe(name: &str, is_dir: bool, is_package: bool) -> String {
    let ext = crate::entry::extension_of(name);
    if is_dir {
        return match ext.as_deref() {
            Some(ext) if is_package => package_kind(ext),
            _ if is_package => "Package".to_string(),
            _ => "Directory".to_string(),
        };
    }
    let Some(ext) = ext else {
        return "Document".to_string();
    };
    let upper = ext.to_uppercase();
    match ext.as_str() {
        "xlsx" | "xls" | "xlsm" | "xlsb" => "Microsoft Excel".into(),
        "docx" | "doc" => "Microsoft Word".into(),
        "pptx" | "ppt" => "Microsoft PowerPoint".into(),
        "pdf" => "PDF Document".into(),
        "txt" | "md" | "rtf" | "log" => "Text Document".into(),
        "csv" | "tsv" => "CSV File".into(),
        "jpg" | "jpeg" => "JPEG Image".into(),
        "png" | "gif" | "bmp" | "tiff" | "heic" | "webp" | "svg" => format!("{upper} Image"),
        "mp4" | "mov" | "avi" | "mkv" | "webm" | "m4v" => format!("{upper} Video"),
        "mp3" | "wav" | "flac" | "aac" | "m4a" | "ogg" => format!("{upper} Audio"),
        "zip" | "tar" | "gz" | "7z" | "rar" | "bz2" | "xz" | "dmg" => format!("{upper} Archive"),
        "app" => "Application".into(),
        e if SOURCE_CODE.contains(&e) => "Source Code".into(),
        _ => format!("{upper} File"),
    }
}

/// The kind of a package (spec 40 F23): "Application", or its document type.
fn package_kind(ext: &str) -> String {
    let label = match ext {
        "app" => "Application",
        "appex" => "App Extension",
        "bundle" => "Bundle",
        "framework" => "Framework",
        "plugin" => "Plug-in",
        "kext" => "Kernel Extension",
        "xpc" => "XPC Service",
        "prefpane" => "System Settings Pane",
        "saver" => "Screen Saver",
        "rtfd" => "RTFD Document",
        "pages" => "Pages Document",
        "numbers" => "Numbers Spreadsheet",
        "key" => "Keynote Presentation",
        "photoslibrary" | "photolibrary" => "Photos Library",
        "musiclibrary" => "Music Library",
        "tvlibrary" => "TV Library",
        "xcodeproj" => "Xcode Project",
        "xcworkspace" => "Xcode Workspace",
        "playground" => "Xcode Playground",
        "xcarchive" => "Xcode Archive",
        "pkg" | "mpkg" => "Installer Package",
        "scptd" => "Script Bundle",
        "band" => "GarageBand Project",
        "logicx" => "Logic Pro Project",
        "fcpbundle" => "Final Cut Pro Library",
        "imovielibrary" => "iMovie Library",
        "dsym" => "Debug Symbols",
        "docset" => "Documentation Set",
        "workflow" => "Automator Workflow",
        "action" => "Automator Action",
        "sparsebundle" => "Sparse Bundle Disk Image",
        _ => return format!("{} Package", ext.to_uppercase()),
    };
    label.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packages() {
        assert!(is_package_extension("app"));
        assert!(is_package_extension("APP"));
        assert!(is_package_extension("dSYM"));
        assert!(!is_package_extension("txt"));
    }

    #[test]
    fn descriptions() {
        assert_eq!(describe("Docs", true, false), "Directory");
        assert_eq!(describe("Safari.app", true, true), "Application");
        assert_eq!(describe("Report.pages", true, true), "Pages Document");
        assert_eq!(describe("Notes.rtfd", true, true), "RTFD Document");
        assert_eq!(describe("Thing.custompkg", true, true), "CUSTOMPKG Package");
        assert_eq!(describe("release.v2", true, false), "Directory");
        assert_eq!(describe("photo.PNG", false, false), "PNG Image");
        assert_eq!(describe("a.jpeg", false, false), "JPEG Image");
        assert_eq!(describe("clip.mov", false, false), "MOV Video");
        assert_eq!(describe("notes.md", false, false), "Text Document");
        assert_eq!(describe("main.rs", false, false), "Source Code");
        assert_eq!(describe("book.xlsx", false, false), "Microsoft Excel");
        assert_eq!(describe("data.xyz", false, false), "XYZ File");
        assert_eq!(describe("Makefile", false, false), "Document");
        assert_eq!(describe("disk.dmg", false, false), "DMG Archive");
    }
}
