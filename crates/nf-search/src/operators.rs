//! The palette's operator search (spec 30 §4.5): `kind:`, `ext:`, `size:`,
//! `date:`, `content:`, `tag:` and the metadata operators (`duration:`, …,
//! spec 40 F30) over the home index or Spotlight hits.
//!
//! Cheap predicates first (no disk I/O), then the free-text name score,
//! then a look at the files themselves for size, date and metadata, best
//! candidates first until there are enough hits. Blocks: run it off the main
//! thread, and end it early through its [`Audience`].

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use nf_core::media::{MediaClass, MediaMeta};
use nf_core::tags::Tag;
use nf_core::Entry;
use rayon::prelude::*;

use crate::fold::fold;
use crate::index::Index;
use crate::query::{Facts, QueryMatcher};
use crate::tags::TaggedItem;

/// Files opened at most for the metadata operators.
const MAX_READS: usize = 20_000;

/// Candidates stat'ed at a time: enough to keep the threads busy, and a
/// search with many hits stops early.
const STAT_BATCH: usize = 4_096;

/// The same for the metadata operators, which open every file.
const READ_BATCH: usize = 256;

/// Who waits for the hits. `()` just waits for the end.
pub trait Audience: Sync {
    /// Nobody waits any longer (another query was typed): the search ends.
    fn is_gone(&self) -> bool {
        false
    }

    /// The hits so far, best first, while the search still looks at files.
    /// Later hits only come after these.
    fn show(&self, _hits: Vec<OperatorHit>) {}
}

impl Audience for () {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OperatorHit {
    pub path: PathBuf,
    pub name: String,
    pub is_dir: bool,
}

/// Where the candidates come from.
pub enum Candidates<'a> {
    /// Every index entry. The index knows no tags, so for `!tag:` it takes
    /// the items Spotlight knows to have them.
    Index(&'a Index, Vec<TaggedItem>),
    /// Spotlight's hits for `content:` and `tag:`.
    Spotlight(Vec<TaggedItem>),
}

/// The tags of `items` by their folded path in the index.
fn tags_by_path(index: &Index, items: Vec<TaggedItem>) -> HashMap<String, Vec<Tag>> {
    items
        .into_iter()
        .filter_map(|item| {
            let rel = item.path.strip_prefix(index.home()).ok()?;
            Some((fold(&rel.to_string_lossy()), item.tags))
        })
        .collect()
}

fn is_package(name: &str, is_dir: bool) -> bool {
    is_dir
        && nf_core::entry::extension_of(name)
            .is_some_and(|ext| nf_core::kind::is_package_extension(&ext))
}

#[derive(Clone)]
struct Candidate {
    path: PathBuf,
    name: String,
    is_dir: bool,
    score: i64,
}

impl Candidate {
    /// Whether the metadata operators can match: only some kinds of files
    /// have such values.
    fn may_have_media(&self) -> bool {
        let mut entry = Entry::synthetic(&self.name, self.is_dir);
        entry.is_package = is_package(&self.name, self.is_dir);
        MediaClass::of(&entry).is_some()
    }
}

fn into_hits(found: Vec<Candidate>) -> Vec<OperatorHit> {
    let hit = |c: Candidate| OperatorHit {
        path: c.path,
        name: c.name,
        is_dir: c.is_dir,
    };
    found.into_iter().map(hit).collect()
}

/// `size:`, `date:` and the metadata operators, asked of the file itself.
fn matches_meta(c: &Candidate, matcher: &QueryMatcher, read_media: &MediaReader) -> bool {
    let Ok(meta) = std::fs::metadata(&c.path) else {
        return false;
    };
    let is_package = is_package(&c.name, meta.is_dir());
    let media = matcher
        .needs_media()
        .then(|| read_media(&c.path, &c.name, meta.is_dir(), is_package))
        .flatten();
    matcher.matches_meta(&Facts {
        name: &c.name,
        is_dir: meta.is_dir(),
        is_package,
        size: (!meta.is_dir()).then_some(meta.len()),
        modified: meta.modified().ok(),
        media: media.as_ref(),
        path: Some(&c.path),
        // Tested before.
        tags: &[],
    })
}

/// Reads the metadata columns' values of a file for the metadata operators
/// (`path`, name, is a folder, is a package); `None` when it has none.
pub type MediaReader = dyn Fn(&Path, &str, bool, bool) -> Option<MediaMeta> + Sync;

/// Run the search for the best `limit` hits. Candidates are stat'ed (and
/// their metadata read with `read_media`) only when the query has `size:`,
/// `date:` or a metadata operator (`needs_metadata`). Every one is looked at
/// until there are enough hits, so that a file isn't missing because of its
/// place in the alphabet; `audience` sees the first hits meanwhile.
pub fn operator_search(
    candidates: Candidates,
    matcher: &QueryMatcher,
    needs_metadata: bool,
    limit: usize,
    read_media: &MediaReader,
    audience: &dyn Audience,
) -> Vec<OperatorHit> {
    let mut found: Vec<Candidate> = match candidates {
        Candidates::Index(index, tagged) => {
            let tagged = tags_by_path(index, tagged);
            (0..index.len())
                .into_par_iter()
                .filter_map(|ix| {
                    let name = index.name(ix);
                    let is_dir = index.is_dir(ix);
                    let facts = Facts {
                        name,
                        is_dir,
                        is_package: is_package(name, is_dir),
                        size: None,
                        modified: None,
                        media: None,
                        path: None,
                        tags: tagged.get(index.folded(ix)).map_or(&[], Vec::as_slice),
                    };
                    if !matcher.matches_name(&facts) || !matcher.matches_tags(&facts) {
                        return None;
                    }
                    let score = matcher.name_score(&facts)?;
                    // Paths cost an allocation each: built only for the items
                    // the name lets through, then `in:` / `!in:` tested.
                    let path = index.abs_path(ix);
                    if !matcher.matches_folders(&Facts {
                        path: Some(&path),
                        ..facts
                    }) {
                        return None;
                    }
                    Some(Candidate {
                        path,
                        name: name.to_string(),
                        is_dir,
                        score,
                    })
                })
                .collect()
        }
        Candidates::Spotlight(items) => items
            .into_par_iter()
            .filter_map(|TaggedItem { path, tags }| {
                let name = path.file_name()?.to_string_lossy().into_owned();
                let is_dir = path.is_dir();
                let facts = Facts {
                    name: &name,
                    is_dir,
                    is_package: is_package(&name, is_dir),
                    size: None,
                    modified: None,
                    media: None,
                    path: Some(&path),
                    tags: &tags,
                };
                if !matcher.matches_cheap(&facts) {
                    return None;
                }
                let score = matcher.name_score(&facts)?;
                Some(Candidate {
                    path,
                    name,
                    is_dir,
                    score,
                })
            })
            .collect(),
    };

    if matcher.has_free_text() {
        found.sort_by(|a, b| {
            b.score
                .cmp(&a.score)
                .then(a.name.len().cmp(&b.name.len()))
                .then_with(|| a.path.cmp(&b.path))
        });
    } else {
        found.sort_by_cached_key(|c| (fold(&c.name), c.path.clone()));
    }

    if needs_metadata {
        let size = if matcher.needs_media() {
            found.retain(Candidate::may_have_media);
            found.truncate(MAX_READS);
            READ_BATCH
        } else {
            STAT_BATCH
        };
        let mut matching: Vec<Candidate> = Vec::new();
        while matching.len() < limit && !found.is_empty() {
            let rest = found.split_off(found.len().min(size));
            let batch = std::mem::replace(&mut found, rest);
            let known = matching.len();
            matching.par_extend(
                batch
                    .into_par_iter()
                    .filter(|c| !audience.is_gone() && matches_meta(c, matcher, read_media)),
            );
            if audience.is_gone() {
                return Vec::new();
            }
            matching.truncate(limit);
            if matching.len() > known && matching.len() < limit && !found.is_empty() {
                audience.show(into_hits(matching.clone()));
            }
        }
        found = matching;
    }
    found.truncate(limit);
    into_hits(found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::query::ParsedQuery;
    use chrono::Local;
    use std::path::Path;

    fn matcher(query: &str) -> (QueryMatcher, bool) {
        let parsed = ParsedQuery::parse(query, Local::now().date_naive());
        (parsed.matcher(&Local), parsed.needs_metadata())
    }

    fn no_media(_: &Path, _: &str, _: bool, _: bool) -> Option<MediaMeta> {
        None
    }

    /// The search over an index without tags.
    fn over_index(index: &Index, m: &QueryMatcher, meta: bool, limit: usize) -> Vec<OperatorHit> {
        let candidates = Candidates::Index(index, vec![]);
        operator_search(candidates, m, meta, limit, &no_media, &())
    }

    fn names(hits: &[OperatorHit]) -> Vec<&str> {
        hits.iter().map(|h| h.name.as_str()).collect()
    }

    #[test]
    fn kind_and_text_over_the_index() {
        let index = Index::from_entries(
            Path::new("/Users/me"),
            &[
                ("Docs/report.pdf", false),
                ("Docs/Report-old.pdf", false),
                ("Docs/report.txt", false),
                ("Docs/Zeta.pdf", false),
                ("Docs/alpha.PDF", false),
                ("Docs", true),
            ],
        );
        let (m, meta) = matcher("kind:pdf");
        let hits = over_index(&index, &m, meta, 400);
        assert_eq!(
            names(&hits),
            vec!["alpha.PDF", "Report-old.pdf", "report.pdf", "Zeta.pdf"]
        );
        let (m, meta) = matcher("report kind:pdf");
        let hits = over_index(&index, &m, meta, 400);
        assert_eq!(names(&hits), vec!["report.pdf", "Report-old.pdf"]);
        let (m, meta) = matcher("kind:folder");
        let hits = over_index(&index, &m, meta, 400);
        assert_eq!(names(&hits), vec!["Docs"]);
        assert_eq!(hits[0].path, PathBuf::from("/Users/me/Docs"));
    }

    #[test]
    fn size_filters_stat_the_survivors() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("big.bin"), vec![0u8; 4096]).unwrap();
        std::fs::write(dir.path().join("small.bin"), b"x").unwrap();
        std::fs::create_dir(dir.path().join("folder")).unwrap();
        let index = Index::from_entries(
            dir.path(),
            &[
                ("big.bin", false),
                ("small.bin", false),
                ("gone.bin", false),
                ("folder", true),
            ],
        );
        let (m, meta) = matcher("size:>1k");
        assert!(meta);
        let hits = over_index(&index, &m, meta, 400);
        assert_eq!(names(&hits), vec!["big.bin"]);
        // One hit is enough, but it needn't be the first candidate.
        let (m, meta) = matcher("ext:bin size:<1k");
        let hits = over_index(&index, &m, meta, 1);
        assert_eq!(names(&hits), vec!["small.bin"]);
    }

    /// Keeps what it is shown, and goes after `patience` times.
    struct Watcher {
        shown: std::sync::Mutex<Vec<Vec<String>>>,
        patience: usize,
    }

    impl Watcher {
        fn new(patience: usize) -> Watcher {
            Watcher {
                shown: Default::default(),
                patience,
            }
        }

        fn shown(&self) -> Vec<Vec<String>> {
            self.shown.lock().unwrap().clone()
        }
    }

    impl Audience for Watcher {
        fn is_gone(&self) -> bool {
            self.shown.lock().unwrap().len() >= self.patience
        }

        fn show(&self, hits: Vec<OperatorHit>) {
            self.shown.lock().unwrap().push(names_of(hits));
        }
    }

    #[test]
    fn every_candidate_is_looked_at_until_there_are_enough_hits() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["a0.bin", "zebra.bin", "zoo.bin"] {
            std::fs::write(dir.path().join(name), vec![0u8; 4096]).unwrap();
        }
        // More than a batch sorts between the first and the other big files.
        let mut names: Vec<String> = (0..STAT_BATCH + 10).map(|i| format!("a{i}.bin")).collect();
        names.extend(["zebra.bin".into(), "zoo.bin".into()]);
        let entries: Vec<(&str, bool)> = names.iter().map(|n| (n.as_str(), false)).collect();
        let index = Index::from_entries(dir.path(), &entries);
        let (m, meta) = matcher("size:>1k");
        let search = |limit, audience: &dyn Audience| {
            let candidates = Candidates::Index(&index, vec![]);
            names_of(operator_search(
                candidates, &m, meta, limit, &no_media, audience,
            ))
        };
        let patient = Watcher::new(usize::MAX);
        let all = ["a0.bin", "zebra.bin", "zoo.bin"];
        assert_eq!(search(crate::PALETTE_LIMIT, &patient), all);
        // The first batch's hit shows while the search goes on.
        assert_eq!(patient.shown(), [["a0.bin"]]);
        assert_eq!(search(2, &()), ["a0.bin", "zebra.bin"]);
        // Nobody waits any longer: it doesn't go on.
        assert!(search(crate::PALETTE_LIMIT, &Watcher::new(1)).is_empty());
        assert!(search(crate::PALETTE_LIMIT, &Watcher::new(0)).is_empty());
    }

    #[test]
    fn metadata_is_read_only_from_files_that_can_have_it() {
        let dir = tempfile::tempdir().unwrap();
        let entries = [("a.txt", false), ("b", true), ("c.mp3", false)];
        std::fs::write(dir.path().join("a.txt"), "x").unwrap();
        std::fs::create_dir(dir.path().join("b")).unwrap();
        std::fs::write(dir.path().join("c.mp3"), "x").unwrap();
        let index = Index::from_entries(dir.path(), &entries);
        let (m, meta) = matcher("duration:>1m");
        let read = |_: &Path, name: &str, _: bool, _: bool| {
            assert_eq!(name, "c.mp3");
            Some(MediaMeta {
                duration_ms: Some(90_000),
                ..Default::default()
            })
        };
        let candidates = Candidates::Index(&index, vec![]);
        let hits = operator_search(candidates, &m, meta, 40, &read, &());
        assert_eq!(names(&hits), ["c.mp3"]);
    }

    fn names_of(hits: Vec<OperatorHit>) -> Vec<String> {
        hits.into_iter().map(|h| h.name).collect()
    }

    #[test]
    fn content_hits_as_candidates() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.txt"), b"x").unwrap();
        let items = ["a.txt", "b.md"]
            .map(|name| tagged(dir.path().join(name), &[]))
            .to_vec();
        let (m, meta) = matcher("content:x ext:txt");
        let hits = operator_search(
            Candidates::Spotlight(items),
            &m,
            meta,
            crate::PALETTE_LIMIT,
            &no_media,
            &(),
        );
        assert_eq!(names(&hits), vec!["a.txt"]);
    }

    fn tagged(path: impl Into<PathBuf>, tags: &[&str]) -> TaggedItem {
        TaggedItem {
            path: path.into(),
            tags: tags.iter().map(|t| Tag::new(*t, 0)).collect(),
        }
    }

    #[test]
    fn spotlights_answer_is_compared_strictly() {
        // Spotlight finds these for `tag:gr\u{fc}n`: it ignores accents.
        let items = || {
            vec![
                tagged("/Users/me/a.pdf", &["Work", "Gru\u{308}n"]),
                tagged("/Users/me/b.pdf", &["Grun"]),
                tagged("/Users/me/c.txt", &["gr\u{fc}n"]),
            ]
        };
        let hits = |query: &str| {
            let (m, meta) = matcher(query);
            let hits = operator_search(
                Candidates::Spotlight(items()),
                &m,
                meta,
                crate::PALETTE_LIMIT,
                &no_media,
                &(),
            );
            hits.into_iter().map(|h| h.name).collect::<Vec<_>>()
        };
        assert_eq!(hits("tag:gr\u{fc}n"), ["a.pdf", "c.txt"]);
        assert_eq!(hits("tag:gr\u{fc}n tag:work"), ["a.pdf"]);
        assert_eq!(hits("tag:gr\u{fc}n !tag:work"), ["c.txt"]);
        assert_eq!(hits("tag:gr\u{fc}n ext:txt"), ["c.txt"]);
    }

    #[test]
    fn excluded_tags_over_the_index() {
        let index = Index::from_entries(
            Path::new("/Users/me"),
            &[
                ("Docs/Cafe\u{301}.txt", false),
                ("Docs/plan.txt", false),
                ("Work/plan.txt", false),
            ],
        );
        // One path is stored with another form of the accent.
        let items = vec![
            tagged("/Users/me/Docs/Caf\u{e9}.txt", &["Done"]),
            tagged("/Users/me/Work/plan.txt", &["done"]),
            tagged("/Users/me/Docs/plan.txt", &["Done soon"]),
        ];
        let (m, meta) = matcher("!tag:done");
        let candidates = Candidates::Index(&index, items);
        let hits = operator_search(candidates, &m, meta, 40, &no_media, &());
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].path, Path::new("/Users/me/Docs/plan.txt"));
    }
}
