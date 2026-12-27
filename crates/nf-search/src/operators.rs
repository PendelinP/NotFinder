//! The palette's operator search (spec 30 §4.5): `kind:`, `ext:`, `size:`,
//! `date:`, `content:`, `tag:` and the metadata operators (`duration:`, …,
//! spec 40 F30) over the home index or Spotlight hits.
//!
//! Cheap predicates first (no disk I/O), then the free-text name score,
//! then a `stat` for size and date, bounded by [`Limits`]. Blocks: run it
//! off the main thread.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use nf_core::media::MediaMeta;
use nf_core::tags::Tag;
use rayon::prelude::*;

use crate::fold::fold;
use crate::index::Index;
use crate::query::{Facts, QueryMatcher};
use crate::tags::TaggedItem;

/// How far a search goes. Candidates are looked at best first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// Hits returned.
    pub hits: usize,
    /// Candidates stat'ed for `size:` / `date:`.
    pub stats: usize,
    /// Candidates whose metadata is read for the metadata operators, which
    /// opens every file.
    pub reads: usize,
}

impl Limits {
    /// While typing in the palette.
    pub const PALETTE: Limits = Limits {
        hits: crate::PALETTE_LIMIT,
        stats: 400,
        reads: 400,
    };

    /// A results tab (spec 40 F19) looks at every candidate, so that a file
    /// isn't missing because of its place in the alphabet.
    pub const RESULTS_TAB: Limits = Limits {
        hits: crate::RESULTS_TAB_LIMIT,
        stats: usize::MAX,
        reads: 20_000,
    };
}

/// Candidates stat'ed at a time: enough to keep the threads busy, and a
/// search with many hits stops early.
const STAT_BATCH: usize = 4_096;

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

struct Candidate {
    path: PathBuf,
    name: String,
    is_dir: bool,
    score: i64,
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

/// Run the search within `limits`. Candidates are stat'ed (and their
/// metadata read with `read_media`) only when the query has `size:`, `date:`
/// or a metadata operator (`needs_metadata`).
pub fn operator_search(
    candidates: Candidates,
    matcher: &QueryMatcher,
    needs_metadata: bool,
    limits: Limits,
    read_media: &MediaReader,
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
        found.truncate(match matcher.needs_media() {
            true => limits.reads,
            false => limits.stats,
        });
        let mut matching = Vec::new();
        while matching.len() < limits.hits && !found.is_empty() {
            let rest = found.split_off(found.len().min(STAT_BATCH));
            let batch = std::mem::replace(&mut found, rest);
            matching.par_extend(
                batch
                    .into_par_iter()
                    .filter(|c| matches_meta(c, matcher, read_media)),
            );
        }
        found = matching;
    }
    found.truncate(limits.hits);
    found
        .into_iter()
        .map(|c| OperatorHit {
            path: c.path,
            name: c.name,
            is_dir: c.is_dir,
        })
        .collect()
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

    fn stats(stats: usize) -> Limits {
        Limits {
            stats,
            ..Limits::PALETTE
        }
    }

    /// The search over an index without tags.
    fn over_index(index: &Index, m: &QueryMatcher, meta: bool, stat: usize) -> Vec<OperatorHit> {
        let candidates = Candidates::Index(index, vec![]);
        operator_search(candidates, m, meta, stats(stat), &no_media)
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
        // Only the first `stat_limit` candidates are considered.
        let hits = over_index(&index, &m, meta, 1);
        assert_eq!(names(&hits), vec!["big.bin"]);
        let (m, meta) = matcher("ext:bin size:<1k");
        let hits = over_index(&index, &m, meta, 1);
        assert!(hits.is_empty());
    }

    #[test]
    fn a_results_tab_stats_every_candidate_until_it_is_full() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("zebra.bin"), vec![0u8; 4096]).unwrap();
        std::fs::write(dir.path().join("zoo.bin"), vec![0u8; 4096]).unwrap();
        // More than a batch sorts before the only two big files.
        let mut names: Vec<String> = (0..STAT_BATCH + 10).map(|i| format!("a{i}.bin")).collect();
        names.extend(["zebra.bin".into(), "zoo.bin".into()]);
        let entries: Vec<(&str, bool)> = names.iter().map(|n| (n.as_str(), false)).collect();
        let index = Index::from_entries(dir.path(), &entries);
        let (m, meta) = matcher("size:>1k");
        let search = |limits| {
            operator_search(
                Candidates::Index(&index, vec![]),
                &m,
                meta,
                limits,
                &no_media,
            )
        };
        assert_eq!(
            names_of(search(Limits::RESULTS_TAB)),
            ["zebra.bin", "zoo.bin"]
        );
        let one = Limits {
            hits: 1,
            ..Limits::RESULTS_TAB
        };
        assert_eq!(names_of(search(one)), ["zebra.bin"]);
        // The palette gives up after the first ones.
        assert!(search(Limits::PALETTE).is_empty());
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
            Limits::PALETTE,
            &no_media,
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
                Limits::PALETTE,
                &no_media,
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
        let hits = operator_search(candidates, &m, meta, Limits::PALETTE, &no_media);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].path, Path::new("/Users/me/Docs/plan.txt"));
    }
}
