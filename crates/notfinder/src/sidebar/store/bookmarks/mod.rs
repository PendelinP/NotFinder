//! The ordered bookmark list (spec 13 "Bookmarks"), persisted as
//! `bookmarks.json`. Pure: no disk access here.
//!
//! * `text.rs`: how an entry and the file around it are written.
//! * `sync.rs`: keeping the list and the file the same while both the user
//!   and scripts change them.

pub mod sync;
mod text;

use std::path::{Path, PathBuf};

use text::Frame;

#[derive(Clone, Debug, PartialEq)]
pub struct Bookmark {
    pub path: PathBuf,
    /// The user's own name for it, instead of the item's.
    pub name: Option<String>,
}

/// An entry of the file's list.
#[derive(Clone, Debug, PartialEq)]
struct Entry {
    /// As it is in the file.
    text: String,
    /// Unusual blanks before it, such as an empty line.
    gap: Option<String>,
    /// `None` for an entry NotFinder doesn't understand (from a newer
    /// version, or a slip). It isn't shown and stays in the file.
    mark: Option<Bookmark>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bookmarks {
    entries: Vec<Entry>,
    frame: Frame,
    /// What `~` stands for.
    home: PathBuf,
}

impl Bookmarks {
    /// No bookmarks yet.
    pub fn new(home: &Path) -> Self {
        Bookmarks {
            entries: Vec::new(),
            frame: Frame::default(),
            home: home.to_path_buf(),
        }
    }

    /// Read the file's text. A path that is listed again is one bookmark, at
    /// its first place and with the first name given to it.
    pub fn parse(text: &str, home: &Path) -> Result<Self, String> {
        let (frame, entries) = text::read(text)?;
        let mut list = Bookmarks {
            frame,
            ..Bookmarks::new(home)
        };
        for (text, gap) in entries {
            let mark = text::bookmark(&text, home);
            if let Some(mark) = &mark {
                if let Some(first) = list.get(&mark.path) {
                    if first.name.is_none() {
                        list.rename(&mark.path, mark.name.as_deref());
                    }
                    continue;
                }
            }
            list.entries.push(Entry { text, gap, mark });
        }
        Ok(list)
    }

    /// The file's new text.
    pub fn to_text(&self) -> String {
        self.frame.write(
            self.entries
                .iter()
                .map(|e| (e.text.as_str(), e.gap.as_deref())),
        )
    }

    /// The bookmarks, top to bottom.
    pub fn iter(&self) -> impl Iterator<Item = &Bookmark> {
        self.entries.iter().filter_map(|e| e.mark.as_ref())
    }

    /// The entries NotFinder doesn't understand, as they are in the file.
    pub fn unknown(&self) -> impl Iterator<Item = &str> {
        self.entries
            .iter()
            .filter(|e| e.mark.is_none())
            .map(|e| e.text.as_str())
    }

    pub fn len(&self) -> usize {
        self.iter().count()
    }

    pub fn get(&self, path: &Path) -> Option<&Bookmark> {
        self.iter().find(|m| m.path == path)
    }

    pub fn contains(&self, path: &Path) -> bool {
        self.get(path).is_some()
    }

    pub fn position(&self, path: &Path) -> Option<usize> {
        self.iter().position(|m| m.path == path)
    }

    /// Pin `path` at the end. Pinning something already pinned does
    /// nothing (returns `false`). In a file that uses `~`, so does the new
    /// entry.
    pub fn add(&mut self, path: PathBuf) -> bool {
        if self.contains(&path) {
            return false;
        }
        let tilde = self.entries.iter().any(|e| text::uses_tilde(&e.text));
        let Some(text) = text::entry(&path, &self.home, tilde) else {
            log::warn!("can't bookmark {}: its name isn't text", path.display());
            return false;
        };
        self.entries.push(Entry {
            text,
            gap: None,
            mark: Some(Bookmark { path, name: None }),
        });
        true
    }

    pub fn remove(&mut self, path: &Path) -> bool {
        let before = self.entries.len();
        self.entries
            .retain(|e| e.mark.as_ref().is_none_or(|m| m.path != path));
        self.entries.len() != before
    }

    /// Give the bookmark a name of its own. None, or a blank one, brings the
    /// item's back.
    pub fn rename(&mut self, path: &Path, name: Option<&str>) -> bool {
        let name = name.and_then(text::clean_name);
        for entry in &mut self.entries {
            if let Some(mark) = entry.mark.as_mut().filter(|m| m.path == path) {
                if mark.name == name {
                    return false;
                }
                entry.text = text::renamed(&entry.text, name.as_deref());
                mark.name = name;
                return true;
            }
        }
        false
    }

    /// Move Up (`-1`) / Move Down (`1`).
    pub fn move_by(&mut self, path: &Path, delta: isize) -> bool {
        let Some(from) = self.position(path) else {
            return false;
        };
        let to = from as isize + delta;
        if to < 0 {
            return false;
        }
        self.move_to(from, to as usize)
    }

    /// Drag and drop: `path` goes to edge `edge` of the list (0 is above the
    /// first bookmark, `len` below the last).
    pub fn move_to_edge(&mut self, path: &Path, edge: usize) -> bool {
        let Some(from) = self.position(path) else {
            return false;
        };
        // Those below it move up when it leaves.
        self.move_to(from, if edge > from { edge - 1 } else { edge })
    }

    /// The bookmark at `from` takes the place of the one at `to` (the
    /// others shift).
    fn move_to(&mut self, from: usize, to: usize) -> bool {
        // Entries that aren't shown don't count.
        let places: Vec<usize> = (0..self.entries.len())
            .filter(|&i| self.entries[i].mark.is_some())
            .collect();
        let (Some(&from), Some(&to)) = (places.get(from), places.get(to)) else {
            return false;
        };
        if from == to {
            return false;
        }
        let entry = self.entries.remove(from);
        self.entries.insert(to, entry);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: &str = "/Users/anna";

    fn marks(list: &[&str]) -> Bookmarks {
        let mut marks = Bookmarks::new(Path::new(HOME));
        for path in list {
            marks.add(path.into());
        }
        marks
    }

    fn parse(text: &str) -> Bookmarks {
        Bookmarks::parse(text, Path::new(HOME)).unwrap()
    }

    fn names(b: &Bookmarks) -> Vec<String> {
        b.iter().map(|m| m.path.display().to_string()).collect()
    }

    fn name<'a>(b: &'a Bookmarks, path: &str) -> Option<&'a str> {
        b.get(Path::new(path)).unwrap().name.as_deref()
    }

    #[test]
    fn add_is_idempotent_and_appends() {
        let mut b = marks(&["/a"]);
        assert!(b.add("/b".into()));
        assert!(!b.add("/a".into()));
        assert_eq!(names(&b), vec!["/a", "/b"]);
        assert!(b.remove(Path::new("/a")));
        assert!(!b.remove(Path::new("/a")));
        assert_eq!(names(&b), vec!["/b"]);
    }

    #[test]
    fn move_up_and_down() {
        let mut b = marks(&["/a", "/b", "/c"]);
        assert!(!b.move_by(Path::new("/a"), -1));
        assert!(b.move_by(Path::new("/c"), -1));
        assert_eq!(names(&b), vec!["/a", "/c", "/b"]);
        assert!(!b.move_by(Path::new("/b"), 1));
        assert!(b.move_by(Path::new("/a"), 1));
        assert_eq!(names(&b), vec!["/c", "/a", "/b"]);
    }

    #[test]
    fn drag_to_an_edge() {
        let mut b = marks(&["/a", "/b", "/c", "/d"]);
        assert!(b.move_to_edge(Path::new("/a"), 3));
        assert_eq!(names(&b), vec!["/b", "/c", "/a", "/d"]);
        assert!(b.move_to_edge(Path::new("/d"), 0));
        assert_eq!(names(&b), vec!["/d", "/b", "/c", "/a"]);
        assert!(b.move_to_edge(Path::new("/b"), 4));
        assert_eq!(names(&b), vec!["/d", "/c", "/a", "/b"]);
        // The edges above and below itself.
        assert!(!b.move_to_edge(Path::new("/c"), 1));
        assert!(!b.move_to_edge(Path::new("/c"), 2));
        assert!(!b.move_to_edge(Path::new("/gone"), 0));
        assert!(!b.move_to_edge(Path::new("/c"), 9));
    }

    #[test]
    fn names_of_their_own() {
        let mut b = marks(&["/x/Website", "/y/Website"]);
        let path = Path::new("/y/Website");
        assert_eq!(name(&b, "/y/Website"), None);
        assert!(b.rename(path, Some("Clients/Website ")));
        assert_eq!(name(&b, "/y/Website"), Some("Clients/Website"));
        assert_eq!(name(&b, "/x/Website"), None);
        // The same again, and a bookmark that is gone.
        assert!(!b.rename(path, Some("Clients/Website")));
        assert!(!b.rename(Path::new("/gone"), Some("A")));
        // A moved bookmark keeps it.
        assert!(b.move_by(path, -1));
        assert_eq!(name(&b, "/y/Website"), Some("Clients/Website"));
        // Indented is another name, and is written that way.
        assert!(b.rename(path, Some("  Clients/Website")));
        assert_eq!(name(&b, "/y/Website"), Some("  Clients/Website"));
        assert_eq!(parse(&b.to_text()), b);
        // Blank means the folder's name, like none.
        assert!(b.rename(path, Some("  ")));
        assert_eq!(name(&b, "/y/Website"), None);
        assert!(!b.rename(path, None));
        assert_eq!(b, {
            let mut same = marks(&["/x/Website", "/y/Website"]);
            same.move_by(path, -1);
            same
        });
    }

    /// The example in issue #45.
    const FILE: &str = r#"{
  "paths": [
    "~/some-user",
    { "path": "~/Library/CloudStorage/Dropbox/some-user", "name": "Dropbox/some-user" }
  ]
}
"#;
    const DROPBOX: &str = "/Users/anna/Library/CloudStorage/Dropbox/some-user";

    #[test]
    fn the_documented_file() {
        let b = parse(FILE);
        assert_eq!(names(&b), vec!["/Users/anna/some-user", DROPBOX]);
        assert_eq!(name(&b, "/Users/anna/some-user"), None);
        assert_eq!(name(&b, DROPBOX), Some("Dropbox/some-user"));
        assert_eq!(b.to_text(), FILE);
    }

    #[test]
    fn a_change_leaves_the_other_entries_alone() {
        let mut b = parse(FILE);
        b.move_by(Path::new(DROPBOX), -1);
        b.add("/Users/anna/Taxes".into());
        b.add("/Volumes/Backup".into());
        b.rename(Path::new("/Users/anna/some-user"), Some("Me"));
        let text = r#"{
  "paths": [
    { "path": "~/Library/CloudStorage/Dropbox/some-user", "name": "Dropbox/some-user" },
    { "path": "~/some-user", "name": "Me" },
    "~/Taxes",
    "/Volumes/Backup"
  ]
}
"#;
        assert_eq!(b.to_text(), text);
        // What is written is read as the same list.
        assert_eq!(parse(text), b);
    }

    #[test]
    fn files_from_before_names() {
        let old = "{\n  \"paths\": [\n    \"/Users/anna/a\",\n    \"/b\"\n  ]\n}";
        let mut b = parse(old);
        assert_eq!(names(&b), vec!["/Users/anna/a", "/b"]);
        // It has full paths, so new ones are full too.
        b.add("/Users/anna/c".into());
        b.remove(Path::new("/b"));
        assert_eq!(b.to_text(), old.replace("/b", "/Users/anna/c"));
        assert_eq!(names(&parse(r#"{"future": 1}"#)), Vec::<String>::new());
    }

    #[test]
    fn a_new_file() {
        let mut b = marks(&["/a", "/b"]);
        let text = "{\n  \"paths\": [\n    \"/a\",\n    \"/b\"\n  ]\n}\n";
        assert_eq!(b.to_text(), text);
        b.remove(Path::new("/a"));
        b.remove(Path::new("/b"));
        assert_eq!(b.to_text(), "{\n  \"paths\": []\n}\n");
    }

    #[test]
    fn repeated_paths_are_one_bookmark() {
        let b = parse(
            r#"{"paths": ["~/a", "/b", "/Users/anna/a/", {"path": "/b/", "name": "B"},
                {"path": "/b", "name": "Later"}]}"#,
        );
        assert_eq!(names(&b), vec!["/Users/anna/a", "/b"]);
        assert_eq!(name(&b, "/b"), Some("B"));
        // The next change tidies the file up.
        assert_eq!(
            b.to_text(),
            r#"{"paths": ["~/a", { "path": "/b", "name": "B" }]}"#
        );
    }

    #[test]
    fn entries_it_does_not_know_stay_in_the_file() {
        let mut b = parse(r#"{"paths": ["/a", {"line": true}, "/b", "docs", "/c"]}"#);
        assert_eq!(names(&b), vec!["/a", "/b", "/c"]);
        assert_eq!((b.len(), b.unknown().count()), (3, 2));
        assert_eq!(b.position(Path::new("/c")), Some(2));
        assert!(b.move_to_edge(Path::new("/c"), 0));
        assert_eq!(names(&b), vec!["/c", "/a", "/b"]);
        assert!(b.move_by(Path::new("/a"), 1));
        assert_eq!(names(&b), vec!["/c", "/b", "/a"]);
        assert!(b.remove(Path::new("/b")));
        assert_eq!(
            b.to_text(),
            r#"{"paths": ["/c", {"line": true}, "/a", "docs"]}"#
        );
    }
}
