//! What a Find Files search looks for (spec 40 F32).

use std::path::PathBuf;
use std::time::SystemTime;

use crate::fold::fold;
use crate::query::{NameGlob, SizeRange};

/// Which date the date filter reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DateField {
    #[default]
    Modified,
    Created,
    /// Last opened (access time).
    Opened,
}

/// A date range: `from` inclusive, `before` exclusive; either may be open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DateFilter {
    pub field: DateField,
    pub from: Option<SystemTime>,
    pub before: Option<SystemTime>,
}

impl DateFilter {
    fn contains(&self, time: SystemTime) -> bool {
        self.from.is_none_or(|from| time >= from) && self.before.is_none_or(|b| time < b)
    }
}

/// A Find Files search.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FindSpec {
    /// The folder searched.
    pub root: PathBuf,
    /// Name patterns (any may match); empty finds every name.
    pub names: Vec<NameGlob>,
    /// Names to leave out; an excluded folder is not searched.
    pub excludes: Vec<NameGlob>,
    /// Text the file must contain (case-insensitive).
    pub text: Option<String>,
    /// How many levels of subfolders to search: `Some(0)` only the folder
    /// itself, `None` all.
    pub depth: Option<usize>,
    pub date: Option<DateFilter>,
    pub size: Option<SizeRange>,
}

/// The facts the filters look at.
pub struct Candidate<'a> {
    pub name: &'a str,
    pub is_dir: bool,
    pub size: u64,
    pub modified: Option<SystemTime>,
    pub created: Option<SystemTime>,
    pub opened: Option<SystemTime>,
}

impl FindSpec {
    /// Whether an item's name is excluded (folders: not searched either).
    pub fn excludes_name(&self, name: &str) -> bool {
        let name = fold(name);
        self.excludes.iter().any(|glob| glob.matches(&name))
    }

    /// Every filter but the text (which reads the file). Folders never
    /// match a size or text filter.
    pub fn accepts(&self, item: &Candidate) -> bool {
        let name = fold(item.name);
        if !self.names.is_empty() && !self.names.iter().any(|glob| glob.matches(&name)) {
            return false;
        }
        if item.is_dir && (self.size.is_some() || self.text.is_some()) {
            return false;
        }
        if self.size.is_some_and(|range| !range.contains(item.size)) {
            return false;
        }
        if let Some(date) = &self.date {
            let time = match date.field {
                DateField::Modified => item.modified,
                DateField::Created => item.created,
                DateField::Opened => item.opened,
            };
            if !time.is_some_and(|t| date.contains(t)) {
                return false;
            }
        }
        true
    }
}

/// Patterns from a list such as `*.pdf; report*`: split at `;`, trimmed.
/// A pattern without `*` or `?` matches names containing it.
pub fn pattern_list(text: &str) -> Vec<NameGlob> {
    text.split(';')
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .filter_map(|p| {
            if p.contains(['*', '?']) {
                NameGlob::parse(p)
            } else {
                NameGlob::parse(&format!("*{p}*"))
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn file(name: &str, size: u64) -> Candidate<'_> {
        Candidate {
            name,
            is_dir: false,
            size,
            modified: Some(SystemTime::UNIX_EPOCH + Duration::from_secs(1_000)),
            created: None,
            opened: None,
        }
    }

    #[test]
    fn names_match_any_pattern_and_bare_words_are_contained() {
        let spec = FindSpec {
            names: pattern_list("*.pdf; report ;;"),
            ..Default::default()
        };
        assert_eq!(spec.names.len(), 2);
        assert!(spec.accepts(&file("Tax.PDF", 1)));
        assert!(spec.accepts(&file("old report.txt", 1)));
        assert!(!spec.accepts(&file("notes.txt", 1)));
        assert!(FindSpec::default().accepts(&file("anything", 1)));
    }

    #[test]
    fn excludes_match_names() {
        let spec = FindSpec {
            excludes: pattern_list("node_modules;*.tmp"),
            ..Default::default()
        };
        assert!(spec.excludes_name("node_modules"));
        assert!(spec.excludes_name("A.TMP"));
        assert!(!spec.excludes_name("main.rs"));
    }

    #[test]
    fn size_and_text_filters_skip_folders() {
        let folder = Candidate {
            is_dir: true,
            ..file("Projects", 0)
        };
        let sized = FindSpec {
            size: Some(SizeRange {
                min: Some(10),
                max: Some(20),
            }),
            ..Default::default()
        };
        assert!(sized.accepts(&file("a", 15)));
        assert!(!sized.accepts(&file("a", 25)));
        assert!(!sized.accepts(&folder));
        let text = FindSpec {
            text: Some("x".into()),
            ..Default::default()
        };
        assert!(!text.accepts(&folder));
        assert!(FindSpec::default().accepts(&folder));
    }

    #[test]
    fn dates_use_the_chosen_field() {
        let at = |secs| Some(SystemTime::UNIX_EPOCH + Duration::from_secs(secs));
        let spec = |field| FindSpec {
            date: Some(DateFilter {
                field,
                from: at(500),
                before: at(1_500),
            }),
            ..Default::default()
        };
        let mut item = file("a", 1);
        item.created = at(2_000);
        assert!(spec(DateField::Modified).accepts(&item));
        assert!(!spec(DateField::Created).accepts(&item));
        // Unknown dates never match.
        assert!(!spec(DateField::Opened).accepts(&item));
        item.modified = at(1_500);
        assert!(!spec(DateField::Modified).accepts(&item));
    }
}
