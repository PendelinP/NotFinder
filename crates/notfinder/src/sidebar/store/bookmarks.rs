//! The ordered bookmark list (spec 13 "Bookmarks"), persisted as
//! `bookmarks.json`. Pure: no disk access here.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bookmarks {
    pub paths: Vec<PathBuf>,
}

impl Bookmarks {
    pub fn contains(&self, path: &Path) -> bool {
        self.paths.iter().any(|p| p == path)
    }

    pub fn position(&self, path: &Path) -> Option<usize> {
        self.paths.iter().position(|p| p == path)
    }

    /// Pin `path` at the end. Pinning something already pinned does
    /// nothing (returns `false`).
    pub fn add(&mut self, path: PathBuf) -> bool {
        if self.contains(&path) {
            return false;
        }
        self.paths.push(path);
        true
    }

    pub fn remove(&mut self, path: &Path) -> bool {
        let before = self.paths.len();
        self.paths.retain(|p| p != path);
        self.paths.len() != before
    }

    /// Move Up (`-1`) / Move Down (`1`).
    pub fn move_by(&mut self, path: &Path, delta: isize) -> bool {
        let Some(from) = self.position(path) else {
            return false;
        };
        let to = from as isize + delta;
        if to < 0 || to >= self.paths.len() as isize {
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
        if from == to || from >= self.paths.len() || to >= self.paths.len() {
            return false;
        }
        let path = self.paths.remove(from);
        self.paths.insert(to, path);
        true
    }

    /// Drop bookmarks whose paths no longer exist (done at startup).
    pub fn retain_existing(&mut self, exists: impl Fn(&Path) -> bool) -> bool {
        let before = self.paths.len();
        self.paths.retain(|p| exists(p));
        self.paths.len() != before
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn marks(list: &[&str]) -> Bookmarks {
        Bookmarks {
            paths: list.iter().map(PathBuf::from).collect(),
        }
    }

    fn names(b: &Bookmarks) -> Vec<String> {
        b.paths.iter().map(|p| p.display().to_string()).collect()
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
    fn prune_missing() {
        let mut b = marks(&["/a", "/gone", "/b"]);
        assert!(b.retain_existing(|p| p != Path::new("/gone")));
        assert_eq!(names(&b), vec!["/a", "/b"]);
    }

    #[test]
    fn json_round_trip_and_tolerance() {
        let b = marks(&["/a", "/b"]);
        let back: Bookmarks = serde_json::from_str(&serde_json::to_string(&b).unwrap()).unwrap();
        assert_eq!(back, b);
        let empty: Bookmarks = serde_json::from_str(r#"{"future": 1}"#).unwrap();
        assert!(empty.paths.is_empty());
    }
}
