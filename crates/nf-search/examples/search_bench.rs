//! Developer aid for tuning the index and ranking (spec 30 §1 "Developer
//! aids"): build the index, run one query, print entry count, build time,
//! query time and the top hits.
//!
//! ```sh
//! cargo run --release -p nf-search --example search_bench -- "query" [root]
//! ```
//! `root` defaults to the home folder.

use std::path::PathBuf;
use std::time::Instant;

use nf_search::index::build::{build, BuildLimits};
use nf_search::{search, FrecencySnapshot, PALETTE_LIMIT};

fn main() {
    let mut args = std::env::args().skip(1);
    let query = args.next().unwrap_or_else(|| "documents".to_string());
    let root = args
        .next()
        .map(PathBuf::from)
        .unwrap_or_else(nf_core::places::home_dir);

    let started = Instant::now();
    let index = build(&root, BuildLimits::default());
    println!(
        "index: {} entries in {:?}{}",
        index.len(),
        started.elapsed(),
        if index.is_partial() { " (partial)" } else { "" }
    );

    let frecency = FrecencySnapshot::default();
    for round in 0..3 {
        let started = Instant::now();
        let hits = search(&index, &query, PALETTE_LIMIT, &frecency);
        let took = started.elapsed();
        if round == 2 {
            println!("query {query:?}: {} hits in {took:?}", hits.len());
            for hit in hits.iter().take(15) {
                println!("  {:>14}  {}", hit.score, index.rel(hit.entry as usize));
            }
        }
    }
}
