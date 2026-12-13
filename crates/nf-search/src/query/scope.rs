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
    /// The scope of an `in:` value (quotes removed, `~` is `home`); `None`
    /// when nothing is left.
    pub fn parse(value: &str, home: &Path) -> Option<FolderScope> {
        let value = value.trim_matches('"');
        let trimmed = value.trim_end_matches('/');
        if let Some(rest) = trimmed.strip_prefix('~') {
            let home = home.to_string_lossy();
            let home = home.trim_end_matches('/');
            return Some(FolderScope::Below(fold(&format!("{home}{rest}/"))));
        }
        if value.starts_with('/') {
            return Some(FolderScope::Below(format!("{}/", fold(trimmed))));
        }
        (!trimmed.is_empty()).then(|| FolderScope::Named(format!("/{}/", fold(trimmed))))
    }

    /// Whether the item at `path` lies in this scope.
    pub fn contains(&self, path: &Path) -> bool {
        let Some(parent) = path.parent() else {
            return false;
        };
        let parent = format!("{}/", fold(&parent.to_string_lossy()).trim_end_matches('/'));
        match self {
            FolderScope::Below(folder) => parent.starts_with(folder.as_str()),
            FolderScope::Named(names) => parent.contains(names.as_str()),
        }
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
    fn quotes_and_empty_values() {
        assert!(inside("\"My Files\"", "/Users/me/My Files/a.txt"));
        assert!(inside("\"~/My Files\"", "/Users/me/My Files/a.txt"));
        assert_eq!(FolderScope::parse("\"\"", Path::new(HOME)), None);
    }
}
