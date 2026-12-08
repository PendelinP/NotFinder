//! The palette's path browsing (spec 30 §4.2): a query starting with `/`
//! or `~` lists a folder's children, best match for the partial name first.

use std::cmp::Ordering;
use std::path::{Path, PathBuf};

use crate::fold::fold;
use crate::text_score::browse_score;

/// Rows shown at most.
pub const MAX_ROWS: usize = 50;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BrowseRow {
    pub name: String,
    pub path: PathBuf,
    /// Folders, and symlinks that point at folders.
    pub is_dir: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Browse {
    /// The base folder doesn't exist (one inert row).
    NotFound(PathBuf),
    Rows(Vec<BrowseRow>),
}

/// Split a path query into its base folder and partial name, or `None`
/// when the query is not a path (doesn't start with `/` or `~`).
pub fn parse(query: &str, home: &Path) -> Option<(PathBuf, String)> {
    if !(query.starts_with('/') || query.starts_with('~')) {
        return None;
    }
    let home = home.to_string_lossy();
    let expanded = if query == "~" {
        format!("{home}/")
    } else if let Some(rest) = query.strip_prefix("~/") {
        format!("{home}/{rest}")
    } else {
        query.to_string()
    };
    let (base, partial) = if expanded.ends_with('/') {
        (expanded.trim_end_matches('/').to_string(), String::new())
    } else {
        match expanded.rfind('/') {
            Some(cut) => (expanded[..cut].to_string(), expanded[cut + 1..].to_string()),
            None => (String::new(), expanded.clone()),
        }
    };
    let base = if base.is_empty() {
        "/".to_string()
    } else {
        base
    };
    Some((PathBuf::from(base), partial))
}

/// List `base` (hidden entries included) ranked for `partial`. Blocks.
pub fn browse(base: &Path, partial: &str) -> Browse {
    let Ok(read) = std::fs::read_dir(base) else {
        return Browse::NotFound(base.to_path_buf());
    };
    let rows = read
        .flatten()
        .map(|entry| {
            let path = entry.path();
            let is_dir = match entry.file_type() {
                Ok(t) if t.is_symlink() => path.is_dir(),
                Ok(t) => t.is_dir(),
                Err(_) => false,
            };
            BrowseRow {
                name: entry.file_name().to_string_lossy().into_owned(),
                path,
                is_dir,
            }
        })
        .collect();
    Browse::Rows(rank(rows, partial))
}

/// Order rows: empty partial → folders first, then A–Z; otherwise best
/// match first, ties folders first then A–Z. Every row stays (the partial
/// only re-orders); at most [`MAX_ROWS`].
pub fn rank(rows: Vec<BrowseRow>, partial: &str) -> Vec<BrowseRow> {
    let partial = fold(partial);
    let mut keyed: Vec<(i64, String, BrowseRow)> = rows
        .into_iter()
        .map(|row| {
            let name = fold(&row.name);
            let score = if partial.is_empty() {
                0
            } else {
                browse_score(&name, &partial)
            };
            (score, name, row)
        })
        .collect();
    keyed.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then(b.2.is_dir.cmp(&a.2.is_dir))
            .then_with(|| a.1.cmp(&b.1))
            .then(Ordering::Equal)
    });
    keyed.truncate(MAX_ROWS);
    keyed.into_iter().map(|(_, _, row)| row).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(base: &str, partial: &str) -> Option<(PathBuf, String)> {
        Some((PathBuf::from(base), partial.to_string()))
    }

    #[test]
    fn splitting() {
        let home = Path::new("/Users/me");
        assert_eq!(parse("~", home), p("/Users/me", ""));
        assert_eq!(parse("~/", home), p("/Users/me", ""));
        assert_eq!(parse("~/Doc", home), p("/Users/me", "Doc"));
        assert_eq!(parse("~/Documents/", home), p("/Users/me/Documents", ""));
        assert_eq!(parse("/", home), p("/", ""));
        assert_eq!(parse("/Us", home), p("/", "Us"));
        assert_eq!(parse("/Users//", home), p("/Users", ""));
        assert_eq!(parse("~other", home), p("/", "~other"));
        assert_eq!(parse("Documents", home), None);
    }

    fn row(name: &str, is_dir: bool) -> BrowseRow {
        BrowseRow {
            name: name.to_string(),
            path: PathBuf::from("/x").join(name),
            is_dir,
        }
    }

    #[test]
    fn ranking() {
        let rows = vec![
            row("zeta.txt", false),
            row("Music", true),
            row("alpha.txt", false),
            row("Documents", true),
        ];
        let names = |rows: Vec<BrowseRow>| rows.into_iter().map(|r| r.name).collect::<Vec<_>>();
        assert_eq!(
            names(rank(rows.clone(), "")),
            vec!["Documents", "Music", "alpha.txt", "zeta.txt"]
        );
        let ranked = names(rank(rows, "doc"));
        assert_eq!(ranked[0], "Documents");
        assert_eq!(ranked.len(), 4);
    }

    #[test]
    fn lists_hidden_entries_and_reports_missing_folders() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(".hidden"), b"").unwrap();
        std::fs::create_dir(dir.path().join("sub")).unwrap();
        let Browse::Rows(rows) = browse(dir.path(), "") else {
            panic!("expected rows");
        };
        assert_eq!(rows.len(), 2);
        assert!(rows[0].is_dir && rows[0].name == "sub");
        assert_eq!(
            browse(&dir.path().join("nope"), ""),
            Browse::NotFound(dir.path().join("nope"))
        );
    }
}
