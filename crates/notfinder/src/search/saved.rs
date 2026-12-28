//! Saved searches (spec 40 F14): a folder and a filter query, listed in
//! the sidebar's Saved Searches section, persisted in order in
//! `saved_searches.json`.

use std::path::{Path, PathBuf};

use gpui::{App, Global};
use nf_i18n::tf;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedSearch {
    pub folder: PathBuf,
    /// Stored exactly as typed (any character, tabs included).
    pub query: String,
}

impl SavedSearch {
    /// `“query” in Folder`.
    pub fn label(&self) -> String {
        label(&self.folder, &self.query)
    }
}

/// `“query” in Folder` (curly quotes, folder by display name).
pub fn label(folder: &Path, query: &str) -> String {
    tf!(
        "“{}” in {}",
        query.trim(),
        nf_core::entry::display_name(folder)
    )
}

/// The saved searches, in the order they were saved.
#[derive(Default)]
pub struct SavedSearches(pub Vec<SavedSearch>);

impl Global for SavedSearches {}

fn file() -> PathBuf {
    crate::paths::support_dir().join("saved_searches.json")
}

/// Parse `saved_searches.json`: broken entries (no folder, empty query)
/// are skipped; a broken file is an empty list.
pub fn parse(json: &str) -> Vec<SavedSearch> {
    let entries: Vec<serde_json::Value> = serde_json::from_str(json).unwrap_or_default();
    entries
        .into_iter()
        .filter_map(|v| serde_json::from_value::<SavedSearch>(v).ok())
        .filter(|s| !s.folder.as_os_str().is_empty() && !s.query.trim().is_empty())
        .collect()
}

pub fn init(cx: &mut App) {
    if cx.has_global::<SavedSearches>() {
        return;
    }
    let list = std::fs::read_to_string(file())
        .map(|json| parse(&json))
        .unwrap_or_default();
    cx.set_global(SavedSearches(list));
}

pub fn all(cx: &App) -> Vec<SavedSearch> {
    cx.try_global::<SavedSearches>()
        .map(|s| s.0.clone())
        .unwrap_or_default()
}

pub fn is_saved(folder: &Path, query: &str, cx: &App) -> bool {
    cx.try_global::<SavedSearches>()
        .is_some_and(|s| s.0.iter().any(|e| e.folder == folder && e.query == query))
}

/// Add `(folder, query)`, or remove it when it is already saved.
pub fn toggle_in(list: &mut Vec<SavedSearch>, folder: PathBuf, query: String) {
    if let Some(i) = list
        .iter()
        .position(|e| e.folder == folder && e.query == query)
    {
        list.remove(i);
    } else if !query.trim().is_empty() {
        list.push(SavedSearch { folder, query });
    }
}

/// Save or forget a search, persist, and tell the user.
pub fn toggle(folder: PathBuf, query: String, cx: &mut App) {
    let was_saved = is_saved(&folder, &query, cx);
    let label = label(&folder, &query);
    let list = {
        let saved = cx.default_global::<SavedSearches>();
        toggle_in(&mut saved.0, folder, query);
        saved.0.clone()
    };
    cx.refresh_windows();
    crate::notices::show(
        cx,
        if was_saved {
            tf!("Forgot the saved search {label}")
        } else {
            tf!("Saved the search {label}")
        },
    );
    cx.background_executor()
        .spawn(async move {
            let result = serde_json::to_vec_pretty(&list)
                .map_err(std::io::Error::other)
                .and_then(|json| crate::paths::write_atomic(&file(), &json));
            if let Err(e) = result {
                log::warn!("can't save saved searches: {e}");
            }
        })
        .detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_with_a_tab() {
        let list = vec![
            SavedSearch {
                folder: "/Users/me/Code".into(),
                query: "ext:rs\tmain".into(),
            },
            SavedSearch {
                folder: "/Users/me".into(),
                query: "kind:image".into(),
            },
        ];
        let json = serde_json::to_string(&list).unwrap();
        assert_eq!(parse(&json), list);
    }

    #[test]
    fn broken_entries_are_skipped() {
        let json = r#"[
            {"folder": "/a", "query": "x"},
            {"query": "no folder"},
            {"folder": "/b", "query": "   "},
            {"folder": "/c"},
            42,
            {"folder": "/d", "query": "y", "future": true}
        ]"#;
        let list = parse(json);
        let queries: Vec<_> = list.iter().map(|s| s.query.as_str()).collect();
        assert_eq!(queries, vec!["x", "y"]);
        assert!(parse("{broken").is_empty());
    }

    #[test]
    fn toggle_flips_between_save_and_forget() {
        let mut list = Vec::new();
        toggle_in(&mut list, "/a".into(), "q".into());
        assert_eq!(list.len(), 1);
        toggle_in(&mut list, "/b".into(), "q".into());
        toggle_in(&mut list, "/a".into(), "q".into());
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].folder, PathBuf::from("/b"));
        toggle_in(&mut list, "/a".into(), "  ".into());
        assert_eq!(list.len(), 1);
    }

    #[test]
    fn labels() {
        assert_eq!(
            label(Path::new("/Users/me/Code"), "ext:rs main"),
            "“ext:rs main” in Code"
        );
    }
}
