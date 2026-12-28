//! Saved searches (spec 40 F14): a query, where it looks and an optional
//! name, listed in the sidebar's Saved Searches section and persisted in
//! order in `saved_searches.json`.

use std::path::{Path, PathBuf};

use gpui::{App, Global};
use nf_core::entry::display_name;
use nf_i18n::{quoted, tf};
use serde::{Deserialize, Serialize};

use crate::pane::location::SearchQuery;
use crate::pane::TabLocation;

/// Where a saved search looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Scope {
    /// The folder alone: it opens with the query in its filter.
    #[default]
    Folder,
    /// The folder with its subfolders, in a results tab.
    Subfolders,
    /// The whole home folder, like the palette, in a results tab.
    Home,
}

impl Scope {
    fn is_folder(&self) -> bool {
        *self == Scope::Folder
    }
}

/// Files of versions before names and scopes have only `folder` and `query`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedSearch {
    /// The user's name for it; without one the search itself is shown.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The home folder for [`Scope::Home`], which doesn't use it.
    pub folder: PathBuf,
    /// Stored exactly as typed (any character, tabs included).
    pub query: String,
    #[serde(skip_serializing_if = "Scope::is_folder")]
    pub scope: Scope,
}

impl SavedSearch {
    /// The home folder with its subfolders is the whole home folder.
    pub fn new(query: impl Into<String>, scope: Scope, folder: impl Into<PathBuf>) -> Self {
        let (home, folder) = (nf_core::places::home_dir(), folder.into());
        let (scope, folder) = match scope {
            Scope::Home => (Scope::Home, home),
            Scope::Subfolders if folder == home => (Scope::Home, home),
            Scope::Folder | Scope::Subfolders => (scope, folder),
        };
        SavedSearch {
            name: None,
            folder,
            query: query.into(),
            scope,
        }
    }

    /// Whether both look for the same in the same place, whatever their names.
    pub fn is_same(&self, other: &SavedSearch) -> bool {
        self.scope == other.scope
            && self.query.trim() == other.query.trim()
            && (self.scope == Scope::Home || self.folder == other.folder)
    }

    /// `“query” in Folder`, `“query” in all of Folder`, `“query” in Home`.
    pub fn summary(&self) -> String {
        let query = self.query.trim();
        match self.scope {
            Scope::Folder => tf!("“{}” in {}", query, display_name(&self.folder)),
            Scope::Subfolders => tf!("“{}” in all of {}", query, display_name(&self.folder)),
            Scope::Home => tf!("“{}” in Home", query),
        }
    }

    /// What the sidebar calls it.
    pub fn title(&self) -> String {
        self.name.clone().unwrap_or_else(|| self.summary())
    }

    /// The results tab of a search over many folders. A search of one
    /// folder is that folder with a filter: `None`.
    pub fn results(&self) -> Option<TabLocation> {
        let scope = match self.scope {
            Scope::Folder => return None,
            Scope::Subfolders => Some(self.folder.clone()),
            Scope::Home => None,
        };
        Some(TabLocation::SearchResults(SearchQuery {
            text: self.query.trim().to_string(),
            scope,
            find: None,
        }))
    }

    /// The search a results tab shows, without a name. Not for Find Files.
    pub fn of_results(location: &TabLocation) -> Option<SavedSearch> {
        let TabLocation::SearchResults(query) = location else {
            return None;
        };
        if query.find.is_some() {
            return None;
        }
        Some(match &query.scope {
            Some(folder) => SavedSearch::new(&query.text, Scope::Subfolders, folder),
            None => SavedSearch::new(&query.text, Scope::Home, ""),
        })
    }
}

/// The name in `typed`: none when it is blank or what `search` is called
/// without one.
pub fn own_name(typed: &str, search: &SavedSearch) -> Option<String> {
    let typed = typed.trim();
    (!typed.is_empty() && typed != search.summary()).then(|| typed.to_string())
}

/// The saved searches, in the order they were saved.
#[derive(Default)]
pub struct SavedSearches(pub Vec<SavedSearch>);

impl Global for SavedSearches {}

impl SavedSearches {
    pub fn find(&self, search: &SavedSearch) -> Option<&SavedSearch> {
        self.0.iter().find(|s| s.is_same(search))
    }

    /// Add `search`. One that is saved already keeps its place and takes
    /// the new name, if there is one.
    fn save(&mut self, search: SavedSearch) {
        match self.0.iter_mut().find(|s| s.is_same(&search)) {
            Some(known) => known.name = search.name.or(known.name.take()),
            None if !search.query.trim().is_empty() => self.0.push(search),
            None => {}
        }
    }

    fn rename(&mut self, search: &SavedSearch, name: Option<String>) {
        if let Some(known) = self.0.iter_mut().find(|s| s.is_same(search)) {
            known.name = name;
        }
    }

    fn remove(&mut self, search: &SavedSearch) {
        self.0.retain(|s| !s.is_same(search));
    }
}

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
        .map(|mut s| {
            s.name = s.name.filter(|name| !name.trim().is_empty());
            s
        })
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

/// The saved search that looks for the same as `search`, with its name.
pub fn find(search: &SavedSearch, cx: &App) -> Option<SavedSearch> {
    cx.try_global::<SavedSearches>()?.find(search).cloned()
}

/// The user's name for the search of a results tab, if it is saved.
pub fn name_of(location: &TabLocation, cx: &App) -> Option<String> {
    find(&SavedSearch::of_results(location)?, cx)?.name
}

pub fn save(search: SavedSearch, cx: &mut App) {
    crate::notices::show(cx, tf!("Saved {} in the sidebar", shown(&search)));
    update(cx, |list| list.save(search));
}

pub fn rename(search: &SavedSearch, name: Option<String>, cx: &mut App) {
    update(cx, |list| list.rename(search, name));
}

pub fn remove(search: &SavedSearch, cx: &mut App) {
    crate::notices::show(cx, tf!("Removed the saved search {}", shown(search)));
    update(cx, |list| list.remove(search));
}

/// `“Name”`; a search without one has its quotes already.
fn shown(search: &SavedSearch) -> String {
    match &search.name {
        Some(name) => quoted(name),
        None => search.summary(),
    }
}

/// Change the list and write it.
fn update(cx: &mut App, change: impl FnOnce(&mut SavedSearches)) {
    let list = {
        let saved = cx.default_global::<SavedSearches>();
        change(saved);
        saved.0.clone()
    };
    cx.refresh_windows();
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

/// A search that can be saved, with what the Save Search dialog starts from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Draft {
    pub query: String,
    /// The folder it was typed in; none for a results tab of the home folder.
    pub folder: Option<PathBuf>,
    /// Where it looks now.
    pub scope: Scope,
}

impl Draft {
    /// The search as it is now, without a name.
    pub fn current(&self) -> SavedSearch {
        self.search(self.scope)
    }

    /// The places to choose from, narrowest first.
    pub fn scopes(&self, home: &Path) -> Vec<Scope> {
        let mut scopes = Vec::new();
        if let Some(folder) = &self.folder {
            // `^start` and `!not` mean something to the palette only: the
            // filter would look for names with those characters.
            if self.scope == Scope::Folder || !uses_name_syntax(&self.query) {
                scopes.push(Scope::Folder);
            }
            if folder != home {
                scopes.push(Scope::Subfolders);
            }
        }
        scopes.push(Scope::Home);
        scopes
    }

    /// The search with `scope` chosen, without a name.
    pub fn search(&self, scope: Scope) -> SavedSearch {
        SavedSearch::new(&self.query, scope, self.folder.clone().unwrap_or_default())
    }
}

fn uses_name_syntax(query: &str) -> bool {
    let today = chrono::Local::now().date_naive();
    let mut parsed = nf_search::ParsedQuery::parse(query, today);
    parsed.take_name_syntax();
    !parsed.name_terms.is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn named(name: &str, query: &str, scope: Scope, folder: &str) -> SavedSearch {
        SavedSearch {
            name: Some(name.into()),
            ..SavedSearch::new(query, scope, folder)
        }
    }

    #[test]
    fn roundtrip() {
        let list = vec![
            SavedSearch::new("ext:rs\tmain", Scope::Folder, "/Users/me/Code"),
            named("Drawings", "ext:png", Scope::Subfolders, "/Users/me/Work"),
            named("Invoices", "invoice kind:pdf", Scope::Home, ""),
        ];
        let json = serde_json::to_string(&list).unwrap();
        assert_eq!(parse(&json), list);
    }

    #[test]
    fn files_of_older_versions_load_and_stay_as_they_were() {
        let json = r#"[{"folder":"/Users/me/Code","query":"ext:rs main"}]"#;
        let list = parse(json);
        assert_eq!(
            list,
            [SavedSearch::new(
                "ext:rs main",
                Scope::Folder,
                "/Users/me/Code"
            )]
        );
        assert_eq!(list[0].title(), "“ext:rs main” in Code");
        assert_eq!(serde_json::to_string(&list).unwrap(), json);
    }

    #[test]
    fn older_versions_can_read_every_entry() {
        // They skip entries without a folder.
        let list = [named("Invoices", "invoice", Scope::Home, "")];
        let json = serde_json::to_value(&list).unwrap();
        assert_eq!(
            json[0]["folder"],
            nf_core::places::home_dir().display().to_string()
        );
    }

    #[test]
    fn broken_entries_are_skipped() {
        let json = r#"[
            {"folder": "/a", "query": "x", "name": "  "},
            {"query": "no folder"},
            {"folder": "/b", "query": "   "},
            {"folder": "/c"},
            42,
            {"folder": "/d", "query": "y", "future": true},
            {"folder": "/e", "query": "z", "scope": "everywhere"}
        ]"#;
        let list = parse(json);
        let queries: Vec<_> = list.iter().map(|s| s.query.as_str()).collect();
        assert_eq!(queries, vec!["x", "y"]);
        assert_eq!(list[0].name, None);
        assert!(parse("{broken").is_empty());
    }

    #[test]
    fn a_search_is_saved_once_per_place() {
        let mut list = SavedSearches::default();
        list.save(SavedSearch::new("q", Scope::Folder, "/a"));
        list.save(SavedSearch::new("q", Scope::Folder, "/b"));
        list.save(SavedSearch::new("q", Scope::Subfolders, "/a"));
        list.save(SavedSearch::new("q", Scope::Home, ""));
        list.save(SavedSearch::new("  ", Scope::Home, ""));
        assert_eq!(list.0.len(), 4);
        // Again: it stays where it is and gets the name.
        list.save(named("Q", "q ", Scope::Folder, "/a"));
        assert_eq!(list.0.len(), 4);
        assert_eq!(list.0[0].title(), "Q");
        // Saving without a name keeps the one it has.
        list.save(SavedSearch::new("q", Scope::Folder, "/a"));
        assert_eq!(list.0[0].title(), "Q");
    }

    #[test]
    fn rename_and_remove_mean_the_search_not_its_name() {
        let mut list = SavedSearches::default();
        let search = SavedSearch::new("ext:png", Scope::Subfolders, "/Work");
        list.save(search.clone());
        list.save(SavedSearch::new("ext:png", Scope::Folder, "/Work"));
        list.rename(&search, Some("Drawings".into()));
        assert_eq!(list.0[0].title(), "Drawings");
        assert_eq!(list.0[1].title(), "“ext:png” in Work");
        list.rename(&search, None);
        assert_eq!(list.0[0].title(), "“ext:png” in all of Work");
        list.remove(&search);
        assert_eq!(
            list.0,
            [SavedSearch::new("ext:png", Scope::Folder, "/Work")]
        );
    }

    #[test]
    fn what_was_typed_as_a_name() {
        let search = SavedSearch::new("invoice", Scope::Home, "");
        assert_eq!(own_name(" Invoices ", &search), Some("Invoices".into()));
        assert_eq!(own_name("", &search), None);
        assert_eq!(own_name("  ", &search), None);
        assert_eq!(own_name("“invoice” in Home", &search), None);
    }

    #[test]
    fn results_tabs_know_their_search() {
        for search in [
            SavedSearch::new("ext:png", Scope::Subfolders, "/Work"),
            SavedSearch::new("ext:png", Scope::Home, ""),
        ] {
            let tab = search.results().unwrap();
            assert_eq!(SavedSearch::of_results(&tab), Some(search));
        }
        let filter = SavedSearch::new("ext:png", Scope::Folder, "/Work");
        assert_eq!(filter.results(), None);
        assert_eq!(SavedSearch::of_results(&TabLocation::Recents), None);
        // Blanks around the query don't make it another search.
        let typed = SavedSearch::new(" ext:png ", Scope::Home, "");
        let tab = typed.results().unwrap();
        assert!(SavedSearch::of_results(&tab).unwrap().is_same(&typed));
    }

    #[test]
    fn the_home_folder_with_its_subfolders_is_the_whole_home_folder() {
        let home = nf_core::places::home_dir();
        // Flat view of the home folder.
        let draft = Draft {
            query: "ext:png".into(),
            folder: Some(home.clone()),
            scope: Scope::Subfolders,
        };
        assert_eq!(draft.current().scope, Scope::Home);
        assert!(draft.scopes(&home).contains(&draft.current().scope));
        assert!(draft.current().is_same(&draft.search(Scope::Home)));
    }

    #[test]
    fn places_to_choose_from() {
        use Scope::*;
        let home = Path::new("/Users/me");
        let scopes = |query: &str, folder: Option<&str>, scope| {
            Draft {
                query: query.into(),
                folder: folder.map(PathBuf::from),
                scope,
            }
            .scopes(home)
        };
        assert_eq!(
            scopes("ext:png", Some("/Users/me/Work"), Home),
            [Folder, Subfolders, Home]
        );
        assert_eq!(scopes("ext:png", None, Home), [Home]);
        assert_eq!(scopes("ext:png", Some("/Users/me"), Folder), [Folder, Home]);
        // The filter doesn't know fzf's syntax.
        assert_eq!(
            scopes("^img ext:png", Some("/Users/me/Work"), Home),
            [Subfolders, Home]
        );
        assert_eq!(
            scopes("^img", Some("/Users/me/Work"), Folder),
            [Folder, Subfolders, Home]
        );
    }
}
