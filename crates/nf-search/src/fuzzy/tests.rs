//! Acceptance examples of spec 30 §14 on synthetic indexes.

use std::collections::HashMap;
use std::path::Path;

use super::*;

const HOME: &str = "/Users/me";

fn index(entries: &[(&str, bool)]) -> Index {
    Index::from_entries(Path::new(HOME), entries)
}

fn files(paths: &[&str]) -> Index {
    let entries: Vec<(&str, bool)> = paths.iter().map(|p| (*p, false)).collect();
    index(&entries)
}

fn run(index: &Index, query: &str) -> Vec<String> {
    run_with(index, query, &FrecencySnapshot::default())
}

fn run_with(index: &Index, query: &str, frecency: &FrecencySnapshot) -> Vec<String> {
    search(index, query, PALETTE_LIMIT, frecency)
        .into_iter()
        .map(|hit| index.rel(hit.entry as usize).to_string())
        .collect()
}

#[test]
fn terms_in_any_order() {
    let idx = files(&[
        "Code/app/src/lib.rs",
        "Code/other/lib.rs",
        "Code/app/README.md",
    ]);
    for query in ["lib app", "app lib", "src ap lib"] {
        assert_eq!(run(&idx, query), vec!["Code/app/src/lib.rs"], "{query}");
    }
}

#[test]
fn name_tier_beats_depth() {
    let idx = files(&["x/y/z/plan/todo.txt", "deep/er/still/plan.txt"]);
    assert_eq!(run(&idx, "plan")[0], "deep/er/still/plan.txt");
    assert_eq!(run(&idx, "plan todo"), vec!["x/y/z/plan/todo.txt"]);
}

#[test]
fn quoted_phrases_match_exactly() {
    let idx = files(&[
        "Docs/annual report 2026.pdf",
        "Docs/report annual.pdf",
        "Docs/annual-report.pdf",
    ]);
    assert_eq!(
        run(&idx, "\"annual report\""),
        vec!["Docs/annual report 2026.pdf"]
    );
    assert_eq!(run(&idx, "annual !\"annual report\"").len(), 2);
}

#[test]
fn fzf_syntax() {
    let idx = files(&["w/notes.md", "w/notes.txt", "w/old-notes.md", "old/todo.md"]);
    let sorted = |mut v: Vec<String>| {
        v.sort();
        v
    };
    assert_eq!(
        sorted(run(&idx, "notes !old")),
        vec!["w/notes.md", "w/notes.txt"]
    );
    assert_eq!(
        sorted(run(&idx, "^notes")),
        vec!["w/notes.md", "w/notes.txt"]
    );
    assert_eq!(
        sorted(run(&idx, "notes md$")),
        vec!["w/notes.md", "w/old-notes.md"]
    );
    assert_eq!(run(&idx, "'d-no"), vec!["w/old-notes.md"]);
    assert!(run(&idx, "!old").is_empty());
}

#[test]
fn diacritics() {
    let idx = index(&[
        ("Docs/cafe\u{301}.txt", false),
        ("Docs/Me\u{301}xico", true),
        ("Docs/other.txt", false),
    ]);
    for query in ["caf\u{e9}", "CAF\u{c9}", "cafe\u{301}", "cafe"] {
        assert_eq!(run(&idx, query)[0], "Docs/cafe\u{301}.txt", "{query:?}");
    }
    assert_eq!(run(&idx, "m\u{e9}x")[0], "Docs/Me\u{301}xico");
}

#[test]
fn stem_and_exact_names() {
    let idx = index(&[
        ("x/plan-final.pdf", false),
        ("x/y/plan.pdf", false),
        ("x/plans", true),
    ]);
    let hits = run(&idx, "plan");
    assert_eq!(hits[0], "x/y/plan.pdf");
    assert_eq!(run(&idx, "plans")[0], "x/plans");
}

#[test]
fn report_stem_beats_shallower_prefix() {
    let idx = files(&["report-final.pdf", "a/b/c/d/report.pdf"]);
    assert_eq!(run(&idx, "report")[0], "a/b/c/d/report.pdf");
}

#[test]
fn typos() {
    let idx = index(&[
        ("Documents", true),
        ("Downloads", true),
        ("Music", true),
        ("Documents/a/DocumentSummary", false),
    ]);
    assert_eq!(run(&idx, "dcouments")[0], "Documents");
    assert_eq!(run(&idx, "dwnloads")[0], "Downloads");
    assert_eq!(run(&idx, "musc")[0], "Music");
    assert_eq!(run(&idx, "documnets")[0], "Documents");
}

#[test]
fn highlights() {
    let idx = files(&["Docs/Report.pdf"]);
    let h = highlight(&idx, 0, "rep");
    assert_eq!(h.name, vec![0..3]);
    assert!(h.path.is_empty());
    let h = highlight(&idx, 0, "docs rep");
    assert_eq!(h.name, vec![0..3]);
    // "/Users/me/" is 10 bytes; "Docs" follows.
    assert_eq!(h.path, vec![10..14]);
}

#[test]
fn highlight_maps_nfd_as_one_unit() {
    let idx = files(&["Docs/Cafe\u{301}.txt"]);
    let h = highlight(&idx, 0, "caf\u{e9}");
    assert_eq!(h.name, vec![0..6]);
}

#[test]
fn frecency_breaks_ties_only() {
    let idx = files(&["a/notes.txt", "b/notes.txt"]);
    let mut map = HashMap::new();
    map.insert("b".to_string(), 10.0);
    let frecency = FrecencySnapshot::from_map(map);
    assert_eq!(run(&idx, "notes")[0], "a/notes.txt");
    assert_eq!(run_with(&idx, "notes", &frecency)[0], "b/notes.txt");
    let plain = search(&idx, "notes", 40, &FrecencySnapshot::default())[0].score;
    let biased = search(&idx, "notes", 40, &frecency)[0].score;
    assert!(biased - plain <= 48);

    let idx = files(&["b/notes/x.txt", "a/notes.txt"]);
    let mut map = HashMap::new();
    map.insert("b".to_string(), 1e6);
    let frecency = FrecencySnapshot::from_map(map);
    assert_eq!(run_with(&idx, "notes", &frecency)[0], "a/notes.txt");
}

#[test]
fn tight_matches_only() {
    let idx = files(&[
        "Books/f the long story of in nowhere dust and every rare 2nd edition.pdf",
        "Documents/Projects/finder2/src/main.rs",
    ]);
    assert_eq!(
        run(&idx, "finder2 main.rs"),
        vec!["Documents/Projects/finder2/src/main.rs"]
    );
    let idx = index(&[("finder2", true), ("x/other", true)]);
    assert_eq!(run(&idx, "fndr2"), vec!["finder2"]);
}

#[test]
fn path_shaped_term() {
    let idx = index(&[
        ("work", true),
        ("work/app", true),
        ("work/app/src", true),
        ("work/app/src/main.rs", false),
        ("other/src", true),
    ]);
    assert_eq!(run(&idx, "work/app/src")[0], "work/app/src");
}

#[test]
fn name_match_beats_folder_match() {
    let idx = files(&["notes/a/b/c/x.txt", "deep/1/2/3/4/5/notes.txt"]);
    assert_eq!(run(&idx, "notes")[0], "deep/1/2/3/4/5/notes.txt");
}

#[test]
fn limit_and_order_are_deterministic() {
    let paths: Vec<String> = (0..10_000)
        .map(|i| format!("dir{}/file{i}.txt", i % 7))
        .collect();
    let entries: Vec<(&str, bool)> = paths.iter().map(|p| (p.as_str(), false)).collect();
    let idx = index(&entries);
    let a = search(&idx, "file1", 40, &FrecencySnapshot::default());
    let b = search(&idx, "file1", 40, &FrecencySnapshot::default());
    assert_eq!(a.len(), 40);
    assert_eq!(a, b);
    assert_eq!(idx.rel(a[0].entry as usize), "dir1/file1.txt");
}
