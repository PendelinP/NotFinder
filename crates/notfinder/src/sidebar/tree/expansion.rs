//! Which folders are expanded in which section (spec 40 F01): pure state,
//! no I/O. Expansion is per section ("favorites", "group:Work", "this-mac",
//! ...), so the same folder can be open in one section and closed in
//! another. Also remembers the row a click hit, so that a double-click
//! toggles that row even when the first click moved the rows.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The second click of a double-click must come this soon.
pub const DOUBLE_CLICK: Duration = Duration::from_millis(600);

#[derive(Default)]
pub struct Expansion {
    sections: HashMap<String, HashSet<PathBuf>>,
    last_click: Option<(String, PathBuf, Instant)>,
}

impl Expansion {
    pub fn is_expanded(&self, section: &str, path: &Path) -> bool {
        self.sections
            .get(section)
            .is_some_and(|set| set.contains(path))
    }

    pub fn toggle(&mut self, section: &str, path: &Path) {
        let set = self.sections.entry(section.to_string()).or_default();
        if !set.remove(path) {
            set.insert(path.to_path_buf());
        }
    }

    /// Expand `paths` in `section`. Returns whether anything changed.
    pub fn expand(&mut self, section: &str, paths: impl IntoIterator<Item = PathBuf>) -> bool {
        let set = self.sections.entry(section.to_string()).or_default();
        let before = set.len();
        set.extend(paths);
        set.len() != before
    }

    /// A folder is gone: collapse it and everything below it everywhere.
    pub fn forget(&mut self, path: &Path) {
        for set in self.sections.values_mut() {
            set.retain(|p| !p.starts_with(path));
        }
    }

    /// Every expanded folder (they stay cached).
    pub fn all(&self) -> HashSet<&PathBuf> {
        self.sections.values().flatten().collect()
    }

    /// A single click hit the row of `path` in `section`.
    pub fn record_click(&mut self, section: &str, path: &Path, at: Instant) {
        self.last_click = Some((section.to_string(), path.to_path_buf(), at));
    }

    /// The second click of a double-click at `now`: toggle the row the
    /// first click hit. Returns the section and folder toggled, if any.
    pub fn toggle_last_clicked(&mut self, now: Instant) -> Option<(String, PathBuf)> {
        let (section, path, at) = self.last_click.take()?;
        if now.saturating_duration_since(at) >= DOUBLE_CLICK {
            return None;
        }
        self.toggle(&section, &path);
        Some((section, path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toggling_is_per_section() {
        let mut e = Expansion::default();
        let docs = Path::new("/Users/me/Documents");
        e.toggle("favorites", docs);
        assert!(e.is_expanded("favorites", docs));
        assert!(!e.is_expanded("this-mac", docs));
        e.toggle("favorites", docs);
        assert!(!e.is_expanded("favorites", docs));
    }

    #[test]
    fn reveal_expands_once_and_stays_collapsed_after() {
        let mut e = Expansion::default();
        let chain = vec![PathBuf::from("/Users/me"), PathBuf::from("/Users/me/a")];
        assert!(e.expand("this-mac", chain.clone()));
        assert!(!e.expand("this-mac", chain));
        e.toggle("this-mac", Path::new("/Users/me/a"));
        assert!(!e.is_expanded("this-mac", Path::new("/Users/me/a")));
        assert!(e.is_expanded("this-mac", Path::new("/Users/me")));
    }

    #[test]
    fn a_deleted_folder_is_collapsed_everywhere() {
        let mut e = Expansion::default();
        e.expand(
            "favorites",
            vec![PathBuf::from("/a"), PathBuf::from("/a/b")],
        );
        e.expand("this-mac", vec![PathBuf::from("/a/b"), PathBuf::from("/c")]);
        e.forget(Path::new("/a"));
        assert!(!e.is_expanded("favorites", Path::new("/a/b")));
        assert!(!e.is_expanded("this-mac", Path::new("/a/b")));
        assert!(e.is_expanded("this-mac", Path::new("/c")));
        assert_eq!(e.all().len(), 1);
    }

    #[test]
    fn double_click_toggles_the_row_the_first_click_hit() {
        let mut e = Expansion::default();
        let start = Instant::now();
        // The first click opened ~/x, which moved it to the top of Recents;
        // the second click lands on another row but toggles ~/x.
        e.record_click("recents", Path::new("/Users/me/x"), start);
        assert_eq!(
            e.toggle_last_clicked(start + Duration::from_millis(300)),
            Some(("recents".to_string(), PathBuf::from("/Users/me/x")))
        );
        assert!(e.is_expanded("recents", Path::new("/Users/me/x")));
        // Only once per first click.
        assert_eq!(
            e.toggle_last_clicked(start + Duration::from_millis(400)),
            None
        );
        // Too slow: not a double-click.
        e.record_click("recents", Path::new("/Users/me/y"), start);
        assert_eq!(e.toggle_last_clicked(start + Duration::from_secs(2)), None);
        assert!(!e.is_expanded("recents", Path::new("/Users/me/y")));
    }
}
