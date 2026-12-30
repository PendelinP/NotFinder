//! Sorting and filtering a listing into the order shown on screen
//! (docs/specs/12-listing-views.md, "Sorting").

use std::cmp::Ordering;

use nf_i18n::tr;
use serde::{Deserialize, Serialize};

use crate::entry::Entry;
use crate::natural::natural_cmp;
use crate::tags::{same_name, Tag};

/// What a listing is sorted by. Add a variant here and a comparison arm in
/// [`compare_key`] to support a new key.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SortKey {
    /// Folders first, then files, each by name ascending. Has no direction.
    #[default]
    None,
    /// Natural name order, folders and files mixed.
    Name,
    /// By the Kind label, folders and files mixed.
    Kind,
    DateModified,
    DateCreated,
    /// When the item came into its folder (spec 40 F30).
    DateAdded,
    Size,
    /// Keep the order the entries came in (a search's ranking, spec 40
    /// F19). Not offered in menus.
    Relevance,
    /// By the containing folder's path, natural order (the "Found in"
    /// column of search results, spec 40 F19).
    FoundIn,
    /// When the file was last opened (Recents, spec 40 F27). Offered only
    /// where that date is known.
    DateLastOpened,
    /// The metadata columns (spec 40 F30), offered while their column is
    /// shown. The values come from `Entry::media`.
    DateTaken,
    /// By pixel count.
    Dimensions,
    Duration,
    Pages,
    /// By the tags' names, items without tags last (spec 40 F38). Offered
    /// while the Tags column is shown.
    Tags,
}

impl SortKey {
    pub const ALL: [SortKey; 7] = [
        SortKey::None,
        SortKey::Name,
        SortKey::Kind,
        SortKey::DateModified,
        SortKey::DateCreated,
        SortKey::DateAdded,
        SortKey::Size,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SortKey::None => tr("None"),
            SortKey::Name => tr("Name"),
            SortKey::Kind => tr("Kind"),
            SortKey::DateModified => tr("Date Modified"),
            SortKey::DateCreated => tr("Date Created"),
            SortKey::DateAdded => tr("Date Added"),
            SortKey::Size => tr("Size"),
            SortKey::Relevance => tr("Relevance"),
            SortKey::FoundIn => tr("Found in"),
            SortKey::DateLastOpened => tr("Date Last Opened"),
            SortKey::DateTaken => tr("Date Taken"),
            SortKey::Dimensions => tr("Dimensions"),
            SortKey::Duration => tr("Duration"),
            SortKey::Pages => tr("Pages"),
            SortKey::Tags => tr("Tags"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SortDirection {
    #[default]
    Ascending,
    Descending,
}

impl SortDirection {
    pub fn reversed(self) -> Self {
        match self {
            SortDirection::Ascending => SortDirection::Descending,
            SortDirection::Descending => SortDirection::Ascending,
        }
    }

    /// ▲ or ▼ for column headers and menus.
    pub fn arrow(self) -> &'static str {
        match self {
            SortDirection::Ascending => "▲",
            SortDirection::Descending => "▼",
        }
    }
}

/// A tab's sort order. Persisted with the session.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default)]
pub struct SortSpec {
    pub key: SortKey,
    pub direction: SortDirection,
}

impl SortSpec {
    /// The spec after clicking a column header (or choosing a key in the
    /// Sort By menu): the current key flips its direction, another key starts
    /// ascending. `None` has no direction.
    pub fn clicked(self, key: SortKey) -> Self {
        if key == SortKey::None {
            SortSpec::default()
        } else if self.key == key {
            SortSpec {
                key,
                direction: self.direction.reversed(),
            }
        } else {
            SortSpec {
                key,
                direction: SortDirection::Ascending,
            }
        }
    }
}

/// Compare two entries. `folders_first` keeps folders above files for every
/// key (the "None" key always does).
pub fn compare(a: &Entry, b: &Entry, spec: &SortSpec, folders_first: bool) -> Ordering {
    if spec.key == SortKey::Relevance {
        return Ordering::Equal;
    }
    if folders_first || spec.key == SortKey::None {
        let group = b.is_navigable_dir().cmp(&a.is_navigable_dir());
        if group != Ordering::Equal {
            return group;
        }
    }
    // Sorting by tags is for finding the tagged items: those without stay
    // below them in both directions.
    if spec.key == SortKey::Tags {
        let group = a.tags.is_empty().cmp(&b.tags.is_empty());
        if group != Ordering::Equal {
            return group;
        }
    }
    let primary = compare_key(a, b, spec.key);
    let primary = match spec.direction {
        SortDirection::Descending if spec.key != SortKey::None => primary.reverse(),
        _ => primary,
    };
    // Ties are always broken by name A→Z, even when descending, then by
    // path (search results can hold several items of the same name).
    primary
        .then_with(|| natural_cmp(&a.name, &b.name))
        .then_with(|| a.path.cmp(&b.path))
}

fn compare_key(a: &Entry, b: &Entry, key: SortKey) -> Ordering {
    match key {
        SortKey::None | SortKey::Name => natural_cmp(&a.name, &b.name),
        SortKey::Kind => natural_cmp(&a.kind, &b.kind),
        // Items without a value sort first when ascending.
        SortKey::DateModified => a.modified.cmp(&b.modified),
        SortKey::DateCreated => a.created.cmp(&b.created),
        SortKey::DateAdded => a.added.cmp(&b.added),
        SortKey::DateLastOpened => a.last_opened.cmp(&b.last_opened),
        SortKey::Size => a.size.cmp(&b.size),
        SortKey::Relevance => Ordering::Equal,
        SortKey::FoundIn => natural_cmp(
            &a.path.parent().unwrap_or(&a.path).to_string_lossy(),
            &b.path.parent().unwrap_or(&b.path).to_string_lossy(),
        ),
        SortKey::DateTaken => media_key(a, |m| m.taken).cmp(&media_key(b, |m| m.taken)),
        SortKey::Dimensions => media_key(a, |m| m.pixels()).cmp(&media_key(b, |m| m.pixels())),
        SortKey::Duration => media_key(a, |m| m.duration_ms).cmp(&media_key(b, |m| m.duration_ms)),
        SortKey::Pages => media_key(a, |m| m.pages).cmp(&media_key(b, |m| m.pages)),
        SortKey::Tags => compare_tags(&a.tags, &b.tags),
    }
}

/// Tag by tag, in the order they were added. "red" and "Red" are one tag.
fn compare_tags(a: &[Tag], b: &[Tag]) -> Ordering {
    a.iter()
        .zip(b)
        .map(|(a, b)| match same_name(&a.name, &b.name) {
            true => Ordering::Equal,
            false => natural_cmp(&a.name, &b.name),
        })
        .find(|order| order.is_ne())
        .unwrap_or_else(|| a.len().cmp(&b.len()))
}

/// A metadata value of `entry`, `None` when not read or not known.
fn media_key<T>(entry: &Entry, value: impl Fn(&crate::media::MediaMeta) -> Option<T>) -> Option<T> {
    entry.media.as_deref().and_then(value)
}

/// How to turn raw entries into the visible rows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Arrangement {
    pub sort: SortSpec,
    pub folders_first: bool,
    pub show_hidden: bool,
    /// Split the order into sections (List view only). Date grouping
    /// needs no reordering: it is used only while sorted by that date.
    pub grouping: crate::group::Grouping,
}

/// Filter and sort `entries`, returning indices into `entries` in display
/// order. `extra` can filter further (for example the filter bar).
pub fn arrange(
    entries: &[Entry],
    arrangement: &Arrangement,
    extra: Option<&(dyn Fn(&Entry) -> bool + Sync)>,
) -> Vec<u32> {
    let mut order: Vec<u32> = (0..entries.len() as u32)
        .filter(|&i| {
            let e = &entries[i as usize];
            (arrangement.show_hidden || !e.is_hidden) && extra.is_none_or(|f| f(e))
        })
        .collect();
    let cmp = |a: &u32, b: &u32| {
        compare(
            &entries[*a as usize],
            &entries[*b as usize],
            &arrangement.sort,
            arrangement.folders_first,
        )
    };
    // Sequential on purpose: the parallel stat pass of a big folder keeps
    // rayon's pool busy, and a parallel sort would queue behind it.
    order.sort_by(cmp);
    if arrangement.grouping == crate::group::Grouping::Kind {
        // Sorting by Kind descending reverses the section order too.
        let reversed = arrangement.sort.key == SortKey::Kind
            && arrangement.sort.direction == SortDirection::Descending;
        crate::group::group_order(entries, &mut order, reversed);
    }
    order
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, SystemTime};

    fn file(name: &str, size: u64, age_secs: u64) -> Entry {
        let mut e = Entry::synthetic(name, false);
        e.size = Some(size);
        e.modified = Some(SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000 - age_secs));
        e
    }

    fn dir(name: &str) -> Entry {
        Entry::synthetic(name, true)
    }

    fn names(entries: &[Entry], order: &[u32]) -> Vec<String> {
        order
            .iter()
            .map(|&i| entries[i as usize].name.clone())
            .collect()
    }

    fn arranged(entries: &[Entry], sort: SortSpec, folders_first: bool) -> Vec<String> {
        let order = arrange(
            entries,
            &Arrangement {
                sort,
                folders_first,
                show_hidden: true,
                ..Default::default()
            },
            None,
        );
        names(entries, &order)
    }

    fn spec(key: SortKey, direction: SortDirection) -> SortSpec {
        SortSpec { key, direction }
    }

    #[test]
    fn none_is_folders_first_then_natural_names() {
        let entries = vec![
            file("b10", 1, 1),
            dir("zeta"),
            file("b2", 1, 1),
            dir("Alpha"),
        ];
        assert_eq!(
            arranged(&entries, SortSpec::default(), false),
            vec!["Alpha", "zeta", "b2", "b10"]
        );
        // None has no direction.
        let desc = spec(SortKey::None, SortDirection::Descending);
        assert_eq!(
            arranged(&entries, desc, false),
            vec!["Alpha", "zeta", "b2", "b10"]
        );
    }

    #[test]
    fn name_mixes_folders_and_files() {
        let entries = vec![file("b", 1, 1), dir("c"), file("a", 1, 1)];
        assert_eq!(
            arranged(
                &entries,
                spec(SortKey::Name, SortDirection::Ascending),
                false
            ),
            vec!["a", "b", "c"]
        );
        assert_eq!(
            arranged(
                &entries,
                spec(SortKey::Name, SortDirection::Descending),
                false
            ),
            vec!["c", "b", "a"]
        );
    }

    #[test]
    fn folders_first_option_applies_to_every_key() {
        let entries = vec![file("a", 1, 1), dir("d"), file("c", 1, 1)];
        let desc = spec(SortKey::Name, SortDirection::Descending);
        assert_eq!(arranged(&entries, desc, true), vec!["d", "c", "a"]);
    }

    #[test]
    fn size_and_date() {
        let entries = vec![
            file("small", 10, 5),
            file("big", 1000, 50),
            file("mid", 100, 1),
        ];
        assert_eq!(
            arranged(
                &entries,
                spec(SortKey::Size, SortDirection::Descending),
                false
            ),
            vec!["big", "mid", "small"]
        );
        assert_eq!(
            arranged(
                &entries,
                spec(SortKey::DateModified, SortDirection::Descending),
                false
            ),
            vec!["mid", "small", "big"]
        );
    }

    #[test]
    fn missing_values_first_when_ascending() {
        let entries = vec![file("f", 5, 1), dir("d")];
        assert_eq!(
            arranged(
                &entries,
                spec(SortKey::Size, SortDirection::Ascending),
                false
            ),
            vec!["d", "f"]
        );
    }

    #[test]
    fn ties_stay_a_to_z_when_descending() {
        let entries = vec![file("b", 7, 1), file("a", 7, 1), file("c", 9, 1)];
        assert_eq!(
            arranged(
                &entries,
                spec(SortKey::Size, SortDirection::Descending),
                false
            ),
            vec!["c", "a", "b"]
        );
    }

    #[test]
    fn kind_then_name() {
        let mut a = file("z.png", 1, 1);
        a.kind = "PNG Image".into();
        let mut b = file("a.txt", 1, 1);
        b.kind = "Text Document".into();
        let mut c = file("b.png", 1, 1);
        c.kind = "PNG Image".into();
        assert_eq!(
            arranged(
                &[a, b, c],
                spec(SortKey::Kind, SortDirection::Ascending),
                false
            ),
            vec!["b.png", "z.png", "a.txt"]
        );
    }

    #[test]
    fn hidden_files_are_filtered() {
        let entries = vec![file(".secret", 1, 1), file("visible", 1, 1)];
        let order = arrange(&entries, &Arrangement::default(), None);
        assert_eq!(names(&entries, &order), vec!["visible"]);
    }

    #[test]
    fn extra_filter() {
        let entries = vec![file("apple", 1, 1), file("banana", 1, 1)];
        let only_b = |e: &Entry| e.name.starts_with('b');
        let order = arrange(&entries, &Arrangement::default(), Some(&only_b));
        assert_eq!(names(&entries, &order), vec!["banana"]);
    }

    #[test]
    fn header_clicks() {
        let start = SortSpec::default();
        let name = start.clicked(SortKey::Name);
        assert_eq!(name, spec(SortKey::Name, SortDirection::Ascending));
        let flipped = name.clicked(SortKey::Name);
        assert_eq!(flipped.direction, SortDirection::Descending);
        let date = flipped.clicked(SortKey::DateModified);
        assert_eq!(date, spec(SortKey::DateModified, SortDirection::Ascending));
        assert_eq!(date.clicked(SortKey::None), SortSpec::default());
    }

    #[test]
    fn relevance_keeps_the_given_order() {
        let entries = vec![file("b", 1, 1), dir("z"), file("a", 1, 1)];
        let relevance = spec(SortKey::Relevance, SortDirection::Ascending);
        assert_eq!(arranged(&entries, relevance, true), vec!["b", "z", "a"]);
    }

    #[test]
    fn found_in_sorts_by_folder_then_name() {
        let at = |path: &str| {
            let mut e = file(path.rsplit('/').next().unwrap(), 1, 1);
            e.path = path.into();
            e
        };
        let entries = vec![at("/u/b10/x.txt"), at("/u/b2/z.txt"), at("/u/b2/a.txt")];
        let order = arrange(
            &entries,
            &Arrangement {
                sort: spec(SortKey::FoundIn, SortDirection::Ascending),
                folders_first: false,
                show_hidden: true,
                ..Default::default()
            },
            None,
        );
        let paths: Vec<_> = order
            .iter()
            .map(|&i| entries[i as usize].path.clone())
            .collect();
        assert_eq!(
            paths,
            vec![
                std::path::PathBuf::from("/u/b2/a.txt"),
                "/u/b2/z.txt".into(),
                "/u/b10/x.txt".into()
            ]
        );
    }

    #[test]
    fn same_names_tie_break_by_path() {
        let at = |path: &str| {
            let mut e = file("notes.txt", 1, 1);
            e.path = path.into();
            e
        };
        let entries = vec![at("/b/notes.txt"), at("/a/notes.txt")];
        let order = arrange(
            &entries,
            &Arrangement {
                sort: spec(SortKey::Name, SortDirection::Ascending),
                folders_first: false,
                show_hidden: true,
                ..Default::default()
            },
            None,
        );
        assert_eq!(
            entries[order[0] as usize].path,
            std::path::PathBuf::from("/a/notes.txt")
        );
    }

    #[test]
    fn group_by_kind_splits_sections() {
        let entries = vec![file("b.txt", 1, 1), dir("z"), file("a.png", 1, 1)];
        let mut arrangement = Arrangement {
            sort: spec(SortKey::Name, SortDirection::Ascending),
            show_hidden: true,
            grouping: crate::group::Grouping::Kind,
            ..Default::default()
        };
        let order = arrange(&entries, &arrangement, None);
        assert_eq!(names(&entries, &order), vec!["z", "a.png", "b.txt"]);
        arrangement.sort = spec(SortKey::Kind, SortDirection::Descending);
        let order = arrange(&entries, &arrangement, None);
        assert_eq!(names(&entries, &order), vec!["b.txt", "a.png", "z"]);
    }

    #[test]
    fn date_added_sorts_by_when_an_item_came_into_the_folder() {
        let added = |name: &str, secs: Option<u64>| {
            let mut e = Entry::synthetic(name, false);
            e.added = secs.map(|s| SystemTime::UNIX_EPOCH + Duration::from_secs(s));
            e
        };
        let entries = vec![
            added("new", Some(300)),
            added("unknown", None),
            added("old", Some(100)),
        ];
        let by = |direction| arranged(&entries, spec(SortKey::DateAdded, direction), false);
        assert_eq!(by(SortDirection::Descending), ["new", "old", "unknown"]);
        assert_eq!(by(SortDirection::Ascending), ["unknown", "old", "new"]);
    }

    #[test]
    fn date_last_opened_sorts_newest_first_when_descending() {
        let opened = |name: &str, secs: u64| {
            let mut e = file(name, 1, 1);
            e.last_opened = Some(SystemTime::UNIX_EPOCH + Duration::from_secs(secs));
            e
        };
        let entries = vec![opened("old", 10), opened("new", 30), opened("mid", 20)];
        let desc = spec(SortKey::DateLastOpened, SortDirection::Descending);
        assert_eq!(arranged(&entries, desc, false), vec!["new", "mid", "old"]);
        assert_eq!(SortKey::DateLastOpened.label(), "Date Last Opened");
    }

    #[test]
    fn metadata_keys_sort_by_media_values() {
        use crate::media::MediaMeta;
        use std::sync::Arc;
        let with = |name: &str, meta: MediaMeta| {
            let mut e = file(name, 1, 1);
            e.media = Some(Arc::new(meta));
            e
        };
        let entries = vec![
            with(
                "long.mov",
                MediaMeta {
                    duration_ms: Some(90_000),
                    width: Some(1920),
                    height: Some(1080),
                    ..MediaMeta::default()
                },
            ),
            with(
                "short.mov",
                MediaMeta {
                    duration_ms: Some(5_000),
                    width: Some(3840),
                    height: Some(2160),
                    ..MediaMeta::default()
                },
            ),
            // Not read yet: sorts first ascending, like other unknowns.
            file("unknown.mov", 1, 1),
        ];
        let by = |key| arranged(&entries, spec(key, SortDirection::Ascending), false);
        assert_eq!(
            by(SortKey::Duration),
            vec!["unknown.mov", "short.mov", "long.mov"]
        );
        assert_eq!(
            by(SortKey::Dimensions),
            vec!["unknown.mov", "long.mov", "short.mov"]
        );
        assert_eq!(SortKey::Pages.label(), "Pages");
    }

    #[test]
    fn large_listing_sorts() {
        let entries: Vec<Entry> = (0..50_000)
            .rev()
            .map(|i| file(&format!("f{i}"), i, 0))
            .collect();
        let order = arrange(
            &entries,
            &Arrangement {
                show_hidden: true,
                ..Default::default()
            },
            None,
        );
        assert_eq!(entries[order[0] as usize].name, "f0");
        assert_eq!(entries[order[49_999] as usize].name, "f49999");
    }

    #[test]
    fn tagged_items_come_first_in_both_directions() {
        let with = |name: &str, tags: &[&str]| {
            let mut e = file(name, 1, 1);
            e.tags = tags.iter().map(|t| Tag::new(*t, 6)).collect();
            e
        };
        let entries = vec![
            file("b.txt", 1, 1),
            with("work.txt", &["Work"]),
            with("red-work.txt", &["Red", "Work"]),
            with("red.txt", &["red"]),
            file("a.txt", 1, 1),
            with("also-red.txt", &["Red"]),
        ];
        let by = |direction| arranged(&entries, spec(SortKey::Tags, direction), false);
        assert_eq!(
            by(SortDirection::Ascending),
            [
                "also-red.txt",
                "red.txt",
                "red-work.txt",
                "work.txt",
                "a.txt",
                "b.txt"
            ]
        );
        assert_eq!(
            by(SortDirection::Descending),
            [
                "work.txt",
                "red-work.txt",
                "also-red.txt",
                "red.txt",
                "a.txt",
                "b.txt"
            ]
        );
    }
}
