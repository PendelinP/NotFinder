//! One tab: a location, its back/forward history and its content view
//! (spec 11 "Tab model", "Per-tab history").

use gpui::{
    div, prelude::*, AnyView, App, Context, Entity, EventEmitter, Focusable, IntoElement, Pixels,
    Point, Render, ScrollHandle, Subscription, Window,
};
use nf_i18n::tf;

use std::cell::RefCell;
use std::rc::Rc;

use super::content::{content_for, TabContent};
use super::history::History;
use super::location::TabLocation;
use super::path_editor::PathEditor;
use super::toolbar::CompareButton;
use crate::disk_usage::{DiskUsageEvent, DiskUsageView};
use crate::duplicates::{DuplicatesEvent, DuplicatesView};
use crate::folder_views::FolderView;
use crate::listing::{Listing, ListingEvent, LoadState};
use crate::ui::MenuEntry;
use nf_core::ListError;

/// A place in the history, with the item that was focused there.
#[derive(Clone)]
struct Visit {
    location: TabLocation,
    focused: Option<String>,
}

pub enum TabEvent {
    /// The tab now shows another location.
    LocationChanged,
    /// Its listing changed (selection, contents).
    ContentChanged,
    OpenInNewTab(TabLocation),
    OpenArchive(std::path::PathBuf),
    ContextMenu {
        position: Point<Pixels>,
        item: Option<usize>,
    },
    /// Right-click on the path bar (spec 14).
    PathBarMenu {
        position: Point<Pixels>,
    },
    /// Click on the current folder's breadcrumb segment: actions for it.
    FolderActions {
        position: Point<Pixels>,
    },
    /// Show a menu the content built (disk usage, duplicates). Taken once.
    ShowMenu {
        entries: Rc<RefCell<Option<Vec<MenuEntry>>>>,
        position: Point<Pixels>,
    },
}

pub struct Tab {
    location: TabLocation,
    history: History<Visit>,
    content: TabContent,
    /// The deepest folder reached along the current path (breadcrumb tail).
    pub(super) deepest: TabLocation,
    /// The path bar's text field while the path is being edited.
    pub(super) path_editor: Option<PathEditor>,
    pub(super) breadcrumb_scroll: ScrollHandle,
    /// Frames in which the breadcrumb still scrolls to the current folder
    /// (the first layout of a new path needs a second pass).
    pub(super) crumb_reveal_frames: std::cell::Cell<u8>,
    /// How wide the breadcrumb was in the last frame.
    pub(super) crumb_width: std::cell::Cell<Pixels>,
    /// The current folder was listed once (so a later "not found" means it
    /// was deleted or unmounted while shown).
    listed_once: bool,
    /// The focus handle of content this tab just replaced (a listing
    /// turning into the disk usage view or back). The pane moves the focus
    /// to the new content if the old one had it.
    pub(super) replaced_focus: Option<gpui::FocusHandle>,
    /// The toolbar's Compare Folders button. The workspace sets it before
    /// each frame: it depends on both panes.
    pub compare_button: CompareButton,
    _subscription: Option<Subscription>,
}

impl EventEmitter<TabEvent> for Tab {}

impl Tab {
    pub fn new(location: TabLocation, cx: &mut Context<Self>) -> Self {
        let location = location.resolved(cx);
        let content = content_for(&location, cx);
        let subscription = Self::subscribe(&content, cx);
        let tab = Tab {
            deepest: location.clone(),
            location,
            history: History::default(),
            content,
            path_editor: None,
            breadcrumb_scroll: ScrollHandle::new(),
            crumb_reveal_frames: Default::default(),
            crumb_width: Default::default(),
            listed_once: false,
            replaced_focus: None,
            compare_button: CompareButton::Hidden,
            _subscription: subscription,
        };
        tab.reveal_current_crumb();
        tab
    }

    /// A new tab on `location` with its own `view` (session restore).
    pub fn restored(location: TabLocation, view: FolderView, cx: &mut Context<Self>) -> Self {
        let tab = Tab::new(location, cx);
        if let Some(listing) = tab.listing() {
            listing.update(cx, |l, cx| l.restore_tab_view(view, cx));
        }
        tab
    }

    fn set_content(&mut self, content: TabContent, cx: &mut Context<Self>) {
        self._subscription = Self::subscribe(&content, cx);
        self.content = content;
    }

    fn subscribe(content: &TabContent, cx: &mut Context<Self>) -> Option<Subscription> {
        match content {
            TabContent::Listing(listing) | TabContent::Find { listing, .. } => Some(cx.subscribe(
                listing,
                |tab, listing, event: &ListingEvent, cx| match event {
                    // Find Files keeps its tab: a folder opened from its
                    // hits gets a new one (spec 40 F32).
                    ListingEvent::Navigate { location, .. }
                        if matches!(tab.content, TabContent::Find { .. }) =>
                    {
                        cx.emit(TabEvent::OpenInNewTab(location.clone()))
                    }
                    ListingEvent::Navigate { location, reveal } => {
                        let (location, reveal) = (location.clone(), reveal.clone());
                        cx.defer_in_tab(move |tab, cx| tab.navigate(location, reveal, cx));
                    }
                    ListingEvent::OpenInNewTab(location) => {
                        cx.emit(TabEvent::OpenInNewTab(location.clone()))
                    }
                    ListingEvent::OpenArchive(path) => cx.emit(TabEvent::OpenArchive(path.clone())),
                    ListingEvent::ContextMenu { position, item } => {
                        cx.emit(TabEvent::ContextMenu {
                            position: *position,
                            item: *item,
                        })
                    }
                    ListingEvent::Changed => {
                        tab.check_folder_gone(&listing, cx);
                        cx.emit(TabEvent::ContentChanged)
                    }
                    // The comparison listens itself (spec 44).
                    ListingEvent::Compare(_) => {}
                },
            )),
            TabContent::DiskUsage(view) => Some(cx.subscribe(
                view,
                |_, _, event: &DiskUsageEvent, cx| match event {
                    DiskUsageEvent::Navigate { location, reveal } => {
                        let (location, reveal) = (location.clone(), reveal.clone());
                        cx.defer_in_tab(move |tab, cx| tab.navigate(location, reveal, cx));
                    }
                    DiskUsageEvent::OpenInNewTab(location) => {
                        cx.emit(TabEvent::OpenInNewTab(location.clone()))
                    }
                    DiskUsageEvent::SelectionChanged => cx.emit(TabEvent::ContentChanged),
                    DiskUsageEvent::ShowMenu { entries, position } => cx.emit(TabEvent::ShowMenu {
                        entries: entries.clone(),
                        position: *position,
                    }),
                },
            )),
            TabContent::Duplicates(view) => Some(cx.subscribe(
                view,
                |_, _, event: &DuplicatesEvent, cx| match event {
                    DuplicatesEvent::Navigate { location, reveal } => {
                        let (location, reveal) = (location.clone(), reveal.clone());
                        cx.defer_in_tab(move |tab, cx| tab.navigate(location, reveal, cx));
                    }
                    DuplicatesEvent::SelectionChanged => cx.emit(TabEvent::ContentChanged),
                    DuplicatesEvent::ShowMenu { entries, position } => {
                        cx.emit(TabEvent::ShowMenu {
                            entries: entries.clone(),
                            position: *position,
                        })
                    }
                },
            )),
            TabContent::View(_) => None,
        }
    }

    pub fn location(&self) -> &TabLocation {
        &self.location
    }

    pub fn listing(&self) -> Option<&Entity<Listing>> {
        match &self.content {
            TabContent::Listing(listing) | TabContent::Find { listing, .. } => Some(listing),
            _ => None,
        }
    }

    /// The listing shows an error instead of files.
    pub fn has_failed(&self, cx: &App) -> bool {
        let failed = |l: &Entity<Listing>| matches!(l.read(cx).state(), LoadState::Failed(_));
        self.listing().is_some_and(failed)
    }

    /// The disk usage view, when the tab shows one (spec 40 F28).
    pub fn disk_usage(&self) -> Option<&Entity<DiskUsageView>> {
        match &self.content {
            TabContent::DiskUsage(view) => Some(view),
            _ => None,
        }
    }

    /// The duplicates view, when the tab shows one (spec 40 F29).
    pub fn duplicates(&self) -> Option<&Entity<DuplicatesView>> {
        match &self.content {
            TabContent::Duplicates(view) => Some(view),
            _ => None,
        }
    }

    /// The view to focus when the tab is shown.
    pub fn focus_handle(&self, cx: &gpui::App) -> Option<gpui::FocusHandle> {
        // Find Files: the file name field (spec 40 F32).
        if let TabContent::Find { view, .. } = &self.content {
            return Some(view.focus_handle(cx));
        }
        self.listing()
            .map(|l| l.focus_handle(cx))
            .or_else(|| self.disk_usage().map(|v| v.focus_handle(cx)))
            .or_else(|| self.duplicates().map(|v| v.focus_handle(cx)))
            .or_else(|| crate::settings::tab_focus_handle(&self.location, cx))
    }

    pub fn can_go_back(&self) -> bool {
        self.history.can_go_back()
    }

    pub fn can_go_forward(&self) -> bool {
        self.history.can_go_forward()
    }

    /// The folder this tab just came up from: the previous history entry,
    /// when it lies directly inside the current folder (spec 40 F21).
    pub fn came_up_from(&self) -> Option<TabLocation> {
        let previous = self.history.back_entries().last().map(|v| &v.location);
        super::trail::came_up_from(previous, &self.location)
    }

    /// Swipe left: up to the parent folder; at the top of Disk Usage, back
    /// to where it was opened from.
    pub fn swipe_up(&mut self, cx: &mut Context<Self>) {
        if super::trail::swipes_through_history(&self.location) {
            self.go_back_out_of_disk_usage(cx);
        } else {
            self.go_to_parent(cx);
        }
    }

    /// Back past every visit inside the Disk Usage scan shown, in one step.
    fn go_back_out_of_disk_usage(&mut self, cx: &mut Context<Self>) {
        let back: Vec<TabLocation> = self
            .history
            .back_entries()
            .iter()
            .map(|visit| visit.location.clone())
            .collect();
        let Some(steps) = super::trail::steps_back_out_of(&self.location, &back) else {
            return;
        };
        let mut visit = self.current_visit(cx);
        for _ in 0..steps {
            match self.history.back(visit) {
                Ok(previous) => visit = previous,
                Err(_) => return,
            }
        }
        self.show(visit.location, visit.focused, cx);
    }

    /// Swipe right: back down into the folder the tab came up from;
    /// Forward at the top of Disk Usage.
    pub fn go_back_down(&mut self, cx: &mut Context<Self>) {
        if self.came_up_from().is_some() {
            self.go_back(cx);
        } else if super::trail::swipes_through_history(&self.location) {
            self.go_forward(cx);
        }
    }

    /// When the folder shown is deleted or unmounted, go to its nearest
    /// existing ancestor and say so (spec 17).
    fn check_folder_gone(&mut self, listing: &Entity<Listing>, cx: &mut Context<Self>) {
        match listing.read(cx).state() {
            LoadState::Ready => self.listed_once = true,
            LoadState::Failed(ListError::NotFound) if self.listed_once => {
                self.listed_once = false;
                let Some(gone) = self.location.local_path().map(|p| p.to_path_buf()) else {
                    return;
                };
                let search = gone.clone();
                let ancestor = cx.background_executor().spawn(async move {
                    search
                        .ancestors()
                        .skip(1)
                        .find(|p| p.is_dir())
                        .map(|p| p.to_path_buf())
                });
                cx.spawn(async move |this, cx| {
                    let Some(ancestor) = ancestor.await else {
                        return;
                    };
                    this.update(cx, |tab, cx| {
                        if tab.location.local_path() != Some(gone.as_path()) {
                            return; // Navigated meanwhile.
                        }
                        let name = nf_core::entry::display_name(&gone);
                        crate::notices::show(
                            cx,
                            tf!("“{name}” is gone; showing the folder that held it"),
                        );
                        tab.navigate(TabLocation::Local(ancestor), None, cx);
                    })
                    .ok();
                })
                .detach();
            }
            _ => {}
        }
    }

    fn current_visit(&self, cx: &gpui::App) -> Visit {
        let focused = self
            .listing()
            .and_then(|l| l.read(cx).focused_entry().map(|e| e.name.clone()));
        Visit {
            location: self.location.clone(),
            focused,
        }
    }

    /// Go to `location` (a history entry). Navigating to the place already
    /// shown does nothing, except that a search runs again. `reveal` selects an item once it is listed.
    pub fn navigate(
        &mut self,
        location: TabLocation,
        reveal: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let location = location.resolved(cx);
        if location == self.location {
            if let (Some(name), Some(listing)) = (reveal, self.listing()) {
                listing.update(cx, |l, cx| l.reveal(name, cx));
            } else if let TabContent::Find { view, .. } = &self.content {
                view.update(cx, |view, cx| view.start(cx));
            } else if matches!(
                location,
                TabLocation::SearchResults(_) | TabLocation::SmartFolder(_)
            ) {
                // A click on the saved search shown: nothing watches its
                // folders, so look again.
                self.refresh(cx);
            }
            return;
        }
        if matches!(self.location, TabLocation::Remote(_)) {
            if location.local_path().is_some() {
                return crate::remote::leave_for_mac(cx.weak_entity(), location, cx);
            }
            if matches!(
                location,
                TabLocation::Recents
                    | TabLocation::Trash
                    | TabLocation::SearchResults(_)
                    | TabLocation::SmartFolder(_)
                    | TabLocation::DiskUsage(_)
                    | TabLocation::Duplicates(_)
            ) {
                return crate::remote::leave_for(self, location, cx);
            }
        }
        let visit = self.current_visit(cx);
        self.history.visit(visit);
        self.show(location, reveal, cx);
    }

    fn show(&mut self, location: TabLocation, reveal: Option<String>, cx: &mut Context<Self>) {
        match (&self.content, location.is_folder()) {
            (TabContent::Listing(listing), true) => {
                let target = location.clone();
                listing.update(cx, |l, cx| l.navigate(target, reveal, cx));
            }
            (TabContent::DiskUsage(view), _) if matches!(location, TabLocation::DiskUsage(_)) => {
                if let TabLocation::DiskUsage(place) = &location {
                    let place = place.clone();
                    view.update(cx, |v, cx| v.set_place(place, cx));
                }
            }
            _ => {
                let content = content_for(&location, cx);
                if let (TabContent::Listing(listing), Some(name)) = (&content, reveal) {
                    listing.update(cx, |l, cx| l.reveal(name, cx));
                }
                self.replaced_focus = self.focus_handle(cx);
                self.set_content(content, cx);
            }
        }
        self.deepest = super::trail::deepest_after(Some(&self.deepest), &location);
        self.location = location;
        self.listed_once = false;
        self.reveal_current_crumb();
        // Navigating by any means closes the path editor (spec 14).
        self.path_editor = None;
        cx.emit(TabEvent::LocationChanged);
        cx.notify();
    }

    /// Show `location` with a fresh history (a remote tab turning into a
    /// Mac tab, a server tab reaching its login folder). View mode and sort
    /// stay; selection is cleared.
    pub fn reset_to(&mut self, location: TabLocation, cx: &mut Context<Self>) {
        self.history = History::default();
        self.show(location, None, cx);
    }

    pub fn go_back(&mut self, cx: &mut Context<Self>) {
        let current = self.current_visit(cx);
        if let Ok(visit) = self.history.back(current) {
            self.show(visit.location, visit.focused, cx);
        }
    }

    pub fn go_forward(&mut self, cx: &mut Context<Self>) {
        let current = self.current_visit(cx);
        if let Ok(visit) = self.history.forward(current) {
            self.show(visit.location, visit.focused, cx);
        }
    }

    /// Whether there is an enclosing folder to go up to.
    pub fn can_go_to_parent(&self) -> bool {
        self.location.parent().is_some()
    }

    /// The folders this tab showed, the last one first.
    pub fn folders_before(&self) -> impl Iterator<Item = &std::path::Path> {
        let visits = self.history.back_entries().iter().rev();
        std::iter::once(&self.location)
            .chain(visits.map(|visit| &visit.location))
            .filter_map(TabLocation::local_path)
    }

    /// Enclosing folder, then select the folder you came from.
    pub fn go_to_parent(&mut self, cx: &mut Context<Self>) {
        if let Some(parent) = self.location.parent() {
            let reveal = self.location.name_in_parent();
            self.navigate(parent, reveal, cx);
        }
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        if let Some(listing) = self.listing() {
            listing.update(cx, |l, cx| l.refresh(cx));
        }
    }

    fn content_view(&self) -> AnyView {
        match &self.content {
            TabContent::Listing(listing) => listing.clone().into(),
            TabContent::DiskUsage(view) => view.clone().into(),
            TabContent::Duplicates(view) => view.clone().into(),
            TabContent::Find { view, .. } => view.clone().into(),
            TabContent::View(view) => view.clone(),
        }
    }
}

/// Defer work on the tab until the current event is handled (a listing
/// can't be updated while it is emitting).
trait DeferInTab {
    fn defer_in_tab(&mut self, f: impl FnOnce(&mut Tab, &mut Context<Tab>) + 'static);
}

impl DeferInTab for Context<'_, Tab> {
    fn defer_in_tab(&mut self, f: impl FnOnce(&mut Tab, &mut Context<Tab>) + 'static) {
        let tab = self.weak_entity();
        self.defer(move |cx| {
            tab.update(cx, f).ok();
        });
    }
}

impl Tab {
    /// Folders, search results, Recents, the Trash, disk usage and
    /// duplicates show the path bar (folders and results with the toolbar)
    /// under the tab strip; Settings doesn't.
    pub fn shows_path_bar(&self) -> bool {
        self.location.is_folder()
            || self.location.is_results()
            || matches!(
                self.location,
                TabLocation::DiskUsage(_) | TabLocation::Duplicates(_)
            )
    }
}

impl Render for Tab {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let show_path_bar = self.shows_path_bar();
        div()
            .size_full()
            .flex()
            .flex_col()
            .when(show_path_bar, |d| {
                d.child(super::path_bar::render(self, window, cx))
            })
            .children(super::trash_header::render(self, cx))
            .children(crate::compare::strip::render(self, cx))
            .child(div().flex_1().min_h_0().w_full().child(self.content_view()))
    }
}
