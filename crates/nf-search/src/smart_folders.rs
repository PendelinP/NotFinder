//! Finder's Smart Folders (docs/specs/40-extended-features.md F43): the
//! searches Finder saves as `.savedSearch` files, by default in
//! `~/Library/Saved Searches`.
//!
//! Such a file is a property list with the search as a raw Spotlight query,
//! so Spotlight answers it here just as it does for Finder; its criteria
//! are never interpreted. NotFinder only reads the files.
//!
//! Every function that touches the disk or runs `mdfind` blocks: call it on
//! a background thread.

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

use nf_core::smart_folder::SmartFolderProblem as Problem;
use nf_core::{Entry, ListError};
use plist::{Dictionary, Value};

use crate::spotlight::{self, Answer};
use crate::{hits, RESULTS_TAB_LIMIT};

const EXTENSION: &str = "savedsearch";
/// Where the hits' dates come from, to pick the newest ones.
const DATE: &str = "kMDItemFSContentChangeDate";
/// What Spotlight says about files that belong to macOS and its apps.
const NO_SYSTEM_FILES: &str = r#"(kMDItemSupportFileType != "MDSystemFile")"#;
/// Hits read from one run of `mdfind` before the newest are picked.
const MAX_RECORDS: usize = 200_000;
/// How long Spotlight may take to answer. It takes a fraction of a second,
/// unless it is stuck.
const LIMIT: Duration = Duration::from_secs(20);

/// Where Finder saves Smart Folders unless told otherwise.
pub fn default_folder(home: &Path) -> PathBuf {
    home.join("Library/Saved Searches")
}

/// Whether the file at `path` is a Smart Folder, going by its name.
pub fn is_smart_folder(path: &Path) -> bool {
    let name = nf_core::entry::display_name(path);
    nf_core::entry::extension_of(&name).is_some_and(|ext| ext == EXTENSION)
}

/// What a Smart Folder is called: its file's name without the extension.
pub fn name(path: &Path) -> String {
    let name = nf_core::entry::display_name(path);
    match name.rfind('.') {
        Some(dot) if is_smart_folder(path) => name[..dot].to_string(),
        _ => name,
    }
}

/// The Smart Folders in `folder` by name, as Finder sorts. None if there is
/// no such folder.
pub fn list(folder: &Path) -> Vec<PathBuf> {
    let Ok(items) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut found: Vec<(String, PathBuf)> = items
        .flatten()
        .map(|item| item.path())
        .filter(|path| is_smart_folder(path) && path.is_file())
        .map(|path| (name(&path), path))
        .filter(|(name, _)| !name.starts_with('.'))
        .collect();
    found.sort_by(|a, b| nf_core::natural::natural_cmp(&a.0, &b.0).then_with(|| a.1.cmp(&b.1)));
    found.into_iter().map(|(_, path)| path).collect()
}

/// A place a Smart Folder searches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    ThisMac,
    Home,
    Folder(PathBuf),
    /// One of Spotlight's own places NotFinder has no name for.
    Other(String),
}

impl Place {
    /// `scope` as the file has it: a path, or the name of one of
    /// Spotlight's own places.
    fn parse(scope: &str) -> Self {
        match scope {
            "/" | "kMDQueryScopeComputer" | "kMDQueryScopeComputerIndexed" => Place::ThisMac,
            "kMDQueryScopeHome" => Place::Home,
            path if path.starts_with('/') => Place::Folder(PathBuf::from(path)),
            other => Place::Other(other.to_string()),
        }
    }

    /// The place for `mdfind -onlyin`, which knows Spotlight's names, too.
    fn only_in(&self) -> OsString {
        match self {
            Place::ThisMac => "/".into(),
            Place::Home => "kMDQueryScopeHome".into(),
            // Spotlight looks at the paths behind symlinks.
            Place::Folder(path) => path.canonicalize().unwrap_or_else(|_| path.clone()).into(),
            Place::Other(name) => name.into(),
        }
    }
}

/// What a `.savedSearch` file says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SmartFolder {
    query: String,
    /// Where it looks; never empty.
    pub places: Vec<Place>,
    /// Leave out what Finder doesn't show: hidden files, the insides of
    /// packages.
    finder_files_only: bool,
    /// Leave out the files of macOS and its apps.
    user_files_only: bool,
}

impl SmartFolder {
    /// Read the Smart Folder at `path`.
    pub fn read(path: &Path) -> Result<Self, ListError> {
        let bytes = std::fs::read(path).map_err(|e| match ListError::from_io(&e) {
            ListError::NotFound => ListError::SmartFolder(Problem::Gone),
            ListError::PermissionDenied => ListError::SmartFolder(Problem::Unreadable),
            other => other,
        })?;
        Self::parse(&bytes).ok_or(ListError::SmartFolder(Problem::NoSearch))
    }

    /// The search in the property list `bytes`, if there is one.
    fn parse(bytes: &[u8]) -> Option<Self> {
        let file = Value::from_reader(io::Cursor::new(bytes)).ok()?;
        let file = file.as_dictionary()?;
        let details = file.get("RawQueryDict").and_then(Value::as_dictionary);
        let text = |dict: Option<&Dictionary>| {
            let query = dict?.get("RawQuery")?.as_string()?.trim();
            (!query.is_empty()).then(|| query.to_string())
        };
        let flag = |key: &str| details.and_then(|d| d.get(key)).and_then(Value::as_boolean);
        let scopes = |dict: Option<&Dictionary>, key: &str| -> Option<Vec<Place>> {
            let scopes = dict?.get(key)?.as_array()?.iter();
            let places: Vec<Place> = scopes
                .filter_map(Value::as_string)
                .map(Place::parse)
                .collect();
            (!places.is_empty()).then_some(places)
        };
        // Finder goes by the criteria, whatever the details say. Files of
        // older versions of macOS have no details.
        let criteria = file.get("SearchCriteria").and_then(Value::as_dictionary);
        let places = scopes(criteria, "FXScopeArrayOfPaths")
            .or_else(|| scopes(details, "SearchScopes"))
            .unwrap_or_else(|| vec![Place::ThisMac]);
        Some(SmartFolder {
            query: text(details).or_else(|| text(Some(file)))?,
            places,
            finder_files_only: flag("FinderFilesOnly").unwrap_or(true),
            user_files_only: flag("UserFilesOnly").unwrap_or(true),
        })
    }

    /// The query is only `true`, which would find every file there is.
    fn has_no_criteria(&self) -> bool {
        let rest = self.query.replace("true", "");
        rest.chars().all(|c| "()&| \n".contains(c))
    }

    fn arguments(&self) -> Vec<OsString> {
        // Without -literal mdfind reads the query as if it was typed, and
        // finds nothing for dates such as InRange(…).
        let mut arguments: Vec<OsString> =
            ["-literal", "-0", "-attr", DATE].map(OsString::from).into();
        if !self.places.contains(&Place::ThisMac) {
            for place in &self.places {
                arguments.push("-onlyin".into());
                arguments.push(place.only_in());
            }
        }
        arguments.push(match self.user_files_only {
            true => format!("({}) && {NO_SYSTEM_FILES}", self.query).into(),
            false => self.query.clone().into(),
        });
        arguments
    }

    /// What it finds: the [`RESULTS_TAB_LIMIT`] items changed last, newest
    /// first.
    pub fn entries(&self) -> Result<Vec<Entry>, ListError> {
        if self.has_no_criteria() {
            return Ok(Vec::new());
        }
        let mut mdfind = Command::new("/usr/bin/mdfind");
        mdfind.args(self.arguments());
        let failed = |problem| Err(ListError::SmartFolder(problem));
        match spotlight::run_within(mdfind, MAX_RECORDS, 0, LIMIT) {
            Ok(Answer::Records(records)) => {
                let newest = newest(&records, self.finder_files_only, RESULTS_TAB_LIMIT);
                match self.not_indexed().filter(|_| newest.is_empty()) {
                    Some(problem) => failed(problem),
                    None => Ok(hits::entries_for_paths(&newest)),
                }
            }
            Ok(Answer::Refused) => failed(Problem::NotUnderstood),
            Ok(Answer::TooSlow) => failed(Problem::NoAnswer),
            Err(e) => Err(ListError::Other(e.to_string())),
        }
    }

    /// The first of its places that Spotlight doesn't index. It finds
    /// nothing there, without a word about it.
    fn not_indexed(&self) -> Option<Problem> {
        self.places.iter().find_map(|place| {
            let folder = match place {
                Place::ThisMac | Place::Home | Place::Other(_) => Path::new("/"),
                Place::Folder(folder) => folder,
            };
            let drive = drive_of(folder)?;
            if is_indexed(&drive) {
                return None;
            }
            Some(if drive == Path::new("/") {
                let volume = nf_core::volumes::list_volumes().swap_remove(0).name;
                Problem::SpotlightOff { volume }
            } else {
                Problem::NotIndexed {
                    volume: nf_core::entry::display_name(&drive),
                    folder: folder.to_path_buf(),
                }
            })
        })
    }
}

/// The paths of the `limit` items changed last, newest first, without what
/// Finder doesn't show if `finder_files_only`.
fn newest(records: &[Vec<u8>], finder_files_only: bool, limit: usize) -> Vec<PathBuf> {
    let mut found: Vec<(Option<SystemTime>, PathBuf)> = records
        .iter()
        .filter_map(|record| spotlight::parse_dated(record, DATE))
        .filter(|(path, _)| !finder_files_only || finder_shows(path))
        .map(|(path, date)| (date, path))
        .collect();
    found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    found.truncate(limit);
    found.into_iter().map(|(_, path)| path).collect()
}

/// Nothing on the way to `path` is hidden or a package.
fn finder_shows(path: &Path) -> bool {
    let is_hidden = |name: &str| name.starts_with('.');
    let is_package = |name: &str| {
        nf_core::entry::extension_of(name)
            .is_some_and(|ext| nf_core::kind::is_package_extension(&ext))
    };
    let mut names = path.iter().rev().map(|name| name.to_string_lossy());
    names.next().is_some_and(|name| !is_hidden(&name))
        && names.all(|name| !is_hidden(&name) && !is_package(&name))
}

/// Where the drive with `folder` is mounted; `/` for all parts of the
/// startup disk. `None` if there is no such folder.
fn drive_of(folder: &Path) -> Option<PathBuf> {
    let drive = nf_core::space::space_info(folder).ok()?.mount_point;
    Some(match drive.starts_with("/System/Volumes") {
        true => PathBuf::from("/"),
        false => drive,
    })
}

/// Whether Spotlight indexes `drive`, as far as `mdutil` says.
fn is_indexed(drive: &Path) -> bool {
    let mut mdutil = Command::new("/usr/bin/mdutil");
    mdutil.arg("-s").arg(drive);
    let answer = spotlight::run_within(mdutil, 10, b'\n', Duration::from_secs(5));
    match answer {
        Ok(Answer::Records(lines)) => {
            !says_not_indexed(&String::from_utf8_lossy(&lines.join(&b'\n')))
        }
        _ => true,
    }
}

/// `mdutil -s` prints the drive and then "Indexing enabled." or one of these.
fn says_not_indexed(answer: &str) -> bool {
    [
        "Indexing disabled",
        "Spotlight server is disabled",
        "No index",
    ]
    .iter()
    .any(|text| answer.contains(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file as Finder writes it.
    fn file(query: &str, scopes: &[&str], more: &str) -> Vec<u8> {
        let query = query.replace('&', "&amp;").replace('<', "&lt;");
        let scopes: String = scopes
            .iter()
            .map(|s| format!("<string>{s}</string>"))
            .collect();
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
            <!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
            <plist version="1.0"><dict>
              <key>CompatibleVersion</key><integer>1</integer>
              <key>RawQuery</key><string>{query}</string>
              <key>RawQueryDict</key><dict>
                <key>RawQuery</key><string>{query}</string>
                <key>SearchScopes</key><array>{scopes}</array>
                {more}
              </dict>
              <key>Version</key><integer>1</integer>
            </dict></plist>"#
        )
        .into_bytes()
    }

    fn arguments(folder: &SmartFolder) -> Vec<String> {
        let arguments = folder.arguments().into_iter();
        arguments.map(|a| a.into_string().unwrap()).collect()
    }

    const PDFS: &str = r#"(kMDItemContentTypeTree = "com.adobe.pdf") && (true)"#;

    #[test]
    fn finders_files_are_read() {
        let bytes = file(PDFS, &["/nowhere/Documents", "/nowhere/Downloads"], "");
        let folder = SmartFolder::parse(&bytes).unwrap();
        assert_eq!(folder.query, PDFS);
        let places = ["/nowhere/Documents", "/nowhere/Downloads"];
        assert_eq!(folder.places, places.map(|p| Place::Folder(p.into())));
        assert!(folder.finder_files_only && folder.user_files_only);
        let query = format!("({PDFS}) && {NO_SYSTEM_FILES}");
        assert_eq!(
            arguments(&folder),
            [
                "-literal",
                "-0",
                "-attr",
                "kMDItemFSContentChangeDate",
                "-onlyin",
                "/nowhere/Documents",
                "-onlyin",
                "/nowhere/Downloads",
                &query,
            ]
        );
    }

    #[test]
    fn system_files_are_found_if_finder_was_told_so() {
        let all = "<key>UserFilesOnly</key><false/><key>FinderFilesOnly</key><false/>";
        let folder = SmartFolder::parse(&file(PDFS, &["kMDQueryScopeHome"], all)).unwrap();
        assert!(!folder.finder_files_only);
        assert_eq!(folder.places, [Place::Home]);
        assert_eq!(
            arguments(&folder)[4..],
            ["-onlyin", "kMDQueryScopeHome", PDFS]
        );
    }

    #[test]
    fn this_mac_needs_no_place() {
        for scopes in [&["kMDQueryScopeComputer"][..], &["/nowhere", "/"], &[]] {
            let folder = SmartFolder::parse(&file(PDFS, scopes, "")).unwrap();
            assert!(folder.places.contains(&Place::ThisMac));
            assert!(!arguments(&folder).contains(&"-onlyin".to_string()));
        }
    }

    /// Seen in Finder on macOS 27: with two different answers in the file,
    /// it searches the places of the criteria.
    #[test]
    fn the_criteria_say_where_finder_looks() {
        let criteria = "</dict><key>SearchCriteria</key><dict>
            <key>CurrentFolderPath</key><array><string>/nowhere/Current</string></array>
            <key>FXScopeArrayOfPaths</key><array><string>/nowhere/Tax</string></array>";
        let folder = SmartFolder::parse(&file(PDFS, &["/nowhere/Old"], criteria)).unwrap();
        assert_eq!(folder.places, [Place::Folder("/nowhere/Tax".into())]);
        let empty = criteria.replace("<string>/nowhere/Tax</string>", "");
        let folder = SmartFolder::parse(&file(PDFS, &["/nowhere/Old"], &empty)).unwrap();
        assert_eq!(folder.places, [Place::Folder("/nowhere/Old".into())]);
    }

    #[test]
    fn older_files_have_their_places_somewhere_else() {
        let bytes = br#"<plist version="1.0"><dict>
            <key>RawQuery</key><string>(kMDItemFSSize &gt; 5)</string>
            <key>SearchCriteria</key><dict>
              <key>FXScopeArrayOfPaths</key><array><string>/nowhere</string></array>
            </dict></dict></plist>"#;
        let folder = SmartFolder::parse(bytes).unwrap();
        assert_eq!(folder.query, "(kMDItemFSSize > 5)");
        assert_eq!(folder.places, [Place::Folder("/nowhere".into())]);
    }

    #[test]
    fn a_file_without_a_search_is_no_smart_folder() {
        for bytes in [
            &b"hello"[..],
            b"",
            b"<plist version=\"1.0\"><dict/></plist>",
        ] {
            assert_eq!(SmartFolder::parse(bytes), None);
        }
        assert_eq!(SmartFolder::parse(&file(" ", &["/"], "")), None);
    }

    #[test]
    fn what_is_wrong_with_the_file_is_told() {
        let dir = tempfile::tempdir().unwrap();
        let problem = |name: &str| match SmartFolder::read(&dir.path().join(name)) {
            Err(ListError::SmartFolder(problem)) => problem,
            other => panic!("{other:?}"),
        };
        assert_eq!(problem("Gone.savedSearch"), Problem::Gone);
        std::fs::write(dir.path().join("Notes.savedSearch"), b"hello").unwrap();
        assert_eq!(problem("Notes.savedSearch"), Problem::NoSearch);
    }

    /// Spotlight may hang on it, and every file on the Mac is no help.
    #[test]
    fn without_criteria_spotlight_is_not_asked() {
        for query in ["true", "(true)", "((true) && (true))"] {
            let folder = SmartFolder::parse(&file(query, &["/"], "")).unwrap();
            assert!(folder.has_no_criteria(), "{query}");
            assert_eq!(folder.entries(), Ok(Vec::new()));
        }
        let folder = SmartFolder::parse(&file(PDFS, &["/"], "")).unwrap();
        assert!(!folder.has_no_criteria());
    }

    #[test]
    fn smart_folders_are_listed_by_name() {
        let dir = tempfile::tempdir().unwrap();
        for name in [
            "Tax 10.savedSearch",
            "Tax 9.savedSearch",
            "photos.SAVEDSEARCH",
            ".hidden.savedSearch",
            "notes.txt",
        ] {
            std::fs::write(dir.path().join(name), b"").unwrap();
        }
        std::fs::create_dir(dir.path().join("Folder.savedSearch")).unwrap();
        let names: Vec<_> = list(dir.path()).iter().map(|p| name(p)).collect();
        assert_eq!(names, ["photos", "Tax 9", "Tax 10"]);
        assert_eq!(list(&dir.path().join("gone")), Vec::<PathBuf>::new());
    }

    fn record(path: &str, day: u32) -> Vec<u8> {
        format!("{path}   {DATE} = 2026-12-{day:02} 08:00:00 +0000").into_bytes()
    }

    #[test]
    fn the_newest_hits_are_kept() {
        let mut records = vec![record("/a/old.pdf", 1), record("/a/new.pdf", 24)];
        records.push(format!("/a/undated.pdf   {DATE} = (null)").into_bytes());
        records.push(record("/a/mid.pdf", 9));
        let all = newest(&records, true, 10);
        let expected = ["/a/new.pdf", "/a/mid.pdf", "/a/old.pdf", "/a/undated.pdf"];
        assert_eq!(all, expected.map(PathBuf::from));
        assert_eq!(
            newest(&records, true, 2),
            expected[..2].iter().map(PathBuf::from).collect::<Vec<_>>()
        );
    }

    #[test]
    fn what_finder_does_not_show_is_left_out() {
        let shown = [
            "/Users/me/a.pdf",
            "/Applications/Notes.app",
            "/Work/v1.2/a.pdf",
        ];
        let not = [
            "/Users/me/.cache/a.pdf",
            "/Users/me/.a.pdf",
            "/Applications/Notes.app/Contents/Resources/a.pdf",
        ];
        assert!(shown.iter().all(|path| finder_shows(Path::new(path))));
        assert!(!not.iter().any(|path| finder_shows(Path::new(path))));
        let records: Vec<_> = not.iter().map(|path| record(path, 1)).collect();
        assert_eq!(newest(&records, true, 10).len(), 0);
        assert_eq!(newest(&records, false, 10).len(), 3);
    }

    #[test]
    fn mdutil_tells_what_is_indexed() {
        assert!(!says_not_indexed("/:\n\tIndexing enabled. "));
        assert!(says_not_indexed(
            "/Volumes/Photo Drive:\n\tIndexing disabled."
        ));
        assert!(says_not_indexed("Spotlight server is disabled."));
        assert!(!says_not_indexed("Error: unknown indexing state."));
        assert_eq!(drive_of(Path::new("/")).unwrap(), Path::new("/"));
        assert_eq!(drive_of(Path::new("/nowhere/at/all")), None);
    }
}
