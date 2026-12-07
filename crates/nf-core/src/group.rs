//! Group by Kind (docs/specs/12-listing-views.md "Group by Kind"): the
//! sections a listing is split into, in their fixed order.

use serde::{Deserialize, Serialize};

use crate::entry::Entry;

/// A Group by Kind section, in display order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Section {
    Folders,
    Images,
    Videos,
    Audio,
    Office,
    Pdf,
    TextAndCode,
    Archives,
    AppsAndInstallers,
    Other,
}

impl Section {
    pub const ALL: [Section; 10] = [
        Section::Folders,
        Section::Images,
        Section::Videos,
        Section::Audio,
        Section::Office,
        Section::Pdf,
        Section::TextAndCode,
        Section::Archives,
        Section::AppsAndInstallers,
        Section::Other,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Section::Folders => "Folders",
            Section::Images => "Images",
            Section::Videos => "Videos",
            Section::Audio => "Audio",
            Section::Office => "Office",
            Section::Pdf => "PDF",
            Section::TextAndCode => "Text & Code",
            Section::Archives => "Archives",
            Section::AppsAndInstallers => "Apps & Installers",
            Section::Other => "Other",
        }
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// The section of a file with this lowercase extension.
pub fn section_of_extension(ext: &str) -> Section {
    match ext {
        "jpg" | "jpeg" | "png" | "gif" | "bmp" | "tiff" | "tif" | "heic" | "heif" | "webp"
        | "svg" | "ico" => Section::Images,
        "mp4" | "mov" | "avi" | "mkv" | "webm" | "m4v" | "wmv" | "flv" => Section::Videos,
        "mp3" | "wav" | "flac" | "aac" | "m4a" | "ogg" | "aiff" | "wma" | "opus" => Section::Audio,
        "doc" | "docx" | "xls" | "xlsx" | "xlsm" | "xlsb" | "ppt" | "pptx" | "odt" | "ods"
        | "odp" | "pages" | "numbers" | "key" => Section::Office,
        "pdf" => Section::Pdf,
        "txt" | "md" | "rtf" | "log" | "csv" | "tsv" | "rs" | "py" | "js" | "ts" | "tsx"
        | "jsx" | "c" | "cpp" | "h" | "hpp" | "go" | "java" | "rb" | "swift" | "zig" | "sh"
        | "json" | "toml" | "yaml" | "yml" | "html" | "css" => Section::TextAndCode,
        "zip" | "tar" | "gz" | "7z" | "rar" | "bz2" | "xz" => Section::Archives,
        "app" | "dmg" | "pkg" => Section::AppsAndInstallers,
        _ => Section::Other,
    }
}

/// The section `entry` belongs to. Folders (not packages, which behave like
/// files) go to Folders.
pub fn section_of(entry: &Entry) -> Section {
    if entry.is_navigable_dir() {
        return Section::Folders;
    }
    match entry.extension() {
        Some(ext) => section_of_extension(&ext),
        None => Section::Other,
    }
}

/// Reorder `order` (indices into `entries`) into sections, keeping the
/// order inside each section. `reversed` puts the sections in reverse order
/// (sorting by Kind descending).
pub fn group_order(entries: &[Entry], order: &mut Vec<u32>, reversed: bool) {
    let mut buckets: [Vec<u32>; 10] = Default::default();
    for &i in order.iter() {
        buckets[section_of(&entries[i as usize]).index()].push(i);
    }
    order.clear();
    if reversed {
        buckets.reverse();
    }
    for bucket in buckets {
        order.extend(bucket);
    }
}

/// A run of items of one section in a grouped order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SectionRun {
    pub section: Section,
    /// First display index of the run.
    pub start: usize,
    pub len: usize,
}

/// The runs of a grouped `order`, in display order. Empty sections are
/// omitted.
pub fn section_runs(entries: &[Entry], order: &[u32]) -> Vec<SectionRun> {
    let mut runs: Vec<SectionRun> = Vec::new();
    for (ix, &i) in order.iter().enumerate() {
        let section = section_of(&entries[i as usize]);
        match runs.last_mut() {
            Some(run) if run.section == section => run.len += 1,
            _ => runs.push(SectionRun {
                section,
                start: ix,
                len: 1,
            }),
        }
    }
    runs
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str) -> Entry {
        Entry::synthetic(name, false)
    }

    #[test]
    fn sections_by_extension() {
        assert_eq!(section_of(&file("a.JPG")), Section::Images);
        assert_eq!(section_of(&file("a.mov")), Section::Videos);
        assert_eq!(section_of(&file("a.flac")), Section::Audio);
        assert_eq!(section_of(&file("a.docx")), Section::Office);
        assert_eq!(section_of(&file("a.pdf")), Section::Pdf);
        assert_eq!(section_of(&file("main.rs")), Section::TextAndCode);
        assert_eq!(section_of(&file("a.tar")), Section::Archives);
        assert_eq!(section_of(&file("Setup.dmg")), Section::AppsAndInstallers);
        assert_eq!(section_of(&file("Makefile")), Section::Other);
        assert_eq!(
            section_of(&Entry::synthetic("Docs", true)),
            Section::Folders
        );
    }

    #[test]
    fn packages_are_files() {
        let mut app = Entry::synthetic("Safari.app", true);
        app.is_package = true;
        assert_eq!(section_of(&app), Section::AppsAndInstallers);
        let mut pages = Entry::synthetic("Report.pages", true);
        pages.is_package = true;
        assert_eq!(section_of(&pages), Section::Office);
        // A plain folder with a dot stays a folder.
        assert_eq!(
            section_of(&Entry::synthetic("release.v2", true)),
            Section::Folders
        );
    }

    #[test]
    fn grouping_keeps_order_inside_sections() {
        let entries = vec![
            file("b.png"),
            file("a.txt"),
            Entry::synthetic("Dir", true),
            file("a.png"),
            file("z.bin"),
        ];
        let mut order: Vec<u32> = vec![0, 1, 2, 3, 4];
        group_order(&entries, &mut order, false);
        assert_eq!(order, vec![2, 0, 3, 1, 4]);
        let runs = section_runs(&entries, &order);
        let labels: Vec<_> = runs.iter().map(|r| (r.section, r.start, r.len)).collect();
        assert_eq!(
            labels,
            vec![
                (Section::Folders, 0, 1),
                (Section::Images, 1, 2),
                (Section::TextAndCode, 3, 1),
                (Section::Other, 4, 1),
            ]
        );
        let mut reversed: Vec<u32> = vec![0, 1, 2, 3, 4];
        group_order(&entries, &mut reversed, true);
        assert_eq!(reversed, vec![4, 1, 0, 3, 2]);
    }

    #[test]
    fn empty_order_has_no_runs() {
        assert!(section_runs(&[], &[]).is_empty());
    }
}
