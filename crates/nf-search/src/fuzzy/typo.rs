//! Typo tolerance (spec 30 §6): bigram similarity between a single plain
//! term and every basename, scored inside the one-name-term tier.

use std::cell::RefCell;
use std::cmp::Reverse;

use rayon::prelude::*;

use super::{shape_score, TopK, CHUNK, TIER};
use crate::index::Index;
use crate::text_score::dice_chars;

/// Similarity a basename needs to count as a typo hit.
const MIN_SIMILARITY: f64 = 0.5;

thread_local! {
    static NAME: RefCell<Vec<char>> = const { RefCell::new(Vec::new()) };
}

/// The best `k` typo hits for `term` (folded) as (entry, score).
pub(super) fn typo_hits(index: &Index, term: &str, k: usize) -> Vec<(u32, i64)> {
    let query: Vec<char> = term.chars().collect();
    let term_len = query.len();
    let chunks = index.len().div_ceil(CHUNK);
    let top = (0..chunks)
        .into_par_iter()
        .map(|chunk| {
            NAME.with(|cell| {
                let name = &mut *cell.borrow_mut();
                let mut top = TopK::new(k);
                let range = chunk * CHUNK..((chunk + 1) * CHUNK).min(index.len());
                for ix in range {
                    name.clear();
                    name.extend(index.folded_name(ix).chars());
                    let similarity = dice_chars(&query, name);
                    if similarity < MIN_SIMILARITY {
                        continue;
                    }
                    let score = TIER
                        + (similarity * 1_500.0) as i64
                        + shape_score(name.len(), term_len, index.depth(ix), index.is_dir(ix));
                    top.push(super::key(index, ix as u32, score));
                }
                top
            })
        })
        .reduce(|| TopK::new(k), TopK::merge);
    top.into_vec()
        .into_iter()
        .map(|(score, _, Reverse(entry))| (entry, score))
        .collect()
}
