//! Fuzzy search over the index (spec 30 §5–7): fzf syntax, tiers of name
//! terms, ranking signals, typo tolerance, frecency bias, highlighting.
//!
//! Chunks of the index are scored in parallel, each keeping a bounded
//! best-k heap; the heaps are merged instead of sorting every match.

mod terms;
mod typo;

use std::cell::RefCell;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
use std::ops::Range;

use nucleo_matcher::{Config, Matcher};
use rayon::prelude::*;

use crate::fold::{fold, fold_with_map, grapheme_count, indices_to_ranges};
use crate::frecency::FrecencySnapshot;
use crate::index::Index;
use crate::text_score::stem;
use terms::{parse_terms, Term};

/// A whole tier: one name term outranks any within-tier signal.
pub(crate) const TIER: i64 = 1_000_000_000;
/// Entries scored per parallel chunk.
const CHUNK: usize = 4_096;
/// Candidates collected per result slot before the final sort.
const OVERSAMPLE: usize = 4;

/// The palette's result limit.
pub const PALETTE_LIMIT: usize = 40;
/// The results tab's limit (spec 40 F19).
pub const RESULTS_TAB_LIMIT: usize = 2_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FuzzyHit {
    /// Index entry.
    pub entry: u32,
    pub score: i64,
}

thread_local! {
    static MATCHER: RefCell<(Matcher, Vec<char>)> =
        RefCell::new((Matcher::new(Config::DEFAULT.match_paths()), Vec::new()));
}

/// Sort key: higher score, then shorter basename, then index order.
type Key = (i64, Reverse<usize>, Reverse<u32>);

fn key(index: &Index, entry: u32, score: i64) -> Key {
    let name_len = index.folded_name(entry as usize).len();
    (score, Reverse(name_len), Reverse(entry))
}

/// Keeps the best `k` keys.
struct TopK {
    k: usize,
    heap: BinaryHeap<Reverse<Key>>,
}

impl TopK {
    fn new(k: usize) -> Self {
        TopK {
            k,
            heap: BinaryHeap::with_capacity(k + 1),
        }
    }

    fn push(&mut self, key: Key) {
        if self.heap.len() < self.k {
            self.heap.push(Reverse(key));
        } else if self.heap.peek().is_some_and(|worst| key > worst.0) {
            self.heap.pop();
            self.heap.push(Reverse(key));
        }
    }

    fn merge(mut self, other: TopK) -> TopK {
        for Reverse(key) in other.heap {
            self.push(key);
        }
        self
    }

    fn into_vec(self) -> Vec<Key> {
        self.heap.into_iter().map(|Reverse(k)| k).collect()
    }
}

/// How a term matched one entry.
enum Matched {
    Name(u16),
    Path(u16),
}

fn match_term(
    term: &Term,
    name: &str,
    path: &str,
    m: &mut Matcher,
    buf: &mut Vec<char>,
) -> Option<Matched> {
    if let Some(score) = term.score(name, m, buf) {
        return Some(Matched::Name(score));
    }
    term.score(path, m, buf).map(Matched::Path)
}

/// Name-term signals on a folded basename (spec 30 §5 "Score").
fn name_signals(name: &str, needle: &str) -> i64 {
    let mut score = 0;
    if name == needle {
        score += 100_000;
    } else if stem(name) == Some(needle) {
        score += 60_000;
    }
    if name.starts_with(needle) {
        score += 5_000;
    } else if name.contains(needle) {
        score += 1_500;
    }
    score
}

/// Common penalties: coverage (−4 per basename character not covered by
/// name-term needles), depth (−8 per level), folder bonus (+40).
pub(crate) fn shape_score(name_len: usize, covered: usize, depth: usize, is_dir: bool) -> i64 {
    let uncovered = name_len.saturating_sub(covered) as i64;
    -4 * uncovered - 8 * depth as i64 + if is_dir { 40 } else { 0 }
}

/// Score one entry, or `None` if it doesn't match.
fn score_entry(
    index: &Index,
    ix: usize,
    positive: &[Term],
    negative: &[Term],
    m: &mut Matcher,
    buf: &mut Vec<char>,
) -> Option<i64> {
    let path = index.folded(ix);
    for term in negative {
        if term.score(path, m, buf).is_some() {
            return None;
        }
    }
    let name = index.folded_name(ix);
    let mut tiers = 0i64;
    let mut score = 0i64;
    let mut covered = 0usize;
    for term in positive {
        match match_term(term, name, path, m, buf)? {
            Matched::Name(quality) => {
                tiers += 1;
                score += quality as i64 + name_signals(name, &term.needle);
                covered += term.len;
            }
            Matched::Path(quality) => score += quality as i64,
        }
    }
    let shape = shape_score(
        grapheme_count(name),
        covered,
        index.depth(ix),
        index.is_dir(ix),
    );
    Some(tiers * TIER + score + shape)
}

/// Search `index` for `query` (raw, unfolded). Returns at most `limit`
/// hits, best first.
pub fn search(
    index: &Index,
    query: &str,
    limit: usize,
    frecency: &FrecencySnapshot,
) -> Vec<FuzzyHit> {
    let folded = fold(query);
    let terms = parse_terms(&folded);
    let (negative, positive): (Vec<Term>, Vec<Term>) = terms.into_iter().partition(|t| t.negative);
    if positive.is_empty() || limit == 0 {
        // A query of only exclusions returns nothing.
        return Vec::new();
    }
    let k = limit * OVERSAMPLE;
    let typo_term = (positive.len() == 1
        && negative.is_empty()
        && positive[0].is_plain_fuzzy()
        && !positive[0].needle.contains('/'))
    .then(|| positive[0].needle.clone());

    let chunks = index.len().div_ceil(CHUNK);
    let (top, solid) = (0..chunks)
        .into_par_iter()
        .map(|chunk| {
            MATCHER.with(|cell| {
                let (m, buf) = &mut *cell.borrow_mut();
                let mut top = TopK::new(k);
                let mut solid = 0usize;
                let range = chunk * CHUNK..((chunk + 1) * CHUNK).min(index.len());
                for ix in range {
                    if let Some(score) = score_entry(index, ix, &positive, &negative, m, buf) {
                        top.push(key(index, ix as u32, score));
                        if typo_term
                            .as_deref()
                            .is_some_and(|t| index.folded_name(ix).contains(t))
                        {
                            solid += 1;
                        }
                    }
                }
                (top, solid)
            })
        })
        .reduce(
            || (TopK::new(k), 0),
            |(a, sa), (b, sb)| (a.merge(b), sa + sb),
        );

    let mut scores: HashMap<u32, i64> = top
        .into_vec()
        .into_iter()
        .map(|(s, _, Reverse(e))| (e, s))
        .collect();
    if let Some(term) = typo_term.filter(|_| solid < limit) {
        for (entry, score) in typo::typo_hits(index, &term, k) {
            let slot = scores.entry(entry).or_insert(score);
            *slot = (*slot).max(score);
        }
    }

    let mut ranked: Vec<Key> = scores
        .into_iter()
        .map(|(entry, score)| {
            let ix = entry as usize;
            let bias = frecency.bias(index.rel(ix), index.is_dir(ix));
            key(index, entry, score + bias.round() as i64)
        })
        .collect();
    ranked.sort_unstable_by(|a, b| b.cmp(a));
    ranked.truncate(limit);
    ranked
        .into_iter()
        .map(|(score, _, Reverse(entry))| FuzzyHit { entry, score })
        .collect()
}

/// Which characters of a hit matched, as byte ranges.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Highlights {
    /// In the basename ([`Index::name`]).
    pub name: Vec<Range<usize>>,
    /// In the absolute path ([`Index::abs_path`] as a string).
    pub path: Vec<Range<usize>>,
}

/// Re-run the query on one entry with match positions: name terms light
/// up the basename, path terms the full path.
pub fn highlight(index: &Index, ix: usize, query: &str) -> Highlights {
    let folded_query = fold(query);
    let terms = parse_terms(&folded_query);
    let rel = index.rel(ix);
    let (folded, map) = fold_with_map(rel);
    let name_start_folded = index.folded_name_start(ix);
    if folded != index.folded(ix) || name_start_folded > folded.len() {
        return Highlights::default();
    }
    let name_offset = grapheme_count(&folded[..name_start_folded]);
    let name = &folded[name_start_folded..];
    let abs = index.abs_path(ix);
    let prefix = abs.to_string_lossy().len() - rel.len();
    let orig_name_start = index.name_start(ix);

    let mut name_ranges = Vec::new();
    let mut path_ranges = Vec::new();
    MATCHER.with(|cell| {
        let (m, buf) = &mut *cell.borrow_mut();
        for term in terms.iter().filter(|t| !t.negative) {
            let mut found = Vec::new();
            if term.indices(name, m, buf, &mut found).is_some() {
                for r in indices_to_ranges(&found, name_offset, &map) {
                    if r.start >= orig_name_start {
                        name_ranges.push(r.start - orig_name_start..r.end - orig_name_start);
                    }
                }
            } else if term.indices(&folded, m, buf, &mut found).is_some() {
                for r in indices_to_ranges(&found, 0, &map) {
                    path_ranges.push(r.start + prefix..r.end + prefix);
                }
            }
        }
    });
    Highlights {
        name: merge_ranges(name_ranges),
        path: merge_ranges(path_ranges),
    }
}

fn merge_ranges(mut ranges: Vec<Range<usize>>) -> Vec<Range<usize>> {
    ranges.sort_by_key(|r| r.start);
    let mut out: Vec<Range<usize>> = Vec::with_capacity(ranges.len());
    for r in ranges {
        match out.last_mut() {
            Some(last) if last.end >= r.start => last.end = last.end.max(r.end),
            _ => out.push(r),
        }
    }
    out
}

#[cfg(test)]
mod tests;
