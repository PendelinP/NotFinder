//! The command palette (docs/specs/30-search-index-and-palette.md): a
//! floating search panel over the window. The trimmed query picks the mode
//! (§4): empty → commands, `/…` or `~…` → path browsing, operators →
//! operator search, anything else → fuzzy file search (index or Spotlight).
//!
//! Files: `rows.rs` (what is listed), `commands.rs` (built-in commands),
//! `engine.rs` (the searches, off the main thread), `keys.rs` (keys and
//! the ⌘K panel), `activate.rs` (what Enter and the actions do),
//! `render.rs`; services: `index_service.rs` (the file index),
//! `visits.rs` (frecency), `history.rs` (query history).
//!
//! Open and close it with the `palette::TogglePalette` / `Search` actions
//! (handled in `search/mod.rs`).

pub mod activate;
mod commands;
pub mod engine;
pub mod history;
pub mod index_service;
mod keys;
pub mod opacity_field;
mod render;
pub mod rows;
pub mod visits;

use std::path::PathBuf;
use std::time::Duration;

use futures::channel::mpsc::unbounded;
use futures::StreamExt;
use gpui::{
    App, AppContext, Context, DismissEvent, Entity, EventEmitter, FocusHandle, Focusable,
    ScrollHandle, Subscription, Task, WeakEntity, Window,
};
use nf_i18n::tr;
use nf_search::ParsedQuery;

use crate::ui::{TextInput, TextInputEvent};
use crate::workspace::Workspace;
pub use keys::fixed_keys;
use rows::Row;

/// Debounce for file searches (spec 30 §4.4).
const DEBOUNCE: Duration = Duration::from_millis(40);
/// How long an operator search runs before the palette says so.
const SAY_SEARCHING: Duration = Duration::from_millis(250);
/// How long path browsing may block a keystroke before going async.
const BROWSE_WAIT: Duration = Duration::from_millis(15);

/// Install the palette's services: the index (first build starts now),
/// the visit log and the query history.
pub fn init(cx: &mut App) {
    visits::init(cx);
    history::init(cx);
    opacity_field::init(cx);
    index_service::init(cx);
}

pub struct Palette {
    workspace: WeakEntity<Workspace>,
    input: Entity<TextInput>,
    /// The active tab's folder when the palette opened.
    current_folder: Option<PathBuf>,
    home: PathBuf,
    rows: Vec<Row>,
    selected: usize,
    scroll: ScrollHandle,
    /// The search for the current query takes a moment, and the palette
    /// says so.
    searching: bool,
    generation: u64,
    task: Option<Task<()>>,
    /// The ⌘K panel is open; `action_ix` is its highlight.
    actions_open: bool,
    action_ix: usize,
    /// The query the rows belong to.
    query: String,
    /// The text is being set from history (don't leave history navigation).
    recalling: bool,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<DismissEvent> for Palette {}

impl Focusable for Palette {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

impl Palette {
    /// A palette for the window of `workspace`. `target` pre-targets one
    /// folder with its actions panel open (spec 30 §2).
    pub fn new(
        workspace: WeakEntity<Workspace>,
        current_folder: Option<PathBuf>,
        target: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| {
            TextInput::new(cx).with_placeholder(tr("Type a path, or a file or folder name…"))
        });
        let input_events = cx.subscribe_in(&input, window, Self::on_input_event);
        let index_landed = cx.observe_global::<index_service::IndexService>(Self::on_index_changed);
        let keys = keys::intercept(cx.weak_entity(), cx);
        history::with(cx, |h| h.reset());
        let mut palette = Palette {
            workspace,
            input,
            current_folder,
            home: index_service::index_root(),
            rows: Vec::new(),
            selected: 0,
            scroll: ScrollHandle::new(),
            searching: false,
            generation: 0,
            task: None,
            actions_open: false,
            action_ix: 0,
            query: String::new(),
            recalling: false,
            _subscriptions: vec![input_events, index_landed, keys],
        };
        match target {
            Some(folder) => {
                let name = nf_core::entry::display_name(&folder);
                let subtitle = folder.display().to_string();
                palette.rows = vec![Row::item(folder, name, subtitle, true)];
                palette.actions_open = true;
            }
            None => palette.run_query(String::new(), cx),
        }
        palette
    }

    fn on_input_event(
        &mut self,
        _input: &Entity<TextInput>,
        event: &TextInputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            TextInputEvent::Changed => {
                if !std::mem::take(&mut self.recalling) {
                    history::with(cx, |h| h.reset());
                }
                self.actions_open = false;
                let text = self.input.read(cx).text().to_string();
                if text != self.query {
                    self.run_query(text, cx);
                }
            }
            TextInputEvent::Submit => self.on_enter(window, cx),
            TextInputEvent::Cancel => {
                if self.actions_open {
                    self.actions_open = false;
                    cx.notify();
                } else {
                    cx.emit(DismissEvent);
                }
            }
        }
    }

    /// A new index landed: re-run a non-empty query unless the user has
    /// moved off the first row or opened the ⌘K panel (spec 30 §1).
    fn on_index_changed(&mut self, cx: &mut Context<Self>) {
        if !self.query.trim().is_empty() && self.selected == 0 && !self.actions_open {
            let query = self.query.clone();
            self.run_query(query, cx);
        } else {
            cx.notify();
        }
    }

    fn set_rows(&mut self, rows: Vec<Row>, cx: &mut Context<Self>) {
        self.rows = rows;
        self.selected = 0;
        self.actions_open = false;
        self.scroll.scroll_to_item(0);
        log::debug!("{}", self.debug_state());
        cx.notify();
    }

    /// Run the search for `text` (spec 30 §4).
    fn run_query(&mut self, text: String, cx: &mut Context<Self>) {
        self.generation += 1;
        let generation = self.generation;
        self.query = text;
        self.searching = false;
        self.task = None;
        let query = self.query.trim().to_string();

        if query.is_empty() {
            let rows = match &self.current_folder {
                Some(folder) => vec![Row::command(
                    rows::Command::CopyCurrentDirectory,
                    folder.display().to_string(),
                )],
                None => Vec::new(),
            };
            self.set_rows(rows, cx);
            return;
        }

        if let Some((base, partial)) = nf_search::browse::parse(&query, &self.home) {
            let browse = cx
                .background_executor()
                .spawn(async move { engine::browse_rows(&base, &partial) });
            match cx
                .background_executor()
                .block_with_timeout(BROWSE_WAIT, browse)
            {
                Ok(rows) => self.set_rows(rows, cx),
                Err(browse) => {
                    self.task = Some(cx.spawn(async move |this, cx| {
                        let rows = browse.await;
                        this.update(cx, |this, cx| {
                            if this.generation == generation {
                                this.set_rows(rows, cx);
                            }
                        })
                        .ok();
                    }));
                }
            }
            return;
        }

        let inputs = engine::Inputs::capture(cx);
        let parsed = ParsedQuery::parse(&query, inputs.today);
        if parsed.has_operator() {
            return self.run_operators(parsed, inputs, cx);
        }
        // Commands show at once, above the (previous) file results.
        let commands = commands::matching(&query);
        let files: Vec<Row> = self.rows.drain(..).filter(|r| r.path.is_some()).collect();
        self.rows = commands.iter().cloned().chain(files).collect();
        self.selected = 0;
        cx.notify();

        self.task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(DEBOUNCE).await;
            let search = cx
                .background_executor()
                .spawn(async move { engine::fuzzy_rows(&query, &inputs) });
            let files = search.await;
            this.update(cx, |this, cx| {
                if this.generation == generation {
                    let rows = commands.into_iter().chain(files).collect();
                    this.set_rows(rows, cx);
                }
            })
            .ok();
        }));
    }

    /// Search with operators (spec 30 §4.5). `size:` and `date:` look at the
    /// files, which can take a moment: the first hits show meanwhile.
    fn run_operators(
        &mut self,
        parsed: ParsedQuery,
        inputs: engine::Inputs,
        cx: &mut Context<Self>,
    ) {
        // The list is cleared while the search runs.
        self.rows.clear();
        self.selected = 0;
        cx.notify();
        // Another query drops the task, which ends its search.
        self.task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(DEBOUNCE).await;
            let (sender, mut found) = unbounded();
            let _search = cx
                .background_executor()
                .spawn(async move { engine::operator_rows(&parsed, &inputs, &sender) });
            let say = cx.spawn({
                let this = this.clone();
                async move |cx| {
                    cx.background_executor().timer(SAY_SEARCHING).await;
                    this.update(cx, |this, cx| {
                        this.searching = true;
                        cx.notify();
                    })
                    .ok();
                }
            });
            let mut first = true;
            while let Some(rows) = found.next().await {
                let shown = this.update(cx, |this, cx| {
                    if std::mem::take(&mut first) {
                        this.set_rows(rows, cx);
                    } else {
                        this.add_rows(rows, cx);
                    }
                });
                if shown.is_err() {
                    return;
                }
            }
            drop(say);
            this.update(cx, |this, cx| {
                this.searching = false;
                cx.notify();
            })
            .ok();
        }));
    }

    /// More hits of the running search: `rows` starts with those there are,
    /// so the selection stays where it is.
    fn add_rows(&mut self, rows: Vec<Row>, cx: &mut Context<Self>) {
        self.rows = rows;
        self.selected = self.selected.min(self.rows.len().saturating_sub(1));
        log::debug!("{}", self.debug_state());
        cx.notify();
    }

    fn selected_row(&self) -> Option<&Row> {
        self.rows.get(self.selected)
    }

    /// Move the result selection (clamped) and keep it in view.
    fn move_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        if self.rows.is_empty() {
            return;
        }
        let last = self.rows.len() as isize - 1;
        self.selected = (self.selected as isize + delta).clamp(0, last) as usize;
        self.scroll.scroll_to_item(self.selected);
        cx.notify();
    }

    /// The query is a path being browsed (no "All results").
    fn is_path_query(&self) -> bool {
        let q = self.query.trim();
        q.starts_with('/') || q.starts_with('~')
    }

    /// One line for the debug log (smoke tests).
    fn debug_state(&self) -> String {
        format!(
            "palette query={:?} rows={} first={:?}",
            self.query,
            self.rows.len(),
            self.rows
                .iter()
                .take(5)
                .map(|r| r.title.as_str())
                .collect::<Vec<_>>()
        )
    }
}
