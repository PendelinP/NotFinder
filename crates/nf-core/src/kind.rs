//! The "Kind" column and package detection, by extension
//! (docs/specs/12-listing-views.md, "Cell contents").

use nf_i18n::{tf, tr};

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
    "pxd",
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
            _ if is_package => tr("Package").to_string(),
            _ => tr("Directory").to_string(),
        };
    }
    let Some(ext) = ext else {
        return tr("Document").to_string();
    };
    let upper = ext.to_uppercase();
    match ext.as_str() {
        "xlsx" | "xls" | "xlsm" | "xlsb" => tr("Microsoft Excel").into(),
        "docx" | "doc" => tr("Microsoft Word").into(),
        "pptx" | "ppt" => tr("Microsoft PowerPoint").into(),
        "pdf" => tr("PDF Document").into(),
        "txt" | "md" | "rtf" | "log" => tr("Text Document").into(),
        "csv" | "tsv" => tr("CSV File").into(),
        "jpg" | "jpeg" => tr("JPEG Image").into(),
        "png" | "gif" | "bmp" | "tiff" | "heic" | "webp" | "svg" => tf!("{upper} Image"),
        "mp4" | "mov" | "avi" | "mkv" | "webm" | "m4v" => tf!("{upper} Video"),
        "mp3" | "wav" | "flac" | "aac" | "m4a" | "ogg" => tf!("{upper} Audio"),
        "zip" | "tar" | "gz" | "7z" | "rar" | "bz2" | "xz" | "dmg" => tf!("{upper} Archive"),
        "app" => tr("Application").into(),
        "savedsearch" => tr("Smart Folder").into(),
        e if SOURCE_CODE.contains(&e) => tr("Source Code").into(),
        _ => tf!("{upper} File"),
    }
}

/// The kind of a package (spec 40 F23): "Application", or its document type.
fn package_kind(ext: &str) -> String {
    let label = match ext {
        "app" => tr("Application"),
        "appex" => tr("App Extension"),
        "bundle" => tr("Bundle"),
        "framework" => tr("Framework"),
        "plugin" => tr("Plug-in"),
        "kext" => tr("Kernel Extension"),
        "xpc" => tr("XPC Service"),
        "prefpane" => tr("System Settings Pane"),
        "saver" => tr("Screen Saver"),
        "rtfd" => tr("RTFD Document"),
        "pages" => tr("Pages Document"),
        "numbers" => tr("Numbers Spreadsheet"),
        "key" => tr("Keynote Presentation"),
        "photoslibrary" | "photolibrary" => tr("Photos Library"),
        "musiclibrary" => tr("Music Library"),
        "tvlibrary" => tr("TV Library"),
        "xcodeproj" => tr("Xcode Project"),
        "xcworkspace" => tr("Xcode Workspace"),
        "playground" => tr("Xcode Playground"),
        "xcarchive" => tr("Xcode Archive"),
        "pkg" | "mpkg" => tr("Installer Package"),
        "scptd" => tr("Script Bundle"),
        "band" => tr("GarageBand Project"),
        "logicx" => tr("Logic Pro Project"),
        "fcpbundle" => tr("Final Cut Pro Library"),
        "imovielibrary" => tr("iMovie Library"),
        "dsym" => tr("Debug Symbols"),
        "docset" => tr("Documentation Set"),
        "workflow" => tr("Automator Workflow"),
        "action" => tr("Automator Action"),
        "sparsebundle" => tr("Sparse Bundle Disk Image"),
        _ => return tf!("{} Package", ext.to_uppercase()),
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
        assert!(is_package_extension("pxd"));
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
        let smart = describe("Unpaid invoices.savedSearch", false, false);
        assert_eq!(smart, "Smart Folder");
    }
}
