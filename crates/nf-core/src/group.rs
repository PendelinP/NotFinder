//! Group by Kind (docs/specs/12-listing-views.md "Group by Kind"): the
//! sections a listing is split into, in their fixed order. Recents groups
//! by date instead (`crate::date_group`, spec 40 F27).

use chrono::NaiveDate;
use nf_i18n::tr;
use serde::{Deserialize, Serialize};

use crate::date_group::{self, DateSection};
use crate::entry::Entry;

/// How a listing is split into sections.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Grouping {
    #[default]
    None,
    /// Group by Kind (List view, when the preference is on).
    Kind,
    /// By date last opened (Recents while it is sorted by that date). The
    /// sort already keeps each date section together.
    DateLastOpened,
}

/// What a section header names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Group {
    Kind(Section),
    Date(DateSection),
}

impl Group {
    pub fn label(self) -> String {
        match self {
            Group::Kind(section) => section.label().to_string(),
            Group::Date(section) => section.label(),
        }
    }
}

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
            Section::Folders => tr("Folders"),
            Section::Images => tr("Images"),
            Section::Videos => tr("Videos"),
            Section::Audio => tr("Audio"),
            Section::Office => tr("Office"),
            Section::Pdf => tr("PDF"),
            Section::TextAndCode => tr("Text & Code"),
            Section::Archives => tr("Archives"),
            Section::AppsAndInstallers => tr("Apps & Installers"),
            Section::Other => tr("Other"),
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
    pub group: Group,
    /// First display index of the run.
    pub start: usize,
    pub len: usize,
}

/// The runs of a Group by Kind `order`, in display order. Empty sections
/// are omitted.
pub fn section_runs(entries: &[Entry], order: &[u32]) -> Vec<SectionRun> {
    runs_by(entries, order, |e| Group::Kind(section_of(e)))
}

/// The runs of an `order` sorted by date last opened, seen from `today`
/// (`date_group::today()`).
pub fn date_runs(entries: &[Entry], order: &[u32], today: NaiveDate) -> Vec<SectionRun> {
    runs_by(entries, order, |e| {
        Group::Date(date_group::section_of_time(e.last_opened, today))
    })
}

/// The runs for `grouping`; empty when it is `None`.
pub fn runs_for(entries: &[Entry], order: &[u32], grouping: Grouping) -> Vec<SectionRun> {
    match grouping {
        Grouping::None => Vec::new(),
        Grouping::Kind => section_runs(entries, order),
        Grouping::DateLastOpened => date_runs(entries, order, date_group::today()),
    }
}

fn runs_by(entries: &[Entry], order: &[u32], group: impl Fn(&Entry) -> Group) -> Vec<SectionRun> {
    let mut runs: Vec<SectionRun> = Vec::new();
    for (ix, &i) in order.iter().enumerate() {
        let group = group(&entries[i as usize]);
        match runs.last_mut() {
            Some(run) if run.group == group => run.len += 1,
            _ => runs.push(SectionRun {
                group,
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
        let labels: Vec<_> = runs.iter().map(|r| (r.group, r.start, r.len)).collect();
        assert_eq!(
            labels,
            vec![
                (Group::Kind(Section::Folders), 0, 1),
                (Group::Kind(Section::Images), 1, 2),
                (Group::Kind(Section::TextAndCode), 3, 1),
                (Group::Kind(Section::Other), 4, 1),
            ]
        );
        let mut reversed: Vec<u32> = vec![0, 1, 2, 3, 4];
        group_order(&entries, &mut reversed, true);
        assert_eq!(reversed, vec![4, 1, 0, 3, 2]);
    }

    #[test]
    fn empty_order_has_no_runs() {
        assert!(section_runs(&[], &[]).is_empty());
        assert!(runs_for(&[], &[], Grouping::DateLastOpened).is_empty());
    }

    #[test]
    fn date_runs_follow_the_date_order() {
        use chrono::{Local, TimeZone};
        let opened = |name: &str, y: i32, m: u32, d: u32| {
            let mut e = file(name);
            let time = Local.with_ymd_and_hms(y, m, d, 12, 0, 0).unwrap();
            e.last_opened = Some(time.into());
            e
        };
        let entries = vec![
            opened("a.txt", 2026, 12, 8),
            opened("b.txt", 2026, 12, 8),
            opened("c.txt", 2026, 12, 7),
            opened("d.txt", 2026, 12, 3),
            opened("e.txt", 2026, 6, 1),
            opened("f.txt", 2024, 6, 1),
            file("g.txt"),
        ];
        let order: Vec<u32> = (0..7).collect();
        let today = NaiveDate::from_ymd_opt(2026, 12, 8).unwrap();
        let runs = date_runs(&entries, &order, today);
        let labels: Vec<_> = runs.iter().map(|r| (r.group.label(), r.len)).collect();
        assert_eq!(
            labels,
            vec![
                ("Today".to_string(), 2),
                ("Yesterday".to_string(), 1),
                ("Previous 7 Days".to_string(), 1),
                ("June".to_string(), 1),
                ("2024".to_string(), 1),
                ("No Date".to_string(), 1),
            ]
        );
        assert_eq!(runs[2].start, 3);
    }
}
