//! `in:` — where an item lies (spec 31 §3 "`in:`").

use std::path::Path;

use crate::fold::fold;

/// One `in:` value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FolderScope {
    /// `in:/path` or `in:~/path`: anywhere below that folder. Folded, with
    /// a trailing `/`.
    Below(String),
    /// `in:name` or `in:a/b`: some enclosing folders with these names, in
    /// this order. Folded, wrapped in `/`.
    Named(String),
}

impl FolderScope {
    /// The scope of an `in:` value (quotes removed, `~` is `home`, also
    /// without a `/` after it); `None` when nothing is left.
    pub fn parse(value: &str, home: &Path) -> Option<FolderScope> {
        let value = value.trim_matches('"');
        let trimmed = value.trim_end_matches('/');
        if let Some(rest) = trimmed.strip_prefix('~') {
            let home = home.to_string_lossy();
            let home = home.trim_end_matches('/');
            let rest = rest.trim_start_matches('/');
            let path = if rest.is_empty() {
                format!("{home}/")
            } else {
                format!("{home}/{rest}/")
            };
            return Some(FolderScope::Below(fold(&path)));
        }
        if value.starts_with('/') {
            return Some(FolderScope::Below(format!("{}/", fold(trimmed))));
        }
        (!trimmed.is_empty()).then(|| FolderScope::Named(format!("/{}/", fold(trimmed))))
    }

    /// Whether the item at `path` lies in this scope (the folder itself
    /// doesn't).
    pub fn contains(&self, path: &Path) -> bool {
        FoldedPath::new(path).is_some_and(|path| self.holds(&path))
    }

    /// Whether the item lies in this scope (the folder itself doesn't):
    /// what `in:` keeps.
    pub fn holds(&self, path: &FoldedPath) -> bool {
        self.test(path.parent())
    }

    /// Whether the item is this scope's folder or lies in it: what `!in:`
    /// drops.
    pub fn covers(&self, path: &FoldedPath) -> bool {
        self.test(&path.itself)
    }

    fn test(&self, folder: &str) -> bool {
        match self {
            FolderScope::Below(below) => folder.starts_with(below.as_str()),
            FolderScope::Named(names) => folder.contains(names.as_str()),
        }
    }
}

/// An item's path folded once for every scope: the path itself and its
/// parent folder, both ending in `/`.
pub struct FoldedPath {
    itself: String,
    /// Where the parent's part of `itself` ends (its last `/`).
    cut: usize,
}

impl FoldedPath {
    /// `None` for a path without a parent (`/`).
    pub fn new(path: &Path) -> Option<FoldedPath> {
        let folded = fold(&path.to_string_lossy());
        let trimmed = folded.trim_end_matches('/');
        let cut = trimmed.rfind('/')?;
        Some(FoldedPath {
            itself: format!("{trimmed}/"),
            cut,
        })
    }

    fn parent(&self) -> &str {
        &self.itself[..=self.cut]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOME: &str = "/Users/me";

    fn scope(value: &str) -> FolderScope {
        FolderScope::parse(value, Path::new(HOME)).unwrap()
    }

    fn inside(value: &str, path: &str) -> bool {
        scope(value).contains(Path::new(path))
    }

    #[test]
    fn paths_cover_everything_below() {
        assert!(inside("~/Documents", "/Users/me/Documents/a.pdf"));
        assert!(inside("~/Documents/", "/Users/me/Documents/Tax/2026/a.pdf"));
        assert!(inside("/Users/me/documents", "/Users/me/Documents/a.pdf"));
        assert!(!inside("~/Documents", "/Users/me/Documents"));
        assert!(!inside("~/Doc", "/Users/me/Documents/a.pdf"));
        assert!(!inside("~/Documents", "/Users/me/Desktop/a.pdf"));
        assert!(inside("~", "/Users/me/a.pdf"));
        assert!(inside("~Documents", "/Users/me/Documents/a.pdf"));
        assert!(!inside("~Documents", "/Users/me/a.pdf"));
        assert!(inside("/", "/a.pdf"));
    }

    #[test]
    fn names_match_whole_folders_anywhere() {
        assert!(inside("Projects", "/Users/me/Work/Projects/app/main.rs"));
        assert!(inside("projects", "/Users/me/Projects/x.txt"));
        assert!(!inside("Project", "/Users/me/Projects/x.txt"));
        assert!(!inside("Projects", "/Users/me/Projects"));
        assert!(inside("work/projects", "/Users/me/Work/Projects/x.txt"));
        assert!(!inside("projects/work", "/Users/me/Work/Projects/x.txt"));
    }

    #[test]
    fn exclusions_cover_the_folder_itself() {
        let covers = |value: &str, path: &str| {
            scope(value).covers(&FoldedPath::new(Path::new(path)).unwrap())
        };
        assert!(covers("node_modules", "/p/node_modules"));
        assert!(covers("node_modules", "/p/node_modules/x/index.js"));
        assert!(!covers("node_modules", "/p/node_modules_old"));
        assert!(covers("~/Documents", "/Users/me/Documents"));
        assert!(!covers("~/Documents", "/Users/me/Documents2"));
        assert!(FoldedPath::new(Path::new("/")).is_none());
    }

    #[test]
    fn quotes_and_empty_values() {
        assert!(inside("\"My Files\"", "/Users/me/My Files/a.txt"));
        assert!(inside("\"~/My Files\"", "/Users/me/My Files/a.txt"));
        assert_eq!(FolderScope::parse("\"\"", Path::new(HOME)), None);
    }
}
