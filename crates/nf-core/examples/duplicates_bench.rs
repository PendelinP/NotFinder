//! Search a folder for duplicates like the Duplicates view does and print
//! what it found. Reads files, changes nothing.
//!
//! `cargo run --release -p nf-core --example duplicates_bench -- <folder>`

use std::path::PathBuf;

use nf_core::duplicates::{totals, Search};
use nf_core::format::format_size;

fn main() {
    let root = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(nf_core::places::home_dir);
    let search = Search::blocking(root);
    let progress = search.progress();
    let sets = search.sets();
    let t = totals(&sets);
    println!(
        "{:?}: {} sets, {} files, {} could be freed; {} files in {} folders ({} unreadable), \
         compared {} in {:.2?}",
        search.phase(),
        t.sets,
        t.files,
        format_size(t.wasted),
        progress.files,
        progress.folders,
        progress.unreadable,
        format_size(progress.compared),
        search.duration().unwrap_or_default(),
    );
    for set in sets.iter().take(10) {
        println!(
            "{:>10} × {}  {}",
            format_size(set.len),
            set.files.len(),
            set.name()
        );
    }
}
