//! What a Find Files search looks for (spec 40 F32).

use std::path::PathBuf;
use std::time::SystemTime;

use nf_core::media::MediaMeta;
use serde::{Deserialize, Serialize};

use crate::fold::fold;
use crate::query::{Facts, MediaMatcher, MediaQuery, NameGlob, QueryMatcher, SizeRange};

/// Which date the date filter reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DateField {
    #[default]
    Modified,
    Created,
    /// Last opened (access time).
    Opened,
    /// When a photo or video was taken (the Date Taken column, read with
    /// the metadata).
    Taken,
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
    /// Texts the file must contain, all of them (case-insensitive).
    pub texts: Vec<String>,
    /// How many levels of subfolders to search: `Some(0)` only the folder
    /// itself, `None` all.
    pub depth: Option<usize>,
    pub date: Option<DateFilter>,
    pub size: Option<SizeRange>,
    /// Dimensions, duration and pages (`width`, `height`, `duration`,
    /// `pages`; its `taken` dates stay unset: Taken is a [`DateField`]).
    pub media: MediaQuery,
    /// Operators typed next to the name patterns (`kind:`, `date:`, …, spec
    /// 31 §3), on top of everything else. `content:` is one of the `texts`.
    pub query: Option<QueryMatcher>,
    /// Read cloud-only files (placeholders whose contents are in the
    /// cloud) for the contained text, which downloads them. Off: they are
    /// counted ([`super::FindJob::cloud_skipped`]) and not hits.
    pub read_cloud: bool,
    /// Search hidden items (names starting with `.`, `chflags hidden`).
    pub include_hidden: bool,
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
    /// Whether a file's metadata (Date Taken, dimensions, duration,
    /// pages) must be read to test it.
    pub fn needs_media(&self) -> bool {
        self.date.is_some_and(|d| d.field == DateField::Taken) || !self.media.is_empty()
    }

    /// Whether the operators typed keep the item, but for the metadata
    /// operators ([`QueryMatcher::matches_media`]). `tags` are read only
    /// when an operator asks for them.
    pub fn query_accepts(
        &self,
        item: &Facts,
        tags: impl FnOnce() -> Vec<nf_core::tags::Tag>,
    ) -> bool {
        let Some(query) = &self.query else {
            return true;
        };
        if !query.matches_name(item) || !query.matches_stat(item) || !query.matches_folders(item) {
            return false;
        }
        !query.needs_tags()
            || query.matches_tags(&Facts {
                tags: &tags(),
                ..*item
            })
    }

    /// Whether an operator needs a file's metadata.
    pub fn query_needs_media(&self) -> bool {
        self.query.as_ref().is_some_and(QueryMatcher::needs_media)
    }

    /// The metadata criteria, ready to test files.
    pub fn media_matcher(&self) -> MediaMatcher {
        self.media.matcher(|_| None)
    }

    /// The metadata criteria for a file whose metadata was read (`None`:
    /// it has none). Folders never get here.
    pub fn accepts_media(&self, matcher: &MediaMatcher, media: Option<&MediaMeta>) -> bool {
        if let Some(date) = self.date.filter(|d| d.field == DateField::Taken) {
            if !media
                .and_then(|m| m.taken)
                .is_some_and(|t| date.contains(t))
            {
                return false;
            }
        }
        matcher.matches(media)
    }

    /// Whether an item's name is excluded (folders: not searched either).
    pub fn excludes_name(&self, name: &str) -> bool {
        let name = fold(name);
        self.excludes.iter().any(|glob| glob.matches(&name))
    }

    /// Every filter but the text and the metadata (which read the file).
    /// Folders never match a size, text or metadata filter.
    pub fn accepts(&self, item: &Candidate) -> bool {
        let name = fold(item.name);
        if !self.names.is_empty() && !self.names.iter().any(|glob| glob.matches(&name)) {
            return false;
        }
        if item.is_dir && (self.size.is_some() || !self.texts.is_empty() || self.needs_media()) {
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
                // Read with the metadata (`accepts_media`).
                DateField::Taken => return true,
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
            texts: vec!["x".into()],
            ..Default::default()
        };
        assert!(!text.accepts(&folder));
        assert!(FindSpec::default().accepts(&folder));
    }

    #[test]
    fn taken_and_metadata_are_tested_after_reading() {
        let at = |secs| Some(SystemTime::UNIX_EPOCH + Duration::from_secs(secs));
        let mut spec = FindSpec {
            date: Some(DateFilter {
                field: DateField::Taken,
                from: at(500),
                before: at(1_500),
            }),
            ..Default::default()
        };
        assert!(spec.needs_media());
        // The file system's dates don't decide Taken.
        assert!(spec.accepts(&file("a.jpg", 1)));
        let folder = Candidate {
            is_dir: true,
            ..file("Photos", 0)
        };
        assert!(!spec.accepts(&folder));
        let photo = |taken, width| MediaMeta {
            taken,
            width: Some(width),
            height: Some(100),
            ..Default::default()
        };
        let matcher = spec.media_matcher();
        assert!(spec.accepts_media(&matcher, Some(&photo(at(1_000), 4000))));
        assert!(!spec.accepts_media(&matcher, Some(&photo(at(2_000), 4000))));
        assert!(!spec.accepts_media(&matcher, Some(&photo(None, 4000))));
        assert!(!spec.accepts_media(&matcher, None));

        spec.date = None;
        spec.media.width = Some(crate::query::IntRange {
            min: Some(3000),
            max: None,
        });
        assert!(spec.needs_media());
        let matcher = spec.media_matcher();
        assert!(spec.accepts_media(&matcher, Some(&photo(None, 4000))));
        assert!(!spec.accepts_media(&matcher, Some(&photo(None, 800))));
        assert!(!FindSpec::default().needs_media());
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
