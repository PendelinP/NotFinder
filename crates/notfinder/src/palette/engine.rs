//! The searches behind the palette and the results tab, run on a
//! background thread: fuzzy (index or Spotlight), operators, path
//! browsing (specs 30 §4, §8; 31 §5; 40 F19).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::{Local, NaiveDate};
use gpui::App;
use nf_search::browse::{self, Browse};
use nf_search::index::build::{build, BuildLimits};
use nf_search::operators::{operator_search, Candidates, Limits};
use nf_search::tags::{self, TaggedItem};
use nf_search::{
    spotlight, FrecencySnapshot, Index, ParsedQuery, PALETTE_LIMIT, RESULTS_TAB_LIMIT,
};

use super::rows::Row;

/// Everything a search needs, captured on the main thread.
#[derive(Clone)]
pub struct Inputs {
    pub index: Option<Arc<Index>>,
    pub frecency: FrecencySnapshot,
    /// The folder the index covers (normally home).
    pub home: PathBuf,
    pub today: NaiveDate,
}

impl Inputs {
    pub fn capture(cx: &App) -> Inputs {
        let home = super::index_service::index_root();
        Inputs {
            index: super::index_service::current(cx),
            frecency: super::visits::snapshot(&home, cx),
            home,
            today: Local::now().date_naive(),
        }
    }
}

/// A path with the home folder shown as `~`.
pub fn friendly(path: &Path) -> String {
    nf_core::places::abbreviate_home(path, &nf_core::places::home_dir())
}

/// Fuzzy file search: the index once built, Spotlight's name search
/// before that. Blocks.
pub fn fuzzy_rows(query: &str, inputs: &Inputs) -> Vec<Row> {
    match &inputs.index {
        Some(index) => nf_search::search(index, query, PALETTE_LIMIT, &inputs.frecency)
            .into_iter()
            .map(|hit| {
                let ix = hit.entry as usize;
                let path = index.abs_path(ix);
                let highlights = nf_search::highlight(index, ix, query);
                let mut row = Row::item(
                    path.clone(),
                    index.name(ix).to_string(),
                    path.display().to_string(),
                    index.is_dir(ix),
                );
                row.title_highlights = highlights.name;
                row.subtitle_highlights = highlights.path;
                row
            })
            .collect(),
        None => {
            let paths = spotlight::name_search(query, spotlight::MAX_LINES).unwrap_or_default();
            spotlight::rank_name_hits(paths, query, PALETTE_LIMIT)
                .into_iter()
                .map(|path| {
                    let name = nf_core::entry::display_name(&path);
                    let is_dir = path.is_dir();
                    Row::item(path.clone(), name, path.display().to_string(), is_dir)
                })
                .collect()
        }
    }
}

/// The hits of an operator query, best first. Blocks.
fn operator_hits(
    parsed: &ParsedQuery,
    inputs: &Inputs,
    limits: Limits,
) -> Vec<nf_search::operators::OperatorHit> {
    // Next to operators, fzf-style terms match names (spec 30 §4.5).
    let mut parsed = parsed.clone();
    parsed.take_name_syntax();
    let matcher = parsed.matcher(&Local);
    if parsed.content.is_some() && parsed.content_term().is_none() {
        // An empty term after trimming returns no hits.
        return Vec::new();
    }
    let ask = |query: String, max: usize| -> Vec<TaggedItem> {
        tags::items(&inputs.home, &query, max).unwrap_or_else(|e| {
            log::warn!("can't ask Spotlight for {query}: {e}");
            Vec::new()
        })
    };
    // The index knows neither contents nor tags.
    let candidates = if let Some(query) = parsed.spotlight_query() {
        let max = match parsed.tags.is_empty() {
            true => spotlight::MAX_LINES,
            false => tags::MAX_FILES,
        };
        Candidates::Spotlight(ask(query, max))
    } else {
        let Some(index) = &inputs.index else {
            return Vec::new();
        };
        let excluded = parsed.excluded_tags_query();
        let tagged = excluded.map(|query| ask(query, tags::MAX_FILES));
        Candidates::Index(index, tagged.unwrap_or_default())
    };
    operator_search(
        candidates,
        &matcher,
        parsed.needs_metadata(),
        limits,
        &crate::listing::media::read_meta_of,
    )
}

/// Operator search rows (spec 30 §4.5): subtitle with `~`, no highlights.
pub fn operator_rows(parsed: &ParsedQuery, inputs: &Inputs) -> Vec<Row> {
    operator_hits(parsed, inputs, Limits::PALETTE)
        .into_iter()
        .map(|hit| {
            let subtitle = friendly(&hit.path);
            Row::item(hit.path, hit.name, subtitle, hit.is_dir)
        })
        .collect()
}

/// Path browsing rows (spec 30 §4.2). Blocks.
pub fn browse_rows(base: &Path, partial: &str) -> Vec<Row> {
    match browse::browse(base, partial) {
        Browse::NotFound(base) => vec![Row::not_found(&base)],
        Browse::Rows(rows) => rows
            .into_iter()
            .map(|r| {
                Row::item(
                    r.path.clone(),
                    r.name,
                    r.path.display().to_string(),
                    r.is_dir,
                )
            })
            .collect(),
    }
}

/// Every hit of `query` for a results tab (capped at 2,000). Blocks.
pub fn all_hits(query: &str, inputs: &Inputs) -> Vec<PathBuf> {
    let query = query.trim();
    if query.is_empty() {
        return Vec::new();
    }
    let parsed = ParsedQuery::parse(query, inputs.today);
    if parsed.has_operator() {
        return operator_paths(&parsed, inputs);
    }
    match &inputs.index {
        Some(index) => nf_search::search(index, query, RESULTS_TAB_LIMIT, &inputs.frecency)
            .into_iter()
            .map(|hit| index.abs_path(hit.entry as usize))
            .collect(),
        None => {
            let paths = spotlight::name_search(query, spotlight::MAX_LINES).unwrap_or_default();
            spotlight::rank_name_hits(paths, query, RESULTS_TAB_LIMIT)
        }
    }
}

fn operator_paths(parsed: &ParsedQuery, inputs: &Inputs) -> Vec<PathBuf> {
    operator_hits(parsed, inputs, Limits::RESULTS_TAB)
        .into_iter()
        .map(|hit| hit.path)
        .collect()
}

/// Every hit of `query` in `folder` and its subfolders for a results tab
/// (a saved search, spec 40 F14), read from the disk now: the home index
/// may be a minute old and doesn't know other drives. Skips what the index
/// skips. Plain words match names, as in the filter such a search is mostly
/// saved from. Blocks.
pub fn hits_below(folder: &Path, query: &str) -> Vec<PathBuf> {
    let today = Local::now().date_naive();
    let query = query.trim();
    if query.is_empty() {
        return Vec::new();
    }
    let parsed = ParsedQuery::parse(query, today);
    // Spotlight answers `content:` and `tag:`.
    let walk = parsed.spotlight_query().is_none();
    let inputs = Inputs {
        index: walk.then(|| Arc::new(build(folder, BuildLimits::default()))),
        frecency: FrecencySnapshot::default(),
        home: folder.to_path_buf(),
        today,
    };
    operator_paths(&parsed, &inputs)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inputs(index: Index) -> Inputs {
        Inputs {
            home: index.home().to_path_buf(),
            index: Some(Arc::new(index)),
            frecency: FrecencySnapshot::default(),
            today: Local::now().date_naive(),
        }
    }

    #[test]
    fn fuzzy_rows_have_paths_and_highlights() {
        let index = Index::from_entries(Path::new("/Users/me"), &[("Docs/Report.pdf", false)]);
        let rows = fuzzy_rows("docs rep", &inputs(index));
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].title, "Report.pdf");
        assert_eq!(rows[0].subtitle, "/Users/me/Docs/Report.pdf");
        assert_eq!(rows[0].title_highlights, vec![0..3]);
        assert_eq!(rows[0].subtitle_highlights, vec![10..14]);
    }

    #[test]
    fn fzf_syntax_works_next_to_operators() {
        let index = Index::from_entries(
            Path::new("/Users/me"),
            &[
                ("Pics/IMG_1.jpg", false),
                ("Pics/my IMG_2.jpg", false),
                ("Pics/IMG_3 draft.jpg", false),
                ("Pics/IMG_4.png", false),
            ],
        );
        let inputs = inputs(index);
        let names = |query: &str| -> Vec<String> {
            all_hits(query, &inputs)
                .iter()
                .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
                .collect()
        };
        assert_eq!(names("^img ext:jpg !draft"), vec!["IMG_1.jpg"]);
        assert_eq!(names("\"my img\" ext:jpg"), vec!["my IMG_2.jpg"]);
    }

    #[test]
    fn in_limits_hits_to_folders() {
        let index = Index::from_entries(
            Path::new("/Users/me"),
            &[
                ("Work/Projects/report.pdf", false),
                ("Desktop/report.pdf", false),
                ("Work/report.pdf", false),
            ],
        );
        let inputs = inputs(index);
        let hits = |query: &str| -> Vec<String> {
            let mut hits: Vec<String> = all_hits(query, &inputs)
                .iter()
                .map(|p| p.display().to_string())
                .collect();
            hits.sort();
            hits
        };
        assert_eq!(
            hits("in:/Users/me/Work report"),
            vec![
                "/Users/me/Work/Projects/report.pdf",
                "/Users/me/Work/report.pdf"
            ]
        );
        assert_eq!(
            hits("in:projects ext:pdf"),
            vec!["/Users/me/Work/Projects/report.pdf"]
        );
        assert_eq!(
            hits("in:/Users/me/Work !in:projects report"),
            vec!["/Users/me/Work/report.pdf"]
        );
    }

    #[test]
    fn all_hits_are_not_limited_to_the_palette() {
        let names: Vec<String> = (0..100).map(|i| format!("d/note{i}.txt")).collect();
        let entries: Vec<(&str, bool)> = names.iter().map(|n| (n.as_str(), false)).collect();
        let index = Index::from_entries(Path::new("/Users/me"), &entries);
        let inputs = inputs(index);
        assert_eq!(all_hits("note", &inputs).len(), 100);
        assert_eq!(all_hits("ext:txt", &inputs).len(), 100);
        assert!(all_hits("  ", &inputs).is_empty());
        assert!(all_hits("content:\"\"", &inputs).is_empty());
    }

    #[test]
    fn hits_below_a_folder_come_from_the_disk() {
        let dir = crate::scripts::testdir::TestDir::new("search");
        let file = |rel: &str, len: usize| {
            let path = dir.path().join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, vec![0u8; len]).unwrap();
        };
        file("Garden/invoice roof.pdf", 10);
        file("Website/2026/Invoice.pdf", 4_000);
        file("Website/invoice.csv", 10);
        file("Website/roof plan.pdf", 10);
        file("Website/node_modules/invoice.pdf", 10);
        file("Website/.cache/invoice.pdf", 10);
        let hits = |query: &str| -> Vec<String> {
            let mut hits: Vec<String> = hits_below(dir.path(), query)
                .iter()
                .map(|p| p.strip_prefix(dir.path()).unwrap().display().to_string())
                .collect();
            hits.sort();
            hits
        };
        assert_eq!(
            hits("invoice ext:pdf"),
            ["Garden/invoice roof.pdf", "Website/2026/Invoice.pdf"]
        );
        assert_eq!(hits("ext:pdf size:>1k"), ["Website/2026/Invoice.pdf"]);
        // Plain words are looked for in the names, like in the filter.
        assert_eq!(hits("website"), ["Website"]);
        assert!(hits(" ").is_empty());
        assert!(hits_below(&dir.path().join("gone"), "invoice").is_empty());
    }

    #[test]
    fn missing_browse_base_is_one_inert_row() {
        let rows = browse_rows(Path::new("/nonexistent/notfinder"), "");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].title, "Path not found");
    }
}
