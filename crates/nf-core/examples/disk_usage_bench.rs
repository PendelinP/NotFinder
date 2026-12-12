//! Scan a folder like the Disk Usage view does and print what it found.
//!
//! `cargo run --release -p nf-core --example disk_usage_bench -- <folder>`

use std::path::PathBuf;

use nf_core::disk_usage::{Scan, Tree};
use nf_core::format::format_size;

fn main() {
    let root = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(nf_core::places::home_dir);
    let scan = Scan::blocking(root);
    let progress = scan.progress();
    let tree = scan.tree();
    let top = tree.dir(Tree::ROOT);
    println!(
        "{:?}: {} in {} files, {} folders ({} unreadable) in {:.2?}",
        scan.phase(),
        format_size(top.bytes),
        progress.files,
        progress.folders,
        top.unreadable_count,
        scan.duration().unwrap_or_default(),
    );
    println!("Largest files:");
    for item in tree.largest_files(Tree::ROOT, 10) {
        println!(
            "  {:>10}  {}",
            format_size(tree.item_bytes(item)),
            tree.item_path(item).display()
        );
    }
    println!("Largest folders:");
    for dir in tree.largest_folders(Tree::ROOT, 10) {
        println!(
            "  {:>10}  {}",
            format_size(tree.dir(dir).bytes),
            tree.path_of(dir).display()
        );
    }
}
