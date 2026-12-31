//! The in-place filter of a tab's listing (docs/specs/31-filter-and-query-
//! operators.md §1, §4): narrows the current folder live with free text
//! and operators; `content:` asks Spotlight, scoped to the folder.
//!
//! The filter only changes the display order (`Listing::order`), so every
//! view, selection operation and the status bar's selection summary work
//! on the filtered rows. The box itself is drawn by `filter_bar.rs`.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use chrono::Local;
use gpui::{AppContext, Context, Entity, Focusable, Subscription, Task, Window};
use nf_core::{Entry, SortKey};
use nf_i18n::tr;
use nf_search::{spotlight, Facts, ParsedQuery, QueryMatcher};

use super::Listing;
use crate::pane::location::SearchQuery;
use crate::pane::TabLocation;
use crate::search::saved::{Draft, SavedSearch, Scope, ToSave};
use crate::ui::{TextInput, TextInputEvent};

/// Placeholder that advertises the operators. Longer ones are cut off when
/// the folder has many items: the count beside it needs room, too.
const PLACEHOLDER: &str = "kind: ext: size: date: tag: content:";

/// What `content:` contributes to a filter.
#[derive(Clone, Debug, Default)]
enum ContentMatch {
    /// No `content:` term.
    #[default]
    None,
    /// Spotlight hasn't answered for the current term: nothing matches.
    Pending,
    /// Paths whose text contains the term.
    Hits(Arc<HashSet<PathBuf>>),
}

/// A compiled filter, cheap to clone into a background arrange.
#[derive(Clone, Debug, Default)]
pub struct FilterSpec {
    active: bool,
    has_operator: bool,
    matcher: QueryMatcher,
    content: ContentMatch,
}

impl FilterSpec {
    fn new(query: &str, content: ContentMatch) -> FilterSpec {
        if query.trim().is_empty() {
            return FilterSpec::default();
        }
        let parsed = ParsedQuery::parse(query, Local::now().date_naive());
        FilterSpec {
            active: true,
            has_operator: parsed.has_operator(),
            matcher: parsed.matcher(&Local),
            content,
        }
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    /// The filter has metadata operators (`duration:`, …, spec 40 F30):
    /// the listing reads every file's metadata.
    pub fn needs_media(&self) -> bool {
        self.matcher.needs_media()
    }

    /// The entries that match, whatever their order.
    pub fn matching(&self, entries: &[Entry]) -> Vec<u32> {
        let all = (0..entries.len() as u32).collect();
        self.apply(entries, all, SortKey::Name)
    }

    #[cfg(test)]
    pub fn by_name(query: &str) -> FilterSpec {
        FilterSpec::new(query, ContentMatch::None)
    }

    /// Keep the entries of `order` that match, ranked by name score when
    /// there is free text and no column sort (spec 31 §1 "Ordering").
    pub fn apply(&self, entries: &[Entry], order: Vec<u32>, sort: SortKey) -> Vec<u32> {
        if !self.active {
            return order;
        }
        let mut kept: Vec<(u32, i64)> = order
            .into_iter()
            .filter_map(|i| {
                let entry = &entries[i as usize];
                match &self.content {
                    ContentMatch::None => {}
                    ContentMatch::Pending => return None,
                    ContentMatch::Hits(hits) if !hits.contains(&entry.path) => return None,
                    ContentMatch::Hits(_) => {}
                }
                let facts = Facts {
                    name: &entry.name,
                    is_dir: entry.is_dir,
                    is_package: entry.is_package,
                    size: entry.size,
                    modified: entry.modified,
                    media: entry.media.as_deref(),
                    path: Some(&entry.path),
                    tags: &entry.tags,
                };
                self.matcher.score(&facts).map(|score| (i, score))
            })
            .collect();
        let ranks =
            self.matcher.has_free_text() && matches!(sort, SortKey::None | SortKey::Relevance);
        if ranks {
            kept.sort_by(|(a, sa), (b, sb)| {
                let (ea, eb) = (&entries[*a as usize], &entries[*b as usize]);
                sb.cmp(sa)
                    .then(eb.is_navigable_dir().cmp(&ea.is_navigable_dir()))
                    .then_with(|| ea.name.to_lowercase().cmp(&eb.name.to_lowercase()))
            });
        }
        kept.into_iter().map(|(i, _)| i).collect()
    }
}

/// The items below `folder` whose text contains `term`. Blocks.
fn hits_in(folder: &Path, term: &str) -> Vec<PathBuf> {
    let canonical = std::fs::canonicalize(folder).unwrap_or_else(|_| folder.to_path_buf());
    let hits = spotlight::content_search(&canonical, term, usize::MAX).unwrap_or_default();
    log::debug!(
        "content:{term:?} in {}: {} hits",
        canonical.display(),
        hits.len()
    );
    let reroot = |hit| spotlight::reroot(hit, folder, &canonical);
    hits.into_iter().map(reroot).collect()
}

/// The filter state of one listing.
#[derive(Default)]
pub(super) struct FilterState {
    /// The filter box is shown.
    pub open: bool,
    pub input: Option<Entity<TextInput>>,
    pub query: String,
    pub spec: Arc<FilterSpec>,
    content_term: Option<String>,
    content_hits: Option<Arc<HashSet<PathBuf>>>,
    content_generation: u64,
    content_task: Option<Task<()>>,
    /// Items listed before filtering (status bar).
    pub unfiltered_len: usize,
    /// Give the listing the keyboard on the next frame if nothing has it
    /// (the filter field went away during a navigation).
    pub refocus: bool,
    _input_events: Option<Subscription>,
}

impl FilterState {
    pub fn is_searching_content(&self) -> bool {
        self.content_term.is_some() && self.content_hits.is_none()
    }

    pub fn has_operator(&self) -> bool {
        self.spec.has_operator
    }

    fn content_match(&self) -> ContentMatch {
        match (&self.content_term, &self.content_hits) {
            (None, _) => ContentMatch::None,
            (Some(_), None) => ContentMatch::Pending,
            (Some(_), Some(hits)) => ContentMatch::Hits(hits.clone()),
        }
    }
}

impl Listing {
    /// Whether a filter query narrows the list.
    pub fn is_filtering(&self) -> bool {
        self.filter.spec.is_active()
    }

    /// The filter's query ("" when closed).
    #[allow(dead_code)] // saved searches, session
    pub fn filter_query(&self) -> &str {
        &self.filter.query
    }

    /// Items in the folder before filtering (the status bar's "N items").
    pub fn folder_len(&self) -> usize {
        if let Some(len) = self.compared_len() {
            len
        } else if self.is_filtering() {
            self.filter.unfiltered_len
        } else {
            self.order.len()
        }
    }

    /// Open the filter box and give it the keyboard; `typed` is appended
    /// (type-to-filter).
    pub fn open_filter(&mut self, typed: &str, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.location, TabLocation::Settings) {
            return;
        }
        let input = match &self.filter.input {
            Some(input) => input.clone(),
            None => {
                let input = cx.new(|cx| {
                    TextInput::new(cx)
                        .with_text(self.filter.query.clone())
                        .with_placeholder(tr(PLACEHOLDER))
                });
                self.filter._input_events =
                    Some(cx.subscribe_in(&input, window, Self::on_filter_input));
                self.filter.input = Some(input.clone());
                input
            }
        };
        self.filter.open = true;
        if !typed.is_empty() {
            input.update(cx, |i, cx| {
                let text = format!("{}{typed}", i.text());
                i.set_text(text, cx);
            });
        }
        window.focus(&input.focus_handle(cx));
        cx.notify();
    }

    /// Set the query (saved searches); opens the box with the caret at the
    /// end.
    pub fn set_filter_query(&mut self, query: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.open_filter("", window, cx);
        if let Some(input) = self.filter.input.clone() {
            input.update(cx, |i, cx| i.set_text(query, cx));
        }
        self.apply_filter_query(query.to_string(), cx);
    }

    fn on_filter_input(
        &mut self,
        input: &Entity<TextInput>,
        event: &TextInputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            TextInputEvent::Changed => {
                let text = input.read(cx).text().to_string();
                if text != self.filter.query {
                    self.apply_filter_query(text, cx);
                }
            }
            TextInputEvent::Submit => {
                // The focused match (after ↑/↓), else the top match.
                let target = self
                    .selection
                    .focused()
                    .or((!self.order.is_empty()).then_some(0));
                if let Some(ix) = target {
                    self.open_index(ix, cx);
                }
                self.close_filter(cx);
                window.focus(&self.focus_handle);
            }
            TextInputEvent::Cancel => {
                self.close_filter(cx);
                window.focus(&self.focus_handle);
            }
        }
    }

    fn apply_filter_query(&mut self, query: String, cx: &mut Context<Self>) {
        self.filter.query = query;
        // A new query starts at the top: Enter opens the top match until
        // ↑/↓ pick another one.
        self.selection.reset();
        self.update_content_search(cx);
        self.rebuild_filter(cx);
    }

    fn rebuild_filter(&mut self, cx: &mut Context<Self>) {
        let spec = FilterSpec::new(&self.filter.query, self.filter.content_match());
        self.filter.spec = Arc::new(spec);
        self.rearrange(cx);
        cx.notify();
    }

    /// Start, keep or drop the Spotlight content search (spec 31 §4).
    fn update_content_search(&mut self, cx: &mut Context<Self>) {
        let parsed = ParsedQuery::parse(&self.filter.query, Local::now().date_naive());
        let term = parsed
            .content
            .as_ref()
            .map(|_| parsed.content_term().unwrap_or_default());
        if term == self.filter.content_term {
            return;
        }
        self.search_contents(term, cx);
    }

    /// Ask Spotlight again: the folders to search in are other ones now.
    pub(super) fn search_contents_again(&mut self, cx: &mut Context<Self>) {
        if let Some(term) = self.filter.content_term.clone() {
            self.search_contents(Some(term), cx);
            self.rebuild_filter(cx);
        }
    }

    fn search_contents(&mut self, term: Option<String>, cx: &mut Context<Self>) {
        self.filter.content_term = term.clone();
        self.filter.content_hits = None;
        self.filter.content_generation += 1;
        self.filter.content_task = None;
        let Some(term) = term else {
            return;
        };
        if term.is_empty() {
            self.filter.content_hits = Some(Arc::default());
            return;
        }
        let mut folders = vec![match &self.location {
            TabLocation::Local(path) => path.clone(),
            _ => crate::palette::index_service::index_root(),
        }];
        // The filter concerns both compared folders (spec 44).
        folders.extend(self.compared.as_ref().map(|c| c.other.clone()));
        let generation = self.filter.content_generation;
        let search = cx.background_executor().spawn(async move {
            let hits = folders.iter().flat_map(|folder| hits_in(folder, &term));
            hits.collect::<HashSet<PathBuf>>()
        });
        self.filter.content_task = Some(cx.spawn(async move |this, cx| {
            let hits = search.await;
            this.update(cx, |this, cx| {
                if this.filter.content_generation == generation {
                    this.filter.content_hits = Some(Arc::new(hits));
                    this.rebuild_filter(cx);
                }
            })
            .ok();
        }));
    }

    /// Close and clear the filter (Esc, Enter).
    pub fn close_filter(&mut self, cx: &mut Context<Self>) {
        let was_active = self.is_filtering();
        self.clear_filter_state();
        if was_active {
            self.rearrange(cx);
        }
        cx.notify();
    }

    /// Forget the filter without re-arranging (navigation).
    pub(super) fn clear_filter_state(&mut self) {
        self.filter.open = false;
        self.filter.query.clear();
        self.filter.input = None;
        self.filter._input_events = None;
        self.filter.content_term = None;
        self.filter.content_hits = None;
        self.filter.content_task = None;
        self.filter.content_generation += 1;
        self.filter.spec = Arc::default();
        self.filter.refocus = true;
    }

    /// What Save Search would save: a local folder's filter, with the
    /// subfolders if they are listed, or the search of a results tab (spec 40 F14).
    pub fn search_to_save(&self) -> Option<ToSave> {
        if let TabLocation::SearchResults(SearchQuery {
            find: Some(handle), ..
        }) = &self.location
        {
            return Some(ToSave::Find(handle.clone()));
        }
        if let Some(search) = SavedSearch::of_results(&self.location) {
            return Some(ToSave::Query(Draft {
                folder: (search.scope == Scope::Subfolders).then_some(search.folder),
                query: search.query,
                scope: search.scope,
            }));
        }
        let folder = self.location.local_path()?;
        if self.filter.query.trim().is_empty() {
            return None;
        }
        Some(ToSave::Query(Draft {
            query: self.filter.query.clone(),
            folder: Some(folder.to_path_buf()),
            scope: match self.lists_subfolders() {
                true => Scope::Subfolders,
                false => Scope::Folder,
            },
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::SystemTime;

    fn entries() -> Vec<Entry> {
        let file = |name: &str, size| {
            let mut e = Entry::synthetic(name, false);
            e.size = Some(size);
            e.modified = Some(SystemTime::now());
            e
        };
        vec![
            file("report.pdf", 2_000_000),
            file("photo.png", 500_000),
            file("notes.txt", 1_000),
            Entry::synthetic("Projects", true),
            file("archive.zip", 50_000_000),
            Entry::synthetic("Documents", true),
            file("doc-notes.md", 10),
        ]
    }

    fn names(spec: &FilterSpec, sort: SortKey) -> Vec<String> {
        let entries = entries();
        let order: Vec<u32> = (0..entries.len() as u32).collect();
        spec.apply(&entries, order, sort)
            .into_iter()
            .map(|i| entries[i as usize].name.clone())
            .collect()
    }

    #[test]
    fn inactive_keeps_everything() {
        let spec = FilterSpec::new("  ", ContentMatch::None);
        assert!(!spec.is_active());
        assert_eq!(names(&spec, SortKey::None).len(), 7);
    }

    #[test]
    fn operators_keep_list_order() {
        let spec = FilterSpec::new("size:>1mb", ContentMatch::None);
        assert_eq!(
            names(&spec, SortKey::None),
            vec!["report.pdf", "archive.zip"]
        );
    }

    #[test]
    fn free_text_ranks_unless_sorted() {
        let spec = FilterSpec::new("doc", ContentMatch::None);
        // "Documents" (prefix) before "doc-notes.md" (prefix, longer name).
        assert_eq!(
            names(&spec, SortKey::None),
            vec!["Documents", "doc-notes.md"]
        );
        assert_eq!(
            names(&spec, SortKey::Name),
            vec!["Documents", "doc-notes.md"]
        );
        let spec = FilterSpec::new("notes", ContentMatch::None);
        assert_eq!(
            names(&spec, SortKey::None),
            vec!["notes.txt", "doc-notes.md"]
        );
        assert_eq!(
            names(&spec, SortKey::Name),
            vec!["notes.txt", "doc-notes.md"]
        );
    }

    #[test]
    fn content_pending_shows_nothing_then_hits() {
        let spec = FilterSpec::new("content:invoice", ContentMatch::Pending);
        assert!(names(&spec, SortKey::None).is_empty());
        let hits: HashSet<PathBuf> = [PathBuf::from("/notes.txt")].into_iter().collect();
        let spec = FilterSpec::new("content:invoice", ContentMatch::Hits(Arc::new(hits)));
        assert_eq!(names(&spec, SortKey::None), vec!["notes.txt"]);
    }

    #[test]
    fn tags_of_the_entries() {
        use nf_core::tags::Tag;
        let mut entries = entries();
        let (red, client) = (Tag::new("Red", 6), Tag::new("Client A", 0));
        entries[0].tags = vec![client.clone(), red.clone()];
        entries[2].tags = vec![red];
        entries[3].tags = vec![client];
        let names = |query: &str| -> Vec<String> {
            let order = (0..entries.len() as u32).collect();
            FilterSpec::new(query, ContentMatch::None)
                .apply(&entries, order, SortKey::Name)
                .into_iter()
                .map(|i| entries[i as usize].name.clone())
                .collect()
        };
        assert_eq!(names("tag:red"), ["report.pdf", "notes.txt"]);
        assert_eq!(names("tag:\"client a\""), ["report.pdf", "Projects"]);
        assert_eq!(names("tag:red tag:client*"), ["report.pdf"]);
        assert_eq!(names("!tag:red tag:*"), ["Projects"]);
        assert_eq!(names("tag:red ext:pdf rep"), ["report.pdf"]);
        assert_eq!(names("!tag:* ext:md"), ["doc-notes.md"]);
    }
}
