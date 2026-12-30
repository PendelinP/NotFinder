//! The query operator language shared by the in-place filter and the
//! palette (docs/specs/31-filter-and-query-operators.md §3).
//!
//! [`ParsedQuery::parse`] tokenises a query into free text and operators;
//! [`ParsedQuery::matcher`] resolves dates in a time zone and gives a
//! [`QueryMatcher`] that tests items. `content:` needs Spotlight and is
//! answered by the caller.

mod exclude;
mod glob;
mod kind;
pub mod media;
mod scope;
pub mod syntax;
mod tag;
mod values;

use std::path::Path;
use std::time::SystemTime;

use chrono::{NaiveDate, TimeZone};
use nf_core::tags::{ColorNames, Tag};

pub use exclude::Excluded;
pub use glob::NameGlob;
pub use kind::KindClass;
pub use media::{IntRange, MediaMatcher, MediaQuery};
pub use scope::{FoldedPath, FolderScope};
pub use syntax::NameTerm;
pub use tag::TagPattern;
pub use values::{parse_date, parse_size, DateSetting, SizeRange};

use crate::fold::fold;

/// A query split into free text and operators.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ParsedQuery {
    /// Plain-text tokens joined with single spaces.
    pub free_text: String,
    /// `kind:` classes (OR).
    pub kinds: Vec<KindClass>,
    /// `ext:` extensions, lowercase without dots (OR).
    pub exts: Vec<String>,
    /// The last valid `size:`.
    pub size: Option<SizeRange>,
    /// Inclusive lower date bound (midnight, local).
    pub date_from: Option<NaiveDate>,
    /// Exclusive upper date bound (midnight, local).
    pub date_before: Option<NaiveDate>,
    /// The last `content:` value, as typed.
    pub content: Option<String>,
    /// `taken:`, `duration:`, `pages:`, `width:`, `height:` (spec 40 F30).
    pub media: MediaQuery,
    /// fzf-style terms taken out of the free text by
    /// [`ParsedQuery::take_name_syntax`] (all must pass).
    pub name_terms: Vec<NameTerm>,
    /// `in:` folders (OR).
    pub folders: Vec<FolderScope>,
    /// `name:` patterns (all must match).
    pub names: Vec<NameGlob>,
    /// `tag:` names (all must be on the item).
    pub tags: Vec<TagPattern>,
    /// `!kind:`, `!ext:`, `!in:`, `!name:`, `!tag:`.
    pub excluded: Excluded,
}

impl ParsedQuery {
    /// Tokenise `query`; relative dates count from `today`.
    pub fn parse(query: &str, today: NaiveDate) -> Self {
        let mut parsed = ParsedQuery::default();
        let mut text: Vec<&str> = Vec::new();
        for token in syntax::tokens(query) {
            if !parsed.apply_operator(token, today) {
                text.push(token);
            }
        }
        parsed.free_text = text.join(" ");
        parsed
    }

    /// Try `token` as an operator; `false` keeps it as plain text.
    fn apply_operator(&mut self, token: &str, today: NaiveDate) -> bool {
        let (negated, token) = match token.strip_prefix('!') {
            Some(rest) => (true, rest),
            None => (false, token),
        };
        let Some((key, value)) = token.split_once(':') else {
            return false;
        };
        if value.is_empty() {
            return false;
        }
        if negated {
            return self.excluded.apply(key, value);
        }
        match key.to_ascii_lowercase().as_str() {
            "kind" | "type" => match KindClass::parse(value) {
                Some(class) => {
                    if !self.kinds.contains(&class) {
                        self.kinds.push(class);
                    }
                    true
                }
                None => false,
            },
            "ext" | "extension" => match parse_ext(value) {
                Some(ext) => {
                    if !self.exts.contains(&ext) {
                        self.exts.push(ext);
                    }
                    true
                }
                None => false,
            },
            "size" => match parse_size(value) {
                Some(range) => {
                    self.size = Some(range);
                    true
                }
                None => false,
            },
            "date" | "modified" | "mtime" => match parse_date(value, today) {
                Some(DateSetting::Lower(d)) => {
                    self.date_from = Some(d);
                    true
                }
                Some(DateSetting::Upper(d)) => {
                    self.date_before = Some(d);
                    true
                }
                Some(DateSetting::Both(from, before)) => {
                    self.date_from = Some(from);
                    self.date_before = Some(before);
                    true
                }
                None => false,
            },
            "in" => match FolderScope::parse(value, &nf_core::places::home_dir()) {
                Some(scope) => {
                    if !self.folders.contains(&scope) {
                        self.folders.push(scope);
                    }
                    true
                }
                None => false,
            },
            "name" => match NameGlob::parse(value) {
                Some(glob) => {
                    self.names.push(glob);
                    true
                }
                None => false,
            },
            "tag" | "tags" => match TagPattern::parse(value, ColorNames::of_this_mac()) {
                Some(pattern) => {
                    self.tags.push(pattern);
                    true
                }
                None => false,
            },
            "content" | "text" | "contains" => {
                self.content = Some(value.to_string());
                true
            }
            other => self.media.apply(other, value, today),
        }
    }

    /// Move the free text's fzf-style terms (`'exact`, `^prefix`, `suffix$`,
    /// `!exclude`, `"a phrase"`) into [`ParsedQuery::name_terms`], matched
    /// against names; plain words stay free text. The palette's operator
    /// search does this (spec 30 §4.5); the in-place filter doesn't.
    pub fn take_name_syntax(&mut self) {
        let mut plain = Vec::new();
        for token in syntax::tokens(&self.free_text) {
            match NameTerm::parse(token) {
                Some(term) => self.name_terms.push(term),
                None => plain.push(token),
            }
        }
        let plain = plain.join(" ");
        self.free_text = plain;
    }

    /// True when any valid operator is present.
    pub fn has_operator(&self) -> bool {
        !self.kinds.is_empty()
            || !self.exts.is_empty()
            || self.size.is_some()
            || self.date_from.is_some()
            || self.date_before.is_some()
            || self.content.is_some()
            || !self.media.is_empty()
            || !self.folders.is_empty()
            || !self.names.is_empty()
            || !self.tags.is_empty()
            || !self.excluded.is_empty()
    }

    /// True when the query has operators other than `content:` that need
    /// metadata (size, date, or the metadata operators).
    pub fn needs_metadata(&self) -> bool {
        self.size.is_some()
            || self.date_from.is_some()
            || self.date_before.is_some()
            || self.needs_media()
    }

    /// True when the query has metadata operators (`duration:`, …), whose
    /// values the caller reads into `Facts::media`.
    pub fn needs_media(&self) -> bool {
        !self.media.is_empty()
    }

    /// The `content:` term to send to Spotlight: quotes removed, trimmed;
    /// `None` when absent or empty.
    pub fn content_term(&self) -> Option<String> {
        let term: String = self.content.as_deref()?.replace('"', "");
        let term = term.trim();
        (!term.is_empty()).then(|| term.to_string())
    }

    /// The Spotlight query for what the file index doesn't know:
    /// `content:` and `tag:`. `None` without them.
    pub fn spotlight_query(&self) -> Option<String> {
        let content = self.content_term();
        let conditions: Vec<String> = content
            .map(|term| crate::spotlight::content_query(&term))
            .into_iter()
            .chain(self.tags.iter().map(TagPattern::spotlight_condition))
            .collect();
        (!conditions.is_empty()).then(|| conditions.join(" && "))
    }

    /// The Spotlight query for the items `!tag:` may drop.
    pub fn excluded_tags_query(&self) -> Option<String> {
        let tags = self.excluded.tags.iter();
        let conditions: Vec<String> = tags.map(TagPattern::spotlight_condition).collect();
        (!conditions.is_empty()).then(|| conditions.join(" || "))
    }

    /// Resolve date bounds as local midnights in `tz`.
    pub fn matcher<Tz: TimeZone>(&self, tz: &Tz) -> QueryMatcher {
        let midnight = |date: NaiveDate| -> Option<SystemTime> {
            let local = date.and_hms_opt(0, 0, 0)?;
            tz.from_local_datetime(&local)
                .earliest()
                .map(SystemTime::from)
        };
        QueryMatcher {
            free_text: fold(&self.free_text),
            kinds: self.kinds.clone(),
            exts: self.exts.clone(),
            size: self.size,
            from: self.date_from.and_then(midnight),
            before: self.date_before.and_then(midnight),
            has_dates: self.date_from.is_some() || self.date_before.is_some(),
            media: self.media.matcher(midnight),
            name_terms: self.name_terms.clone(),
            folders: self.folders.clone(),
            names: self.names.clone(),
            tags: self.tags.clone(),
            excluded: self.excluded.clone(),
        }
    }
}

/// An `ext:` value: lowercase, leading dots stripped; `None` when empty.
fn parse_ext(value: &str) -> Option<String> {
    let ext = value.trim_start_matches('.').to_lowercase();
    (!ext.is_empty()).then_some(ext)
}

/// What a matcher needs to know about an item.
#[derive(Clone, Copy, Debug)]
pub struct Facts<'a> {
    /// The item's name (a relative path in flat view: only the part after
    /// the last `/` counts as the name).
    pub name: &'a str,
    pub is_dir: bool,
    /// A folder that behaves like a file (`.app`, `.rtfd`, …).
    pub is_package: bool,
    pub size: Option<u64>,
    pub modified: Option<SystemTime>,
    /// The metadata columns' values, when read (only needed for the
    /// metadata operators).
    pub media: Option<&'a nf_core::media::MediaMeta>,
    /// The item's full path, when known (needed for `in:`).
    pub path: Option<&'a Path>,
    /// The item's Finder tags (needed for `tag:`; only the names count).
    pub tags: &'a [Tag],
}

impl Facts<'_> {
    fn basename(&self) -> &str {
        self.name.rsplit('/').next().unwrap_or(self.name)
    }

    fn is_folder(&self) -> bool {
        self.is_dir && !self.is_package
    }

    fn extension(&self) -> Option<String> {
        nf_core::entry::extension_of(self.basename())
    }
}

/// A parsed query with resolved dates, ready to test items.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct QueryMatcher {
    /// Folded free text ("" for none).
    pub free_text: String,
    kinds: Vec<KindClass>,
    exts: Vec<String>,
    size: Option<SizeRange>,
    from: Option<SystemTime>,
    before: Option<SystemTime>,
    has_dates: bool,
    media: MediaMatcher,
    name_terms: Vec<NameTerm>,
    folders: Vec<FolderScope>,
    names: Vec<NameGlob>,
    tags: Vec<TagPattern>,
    excluded: Excluded,
}

impl QueryMatcher {
    pub fn has_free_text(&self) -> bool {
        !self.free_text.is_empty()
    }

    /// Whether items need their full path (`Facts::path`) to be tested.
    pub fn needs_path(&self) -> bool {
        !self.folders.is_empty() || !self.excluded.folders.is_empty()
    }

    /// Whether items need their metadata read (`Facts::media`) to be
    /// tested.
    pub fn needs_media(&self) -> bool {
        self.media.is_active()
    }

    /// Whether items need their Finder tags (`Facts::tags`) to be tested.
    pub fn needs_tags(&self) -> bool {
        !self.tags.is_empty() || !self.excluded.tags.is_empty()
    }

    /// Whether `!in:` drops the folder at `path`, and so all that is in it.
    pub fn excludes_folder(&self, path: &Path) -> bool {
        let folders = &self.excluded.folders;
        !folders.is_empty()
            && FoldedPath::new(path).is_some_and(|path| folders.iter().any(|f| f.covers(&path)))
    }

    /// Cheap predicates (no disk I/O): `kind:`, `ext:`, `name:`, name
    /// terms, `tag:`, `in:` and the exclusions. Without a path, `in:`
    /// never matches and `!in:` rules nothing out.
    pub fn matches_cheap(&self, facts: &Facts) -> bool {
        self.matches_name(facts) && self.matches_tags(facts) && self.matches_folders(facts)
    }

    /// `tag:` (the item has all of them) and `!tag:` (it has none).
    pub fn matches_tags(&self, facts: &Facts) -> bool {
        self.tags.iter().all(|tag| tag.matches(facts.tags))
            && !self.excluded.tags.iter().any(|tag| tag.matches(facts.tags))
    }

    /// The cheap predicates that need only the name: `kind:`, `ext:`,
    /// `name:`, name terms and every exclusion but `!in:` and `!tag:`.
    pub fn matches_name(&self, facts: &Facts) -> bool {
        if !self.name_terms.is_empty() || !self.names.is_empty() || !self.excluded.is_empty() {
            let name = fold(facts.basename());
            if !self.name_terms.iter().all(|term| term.accepts(&name))
                || !self.names.iter().all(|glob| glob.matches(&name))
                || self.excluded.drops(facts, &name)
            {
                return false;
            }
        }
        if self.kinds.is_empty() && self.exts.is_empty() {
            return true;
        }
        let ext = facts.extension();
        let kind_ok = self.kinds.is_empty()
            || self
                .kinds
                .iter()
                .any(|k| k.matches(facts.is_folder(), ext.as_deref()));
        let ext_ok = self.exts.is_empty() || ext.as_ref().is_some_and(|e| self.exts.contains(e));
        kind_ok && ext_ok
    }

    /// `in:` and `!in:`: where the item lies (`Facts::path`). Without a
    /// path, `in:` never matches and `!in:` rules nothing out.
    pub fn matches_folders(&self, facts: &Facts) -> bool {
        if !self.needs_path() {
            return true;
        }
        let Some(path) = facts.path.and_then(FoldedPath::new) else {
            return self.folders.is_empty();
        };
        (self.folders.is_empty() || self.folders.iter().any(|scope| scope.holds(&path)))
            && !self
                .excluded
                .folders
                .iter()
                .any(|scope| scope.covers(&path))
    }

    /// `size:`, `date:` and the metadata operators. Items with unknown
    /// values never match.
    pub fn matches_meta(&self, facts: &Facts) -> bool {
        self.matches_stat(facts) && self.matches_media(facts)
    }

    /// The metadata operators (`Facts::media`).
    pub fn matches_media(&self, facts: &Facts) -> bool {
        self.media.matches(facts.media)
    }

    /// `size:` and `date:`. Folders never match `size:`; items with unknown
    /// values never match.
    pub fn matches_stat(&self, facts: &Facts) -> bool {
        if let Some(range) = &self.size {
            if facts.is_folder() || !facts.size.is_some_and(|s| range.contains(s)) {
                return false;
            }
        }
        if self.has_dates {
            let Some(modified) = facts.modified else {
                return false;
            };
            if self.from.is_some_and(|from| modified < from)
                || self.before.is_some_and(|before| modified >= before)
            {
                return false;
            }
        }
        true
    }

    /// The free-text name score (spec 31 §2) of the item's name; `Some(0)`
    /// without free text, `None` when excluded.
    pub fn name_score(&self, facts: &Facts) -> Option<i64> {
        if self.free_text.is_empty() {
            return Some(0);
        }
        crate::text_score::name_score(&fold(facts.basename()), &self.free_text)
    }

    /// Every predicate except `content:`; returns the name score.
    pub fn score(&self, facts: &Facts) -> Option<i64> {
        if !self.matches_cheap(facts) || !self.matches_meta(facts) {
            return None;
        }
        self.name_score(facts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Local, Utc};
    use std::time::Duration;

    fn today() -> NaiveDate {
        Local::now().date_naive()
    }

    struct Item {
        name: &'static str,
        is_dir: bool,
        size: Option<u64>,
        modified: Option<SystemTime>,
    }

    fn items() -> Vec<Item> {
        let now = Some(SystemTime::now());
        let file = |name, size| Item {
            name,
            is_dir: false,
            size: Some(size),
            modified: now,
        };
        vec![
            file("report.pdf", 2_000_000),
            file("photo.png", 500_000),
            file("notes.txt", 1_000),
            Item {
                name: "Projects",
                is_dir: true,
                size: None,
                modified: now,
            },
            file("archive.zip", 50_000_000),
        ]
    }

    /// Names of the synthetic items that match `query` (content aside).
    fn run(query: &str) -> (String, Vec<&'static str>) {
        let parsed = ParsedQuery::parse(query, today());
        let matcher = parsed.matcher(&Local);
        let names = items()
            .iter()
            .filter(|item| {
                let facts = Facts {
                    name: item.name,
                    is_dir: item.is_dir,
                    is_package: false,
                    size: item.size,
                    modified: item.modified,
                    media: None,
                    path: None,
                    tags: &[],
                };
                matcher.score(&facts).is_some()
            })
            .map(|item| item.name)
            .collect();
        (parsed.free_text, names)
    }

    #[test]
    fn acceptance_examples() {
        assert_eq!(run("kind:pdf"), ("".into(), vec!["report.pdf"]));
        assert_eq!(
            run("kind:image kind:pdf"),
            ("".into(), vec!["report.pdf", "photo.png"])
        );
        assert_eq!(run("kind:folder"), ("".into(), vec!["Projects"]));
        assert_eq!(run("ext:.TXT"), ("".into(), vec!["notes.txt"]));
        assert_eq!(
            run("size:>1mb"),
            ("".into(), vec!["report.pdf", "archive.zip"])
        );
        assert_eq!(run("size:<1k"), ("".into(), vec!["notes.txt"]));
        assert_eq!(
            run("size:100k..3mb"),
            ("".into(), vec!["report.pdf", "photo.png"])
        );
        assert_eq!(run("date:today kind:doc"), ("".into(), vec!["notes.txt"]));
        assert_eq!(
            run("report kind:pdf"),
            ("report".into(), vec!["report.pdf"])
        );
    }

    #[test]
    fn invalid_operators_stay_text() {
        assert_eq!(run("size:big").0, "size:big");
        assert_eq!(run("kind:spaceship notes").0, "kind:spaceship notes");
        assert_eq!(run("TODO:").0, "TODO:");
        assert_eq!(run("date:2024-05-01").0, "date:2024-05-01");
        assert_eq!(run("re:invent").0, "re:invent");
        assert!(!ParsedQuery::parse("re:invent", today()).has_operator());
    }

    #[test]
    fn name_syntax_is_taken_from_the_free_text() {
        let mut parsed = ParsedQuery::parse(r#"^img !draft "final cut" holiday ext:jpg"#, today());
        parsed.take_name_syntax();
        assert_eq!(parsed.free_text, "holiday");
        assert_eq!(parsed.name_terms.len(), 3);
        let matcher = parsed.matcher(&Local);
        let facts = |name| Facts {
            name,
            is_dir: false,
            is_package: false,
            size: None,
            modified: None,
            media: None,
            path: None,
            tags: &[],
        };
        assert!(matcher.score(&facts("IMG holiday final cut.jpg")).is_some());
        assert!(matcher
            .score(&facts("IMG holiday final cut draft.jpg"))
            .is_none());
        assert!(matcher.score(&facts("holiday img final cut.jpg")).is_none());
        assert!(matcher.score(&facts("IMG holiday final.jpg")).is_none());
    }

    #[test]
    fn the_filter_keeps_name_syntax_as_text() {
        let parsed = ParsedQuery::parse("^img notes$", today());
        assert_eq!(parsed.free_text, "^img notes$");
        assert!(parsed.name_terms.is_empty());
    }

    #[test]
    fn in_limits_to_folders() {
        let parsed = ParsedQuery::parse("in:/Users/me/Work in:Archive report", today());
        assert!(parsed.has_operator());
        assert_eq!(parsed.folders.len(), 2);
        let matcher = parsed.matcher(&Local);
        assert!(matcher.needs_path());
        let at = |path: &'static str| Facts {
            name: Path::new(path).file_name().unwrap().to_str().unwrap(),
            is_dir: false,
            is_package: false,
            size: None,
            modified: None,
            media: None,
            path: Some(Path::new(path)),
            tags: &[],
        };
        assert!(matcher.score(&at("/Users/me/Work/x/report.pdf")).is_some());
        assert!(matcher
            .score(&at("/Volumes/B/Archive/report.pdf"))
            .is_some());
        assert!(matcher.score(&at("/Users/me/Desktop/report.pdf")).is_none());
        let pathless = Facts {
            path: None,
            ..at("/Users/me/Work/report.pdf")
        };
        assert!(matcher.score(&pathless).is_none());
        assert_eq!(ParsedQuery::parse("in:\"\"", today()).free_text, "in:\"\"");
    }

    #[test]
    fn name_patterns_all_match() {
        assert_eq!(run("name:*.pdf name:r*"), ("".into(), vec!["report.pdf"]));
        assert_eq!(run("name:????s.*"), ("".into(), vec!["notes.txt"]));
        assert_eq!(run("name:\"\"").0, "name:\"\"");
    }

    #[test]
    fn exclusions_drop_what_matches() {
        assert_eq!(
            run("!kind:folder !ext:zip"),
            ("".into(), vec!["report.pdf", "photo.png", "notes.txt"])
        );
        assert_eq!(run("!name:*o*"), ("".into(), vec!["archive.zip"]));
        assert_eq!(run("kind:image !ext:png"), ("".into(), vec![]));
        assert!(ParsedQuery::parse("!ext:zip", today()).has_operator());
        // Unknown keys and invalid values stay text.
        assert_eq!(run("!size:>1mb").0, "!size:>1mb");
        assert_eq!(run("!kind:spaceship").0, "!kind:spaceship");
    }

    #[test]
    fn excluded_folders_need_a_path() {
        let parsed = ParsedQuery::parse("!in:node_modules", today());
        let matcher = parsed.matcher(&Local);
        assert!(matcher.needs_path());
        let at = |path: &'static str| Facts {
            name: Path::new(path).file_name().unwrap().to_str().unwrap(),
            is_dir: false,
            is_package: false,
            size: None,
            modified: None,
            media: None,
            path: Some(Path::new(path)),
            tags: &[],
        };
        assert!(matcher.score(&at("/p/node_modules/x/index.js")).is_none());
        // The excluded folder itself goes too.
        assert!(matcher.score(&at("/p/node_modules")).is_none());
        assert!(matcher.score(&at("/p/src/index.js")).is_some());
        // Without a path nothing can be ruled out.
        let pathless = Facts {
            path: None,
            ..at("/p/node_modules/index.js")
        };
        assert!(matcher.score(&pathless).is_some());
    }

    #[test]
    fn content_is_an_operator() {
        let parsed = ParsedQuery::parse("content:invoice  report", today());
        assert_eq!(parsed.content.as_deref(), Some("invoice"));
        assert_eq!(parsed.free_text, "report");
        assert!(parsed.has_operator());
        let parsed = ParsedQuery::parse("text:\"a\" CONTAINS:Invoice", today());
        assert_eq!(parsed.content_term().as_deref(), Some("Invoice"));
        let parsed = ParsedQuery::parse("content:\"\"", today());
        assert_eq!(parsed.content_term(), None);
    }

    #[test]
    fn keys_are_case_insensitive_and_last_size_wins() {
        let parsed = ParsedQuery::parse("KIND:PDF Size:>1k size:<5k", today());
        assert_eq!(parsed.kinds, vec![KindClass::Pdf]);
        assert_eq!(parsed.size.unwrap().max, Some(5 * 1024));
        assert_eq!(parsed.size.unwrap().min, None);
    }

    #[test]
    fn date_bounds_combine() {
        let parsed = ParsedQuery::parse("date:>2024-01-01 date:<2024-02-01", today());
        let matcher = parsed.matcher(&Utc);
        let at = |y, m, d| {
            SystemTime::from(
                Utc.from_utc_datetime(
                    &NaiveDate::from_ymd_opt(y, m, d)
                        .unwrap()
                        .and_hms_opt(12, 0, 0)
                        .unwrap(),
                ),
            )
        };
        let facts = |modified| Facts {
            name: "a.txt",
            is_dir: false,
            is_package: false,
            size: Some(1),
            modified,
            media: None,
            path: None,
            tags: &[],
        };
        assert!(matcher.matches_meta(&facts(Some(at(2024, 1, 15)))));
        assert!(matcher.matches_meta(&facts(Some(at(2024, 1, 1)))));
        assert!(!matcher.matches_meta(&facts(Some(at(2024, 2, 1)))));
        assert!(!matcher.matches_meta(&facts(Some(at(2023, 12, 31)))));
        assert!(!matcher.matches_meta(&facts(None)));
    }

    #[test]
    fn yesterday_excludes_today() {
        let parsed = ParsedQuery::parse("date:yesterday", today());
        let matcher = parsed.matcher(&Local);
        let facts = |modified| Facts {
            name: "a.txt",
            is_dir: false,
            is_package: false,
            size: Some(1),
            modified: Some(modified),
            media: None,
            path: None,
            tags: &[],
        };
        assert!(!matcher.matches_meta(&facts(SystemTime::now())));
        let start_of_today = Local
            .from_local_datetime(&today().and_hms_opt(0, 0, 0).unwrap())
            .earliest()
            .unwrap();
        let yesterday_noon = SystemTime::from(start_of_today) - Duration::from_secs(12 * 3600);
        assert!(matcher.matches_meta(&facts(yesterday_noon)));
    }

    #[test]
    fn packages_are_files_and_apps_match_app() {
        let parsed = ParsedQuery::parse("kind:app", today());
        let matcher = parsed.matcher(&Local);
        let app = Facts {
            name: "Safari.app",
            is_dir: true,
            is_package: true,
            size: None,
            modified: None,
            media: None,
            path: None,
            tags: &[],
        };
        assert!(matcher.matches_cheap(&app));
        let parsed = ParsedQuery::parse("kind:folder", today());
        assert!(!parsed.matcher(&Local).matches_cheap(&app));
        let parsed = ParsedQuery::parse("ext:app", today());
        assert!(parsed.matcher(&Local).matches_cheap(&app));
    }

    #[test]
    fn flat_names_use_the_basename() {
        let parsed = ParsedQuery::parse("ext:txt notes", today());
        let matcher = parsed.matcher(&Local);
        let facts = Facts {
            name: "sub.d/notes.txt",
            is_dir: false,
            is_package: false,
            size: Some(1),
            modified: None,
            media: None,
            path: None,
            tags: &[],
        };
        assert!(matcher.score(&facts).is_some());
    }
}
