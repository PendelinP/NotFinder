//! The duplicates tab's view (spec 40 F29): the header and the list of
//! sets of one search.
//!
//! The selection is a set of copies. The workspace reads it for its file
//! commands (Move to Trash, Reveal, Copy Path) and the inspector shows the
//! focused copy. Copies that go to the Trash leave the search
//! (`store::note_removed`), and the view follows through the store.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use gpui::{
    div, prelude::*, App, Context, EventEmitter, FocusHandle, Focusable, IntoElement, KeyDownEvent,
    Modifiers, Pixels, Point, Render, ScrollStrategy, Subscription, Task, UniformListScrollHandle,
    Window,
};
use nf_core::duplicates::{DuplicateSet, Keep, Search};
use nf_core::Entry;

use super::rows::{lines_for, Line};
use super::store;
use crate::actions::duplicates::{KeepThisOne, SelectDuplicates, ShowCopyInFolder};
use crate::actions::file_ops::{Command, FileCommand};
use crate::pane::TabLocation;
use crate::theme::ActiveTheme;
use crate::ui::MenuEntry;

/// Progress is redrawn this often while a search runs.
const POLL: Duration = Duration::from_millis(250);

pub enum DuplicatesEvent {
    /// Show `location` in the tab (a copy's folder).
    Navigate {
        location: TabLocation,
        reveal: Option<String>,
    },
    /// Other copies are selected or focused.
    SelectionChanged,
    /// Show this menu at `position` (window coordinates). The entries are
    /// taken by whoever shows it.
    ShowMenu {
        entries: Rc<RefCell<Option<Vec<MenuEntry>>>>,
        position: Point<Pixels>,
    },
}

pub struct DuplicatesView {
    pub(super) root: PathBuf,
    pub(super) search: Arc<Search>,
    focus_handle: FocusHandle,
    /// The search's version the sets were taken from.
    seen_version: u64,
    /// The sets shown, the ones that free the most first.
    pub(super) sets: Vec<DuplicateSet>,
    /// The list's rows: each set's header, then its copies.
    pub(super) lines: Vec<Line>,
    pub(super) selected: BTreeSet<PathBuf>,
    /// The bytes the selected copies take.
    pub(super) selected_bytes: u64,
    /// The copy the keyboard and the inspector follow.
    pub(super) focused: Option<PathBuf>,
    /// Where a ⇧-click or ⇧-arrow range starts.
    anchor: Option<PathBuf>,
    pub(super) list_scroll: UniformListScrollHandle,
    /// The list's width in the last frame (which columns fit).
    pub(super) list_width: Rc<Cell<f32>>,
    poll: Option<Task<()>>,
    _observe: Subscription,
}

impl EventEmitter<DuplicatesEvent> for DuplicatesView {}

impl Focusable for DuplicatesView {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl DuplicatesView {
    pub fn new(root: PathBuf, cx: &mut Context<Self>) -> Self {
        let search = store::search_for(&root, cx);
        let observe = cx.observe_global::<store::Searches>(|this, cx| this.sync(cx));
        let mut view = DuplicatesView {
            root,
            search,
            focus_handle: cx.focus_handle(),
            seen_version: u64::MAX,
            sets: Vec::new(),
            lines: Vec::new(),
            selected: BTreeSet::new(),
            selected_bytes: 0,
            focused: None,
            anchor: None,
            list_scroll: UniformListScrollHandle::new(),
            list_width: Rc::default(),
            poll: None,
            _observe: observe,
        };
        view.sync(cx);
        view.start_polling(cx);
        view
    }

    /// Redraw now and then while the search runs.
    fn start_polling(&mut self, cx: &mut Context<Self>) {
        let search = self.search.clone();
        if !search.is_running() {
            self.poll = None;
            return;
        }
        self.poll = Some(cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(POLL).await;
            let running = search.is_running();
            let current = this
                .update(cx, |this, cx| {
                    let current = Arc::ptr_eq(&this.search, &search);
                    if current {
                        this.sync(cx);
                        cx.notify();
                    }
                    current
                })
                .unwrap_or(false);
            if !current || !running {
                break;
            }
        }));
    }

    /// Catch up with the search: the sets, the rows, the selection.
    fn sync(&mut self, cx: &mut Context<Self>) {
        let version = self.search.version();
        if version == self.seen_version {
            return;
        }
        self.seen_version = version;
        let mut sets = self.search.sets().clone();
        nf_core::duplicates::sort_sets(&mut sets);
        self.lines = lines_for(&sets);
        self.sets = sets;
        let present: HashSet<&Path> = self
            .sets
            .iter()
            .flat_map(|s| s.files.iter().map(|f| f.path.as_path()))
            .collect();
        let before = (self.selected.len(), self.focused.clone());
        self.selected.retain(|p| present.contains(p.as_path()));
        if self
            .focused
            .as_ref()
            .is_some_and(|p| !present.contains(p.as_path()))
        {
            self.focused = None;
        }
        if self
            .anchor
            .as_ref()
            .is_some_and(|p| !present.contains(p.as_path()))
        {
            self.anchor = None;
        }
        if (self.selected.len(), self.focused.clone()) != before {
            self.selection_changed(cx);
        } else {
            self.selected_bytes = self.bytes_of_selection();
        }
        cx.notify();
    }

    pub(super) fn search_again(&mut self, cx: &mut Context<Self>) {
        self.search = store::search_again(&self.root, cx);
        self.seen_version = u64::MAX;
        self.list_scroll.scroll_to_item(0, ScrollStrategy::Top);
        self.sync(cx);
        self.start_polling(cx);
    }

    pub(super) fn stop(&mut self, cx: &mut Context<Self>) {
        self.search.cancel();
        cx.notify();
    }

    // Selection.

    fn bytes_of_selection(&self) -> u64 {
        if self.selected.is_empty() {
            return 0;
        }
        self.sets
            .iter()
            .map(|s| {
                s.len
                    * s.files
                        .iter()
                        .filter(|f| self.selected.contains(&f.path))
                        .count() as u64
            })
            .sum()
    }

    fn selection_changed(&mut self, cx: &mut Context<Self>) {
        self.selected_bytes = self.bytes_of_selection();
        cx.emit(DuplicatesEvent::SelectionChanged);
        cx.notify();
    }

    /// The selected copies, in path order (the workspace's file commands
    /// act on them).
    pub fn selected_paths(&self) -> Vec<PathBuf> {
        self.selected.iter().cloned().collect()
    }

    /// The focused copy as a listing entry, for the inspector.
    pub fn selected_entry(&self) -> Option<Entry> {
        let path = self.focused.as_ref()?;
        self.sets.iter().find_map(|s| {
            s.files
                .iter()
                .find(|f| &f.path == path)
                .map(|f| entry_for(&f.path, s.len, f.modified))
        })
    }

    /// How many sets `targets` would leave without a copy, and the set's
    /// name when it is one (spec 40 F29 "Never every copy by accident").
    pub fn whole_sets(&self, targets: &[PathBuf]) -> (usize, Option<String>) {
        let targets: HashSet<PathBuf> = targets.iter().cloned().collect();
        let count = nf_core::duplicates::whole_sets(&self.sets, &targets);
        let name = (count == 1)
            .then(|| {
                self.sets
                    .iter()
                    .find(|s| s.files.iter().all(|f| targets.contains(&f.path)))
                    .map(DuplicateSet::name)
            })
            .flatten();
        (count, name)
    }

    /// The copy a row shows.
    pub(super) fn path_at(&self, line: usize) -> Option<&PathBuf> {
        match self.lines.get(line)? {
            Line::Copy { set, file } => Some(&self.sets[*set].files[*file].path),
            Line::Set(_) => None,
        }
    }

    fn line_of(&self, path: &Path) -> Option<usize> {
        (0..self.lines.len()).find(|&i| self.path_at(i).is_some_and(|p| p == path))
    }

    /// The copies from the row of `a` to the row of `b`, both included.
    fn copies_between(&self, a: &Path, b: &Path) -> Vec<PathBuf> {
        let (Some(a), Some(b)) = (self.line_of(a), self.line_of(b)) else {
            return vec![b.to_path_buf()];
        };
        (a.min(b)..=a.max(b))
            .filter_map(|i| self.path_at(i).cloned())
            .collect()
    }

    fn select_only(&mut self, path: PathBuf) {
        self.selected = BTreeSet::from([path.clone()]);
        self.focused = Some(path.clone());
        self.anchor = Some(path);
    }

    /// A click on a copy: alone, ⌘ adds or removes it, ⇧ selects the range
    /// from the last click.
    pub(super) fn click(&mut self, path: PathBuf, modifiers: Modifiers, cx: &mut Context<Self>) {
        if modifiers.platform {
            if !self.selected.remove(&path) {
                self.selected.insert(path.clone());
            }
            self.focused = Some(path.clone());
            self.anchor = Some(path);
        } else if modifiers.shift && self.anchor.is_some() {
            let anchor = self.anchor.clone().unwrap_or_else(|| path.clone());
            self.selected = self.copies_between(&anchor, &path).into_iter().collect();
            self.focused = Some(path);
        } else {
            self.select_only(path);
        }
        self.selection_changed(cx);
    }

    /// Select Duplicates: one copy of each set stays, the others are
    /// selected.
    fn select_duplicates(&mut self, keep: Keep, cx: &mut Context<Self>) {
        let paths = nf_core::duplicates::select_duplicates(&self.sets, keep);
        self.focused = paths.first().cloned();
        self.anchor = self.focused.clone();
        self.selected = paths.into_iter().collect();
        self.selection_changed(cx);
    }

    /// Keep This One: the other copies of its set are selected, nothing
    /// else.
    fn keep_this_one(&mut self, path: &Path, cx: &mut Context<Self>) {
        let Some(set) = self
            .sets
            .iter()
            .find(|s| s.files.iter().any(|f| f.path == path))
        else {
            return;
        };
        self.selected = set
            .files
            .iter()
            .filter(|f| f.path != path)
            .map(|f| f.path.clone())
            .collect();
        self.focused = self.selected.iter().next().cloned();
        self.anchor = self.focused.clone();
        self.selection_changed(cx);
    }

    fn clear_selection(&mut self, cx: &mut Context<Self>) {
        if !self.selected.is_empty() || self.focused.is_some() {
            self.selected.clear();
            self.focused = None;
            self.anchor = None;
            self.selection_changed(cx);
        }
    }

    // Commands.

    pub(super) fn open(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        window.dispatch_action(
            Box::new(FileCommand {
                command: Command::Open,
                targets: vec![path],
                anchor: None,
            }),
            cx,
        );
    }

    /// The header's Move to Trash: the selection, through the workspace
    /// (which asks first when every copy of a set would go).
    pub(super) fn trash_selection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus_handle);
        let targets = self.selected_paths();
        if targets.is_empty() {
            return;
        }
        window.dispatch_action(
            Box::new(FileCommand {
                command: Command::MoveToTrash,
                targets,
                anchor: None,
            }),
            cx,
        );
    }

    /// The right-click menu of the copy at `path`: a copy outside the
    /// selection is selected alone first.
    pub(super) fn show_menu(
        &mut self,
        path: PathBuf,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        if self.selected.contains(&path) {
            if self.focused.as_ref() != Some(&path) {
                self.focused = Some(path.clone());
                self.selection_changed(cx);
            }
        } else {
            self.select_only(path.clone());
            self.selection_changed(cx);
        }
        let entries = super::menu::copy_menu(&path, &self.selected_paths());
        cx.emit(DuplicatesEvent::ShowMenu {
            entries: Rc::new(RefCell::new(Some(entries))),
            position,
        });
    }

    /// The selection's menu, from the keyboard (Show Context Menu).
    pub fn show_selection_menu(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        if let Some(path) = self
            .focused
            .clone()
            .or_else(|| self.selected.iter().next().cloned())
        {
            self.show_menu(path, position, cx);
        }
    }

    /// The Select Duplicates menu under its button.
    pub(super) fn show_select_menu(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle);
        cx.emit(DuplicatesEvent::ShowMenu {
            entries: Rc::new(RefCell::new(Some(super::menu::select_menu()))),
            position,
        });
    }

    fn show_in_folder(&mut self, path: &Path, cx: &mut Context<Self>) {
        if let Some(parent) = path.parent() {
            cx.emit(DuplicatesEvent::Navigate {
                location: TabLocation::local(parent),
                reveal: path.file_name().map(|n| n.to_string_lossy().into_owned()),
            });
        }
    }

    /// ↑ / ↓ move the selection over the copies (⇧ extends it), Return
    /// opens the focused copy, Esc clears the selection.
    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keys = &event.keystroke;
        let m = keys.modifiers;
        if m.platform || m.control || m.alt || m.function {
            return;
        }
        match keys.key.as_str() {
            key @ ("down" | "up") => {
                let down = key == "down";
                let from = self.focused.as_ref().and_then(|p| self.line_of(p));
                let mut candidates: Box<dyn Iterator<Item = usize>> = match (from, down) {
                    (None, true) => Box::new(0..self.lines.len()),
                    (None, false) => Box::new((0..self.lines.len()).rev()),
                    (Some(i), true) => Box::new(i + 1..self.lines.len()),
                    (Some(i), false) => Box::new((0..i).rev()),
                };
                let Some(next) = candidates.find(|&i| self.path_at(i).is_some()) else {
                    cx.stop_propagation();
                    return;
                };
                let path = self.path_at(next).cloned().unwrap_or_default();
                if m.shift {
                    let anchor = self
                        .anchor
                        .clone()
                        .or_else(|| self.focused.clone())
                        .unwrap_or_else(|| path.clone());
                    self.selected = self.copies_between(&anchor, &path).into_iter().collect();
                    self.anchor = Some(anchor);
                    self.focused = Some(path);
                } else {
                    self.select_only(path);
                }
                // The header above the first copy stays in view.
                let (row, strategy) = if down {
                    (next, ScrollStrategy::Bottom)
                } else {
                    (next.saturating_sub(1), ScrollStrategy::Top)
                };
                self.list_scroll.scroll_to_item(row, strategy);
                self.selection_changed(cx);
                cx.stop_propagation();
            }
            "enter" if !m.shift => {
                if let Some(path) = self.focused.clone() {
                    self.open(path, window, cx);
                    cx.stop_propagation();
                }
            }
            "escape" if !self.selected.is_empty() => {
                self.clear_selection(cx);
                cx.stop_propagation();
            }
            _ => {}
        }
    }
}

/// Seconds since 1970 as a time (`None` for 0: unknown).
pub(super) fn time(secs: i64) -> Option<SystemTime> {
    (secs > 0).then(|| UNIX_EPOCH + Duration::from_secs(secs as u64))
}

/// A listing entry for a copy (no disk access).
pub(super) fn entry_for(path: &Path, len: u64, modified: i64) -> Entry {
    let name = nf_core::entry::display_name(path);
    Entry {
        kind: Arc::from(nf_core::kind::describe(&name, false, false)),
        is_hidden: name.starts_with('.'),
        name,
        path: path.to_path_buf(),
        is_dir: false,
        is_symlink: false,
        is_package: false,
        has_custom_icon: false,
        size: Some(len),
        modified: time(modified),
        created: None,
        added: None,
        last_opened: None,
        media: None,
        tags: Vec::new(),
        mode: 0o644,
    }
}

impl Render for DuplicatesView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        div()
            .id("duplicates")
            .key_context("Duplicates")
            .track_focus(&self.focus_handle)
            .size_full()
            .flex()
            .flex_col()
            .bg(theme.background)
            .text_color(theme.text)
            .on_key_down(cx.listener(Self::on_key))
            .on_action(
                cx.listener(|this, a: &SelectDuplicates, _, cx| this.select_duplicates(a.keep, cx)),
            )
            .on_action(cx.listener(|this, a: &KeepThisOne, _, cx| this.keep_this_one(&a.path, cx)))
            .on_action(
                cx.listener(|this, a: &ShowCopyInFolder, _, cx| this.show_in_folder(&a.path, cx)),
            )
            .child(super::header::render(self, window, cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(super::list::render(self, window, cx)),
            )
    }
}
