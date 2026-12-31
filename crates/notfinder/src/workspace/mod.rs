//! The main window's root view: title strip, sidebar | panes | right panel,
//! status bar, the toast column and an overlay layer (spec 10).
//!
//! Files: `layout.rs` (rendering), `actions.rs` (routing commands to the
//! active pane/tab/listing), `overlays.rs` (palette, dialogs, menus),
//! `compare.rs` (Compare Folders in the window), `session.rs` and `session_store.rs` (saving the tab layout), `windows.rs` (the open main windows,
//! front to back), `about.rs` (About panel).
//!
//! Extension points:
//! * Workspace-wide command handlers: `workspace/actions.rs`.
//! * Overlays (dialogs, palette, context menus): [`Workspace::show_overlay`].
//! * Right-hand panel (inspector / preview): [`Workspace::set_right_panel`].
//! * Toasts: `crate::notices::{show, show_sticky, show_error}`.

pub mod about;
mod actions;
mod chrome;
mod compare;
mod drop_stack;
pub mod external;
mod file_ops;
mod file_ops_create;
mod file_ops_menu;
mod file_ops_tags;
mod file_ops_transfer;
mod file_ops_trash;
mod fps;
mod go_to_folder;
mod layout;
pub mod overlays;
mod panes;
pub mod session;
pub mod session_store;
mod settings_tab;
mod trash_menu;
pub mod windows;

use gpui::{
    AnyView, App, AppContext, Context, Entity, FocusHandle, Focusable, Subscription, Window,
};

use crate::language::LanguageGlobal;
use crate::listing::Listing;
use crate::pane::tab::Tab;
use crate::pane::{Pane, PaneEvent, TabLocation};
use crate::search::saved::SavedSearches;
use crate::sidebar::{Sidebar, SidebarEvent};
use crate::status_bar::StatusBar;

pub struct Workspace {
    sidebar: Entity<Sidebar>,
    panes: Vec<Entity<Pane>>,
    active_pane: usize,
    status_bar: Entity<StatusBar>,
    overlay: Option<overlays::Overlay>,
    right_panel: Option<AnyView>,
    focus_handle: FocusHandle,
    _subscriptions: Vec<Subscription>,
    /// Split canvas, terminal bar, session saver (`chrome.rs`).
    chrome: chrome::ChromeState,
    /// The right-hand inspector (shows itself via `set_right_panel`).
    inspector: Entity<crate::inspector::Inspector>,
    /// Archives being opened, so one gesture extracts once.
    archive_opens: file_ops_create::ArchiveOpens,
}

impl Focusable for Workspace {
    fn focus_handle(&self, _cx: &gpui::App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Workspace {
    /// A main window's workspace: what `start` says it had, plus `location`
    /// (a folder handed over at launch, or the one a new window starts in)
    /// in a new tab.
    pub fn new(
        start: session_store::Start,
        location: Option<TabLocation>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let registered = windows::register(window, cx);
        let sidebar = cx.new(Sidebar::new);
        let status_bar = cx.new(|_| StatusBar::default());
        let sidebar_events = cx.subscribe_in(&sidebar, window, Self::on_sidebar_event);
        // The window title names them, and follows the language.
        let saved_searches = cx.observe_global_in::<SavedSearches>(window, |ws, window, cx| {
            ws.sync_title(window, cx);
        });
        let language = cx.observe_global_in::<LanguageGlobal>(window, |ws, window, cx| {
            ws.sync_title(window, cx);
        });
        let mut workspace = Workspace {
            sidebar,
            panes: Vec::new(),
            active_pane: 0,
            status_bar,
            overlay: None,
            right_panel: None,
            focus_handle: cx.focus_handle(),
            _subscriptions: vec![registered, sidebar_events, saved_searches, language],
            chrome: chrome::ChromeState::new(window, cx),
            inspector: {
                let workspace = cx.weak_entity();
                cx.new(|cx| crate::inspector::Inspector::new(workspace, cx))
            },
            archive_opens: Default::default(),
        };
        workspace.restore_session(start, location, window, cx);
        workspace
    }

    /// Add a pane to the canvas (split panes add a second one) and make it
    /// active.
    #[allow(dead_code)]
    pub fn add_pane(&mut self, pane: Entity<Pane>, window: &mut Window, cx: &mut Context<Self>) {
        self.insert_pane(self.panes.len(), pane, window, cx);
        self.activate_pane(self.panes.len() - 1, window, cx);
    }

    pub fn activate_pane(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.active_pane = index.min(self.panes.len() - 1);
        for (i, pane) in self.panes.clone().into_iter().enumerate() {
            pane.update(cx, |p, cx| p.set_is_active_pane(i == self.active_pane, cx));
        }
        self.sync_active(window, cx);
    }

    pub fn active_pane(&self) -> &Entity<Pane> {
        &self.panes[self.active_pane]
    }

    pub fn active_tab(&self, cx: &gpui::App) -> Entity<Tab> {
        self.active_pane().read(cx).active_tab().clone()
    }

    pub fn active_listing(&self, cx: &gpui::App) -> Option<Entity<Listing>> {
        self.active_pane().read(cx).active_listing(cx)
    }

    /// The inspector of this window.
    pub fn inspector(&self) -> &Entity<crate::inspector::Inspector> {
        &self.inspector
    }

    pub fn sidebar(&self) -> &Entity<Sidebar> {
        &self.sidebar
    }

    /// Show a view right of the panes (inspector / preview), or remove it.
    pub fn set_right_panel(&mut self, panel: Option<AnyView>, cx: &mut Context<Self>) {
        self.right_panel = panel;
        cx.notify();
    }

    /// Bring the sidebar highlight, status bar and window title in line with
    /// the active tab.
    fn sync_active(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let tab = self.active_tab(cx);
        let location = tab.read(cx).location().clone();
        let listing = tab.read(cx).listing().cloned();
        let disk_usage = tab.read(cx).disk_usage().cloned();
        let duplicates = tab.read(cx).duplicates().cloned();
        self.sidebar
            .update(cx, |s, cx| s.set_current(Some(location.clone()), cx));
        self.inspector.update(cx, |i, cx| {
            i.set_disk_usage(disk_usage, cx);
            i.set_duplicates(duplicates, cx);
            i.set_listing(listing.clone(), cx);
        });
        self.status_bar
            .update(cx, |s, cx| s.set_listing(listing, cx));
        self.sync_title(window, cx);
        self.sync_chrome(cx);
        self.sync_comparison(cx);
        cx.notify();
    }

    /// The window's title, which macOS shows in the Window menu.
    fn sync_title(&self, window: &mut Window, cx: &App) {
        let tab = self.active_tab(cx);
        window.set_window_title(&tab.read(cx).location().title_in(cx));
    }

    /// A one-line summary of the active pane for logs and the smoke test.
    pub fn debug_state(&self, cx: &gpui::App) -> String {
        let pane = self.active_pane().read(cx);
        let mut out = format!(
            "pane {}/{} tab {}/{} overlay={}",
            self.active_pane + 1,
            self.panes.len(),
            pane.active_index() + 1,
            pane.tab_count(),
            self.overlay.is_some()
        );
        let tab = pane.active_tab().read(cx);
        out.push_str(&format!(" at {:?}", tab.location()));
        if let Some(view) = tab.disk_usage() {
            out.push_str(&format!(" selected={:?}", view.read(cx).selected_paths()));
        }
        if let Some(view) = tab.duplicates() {
            let selected = view.read(cx).selected_paths();
            out.push_str(&format!(" duplicates selected={}", selected.len()));
        }
        if let Some(listing) = tab.listing() {
            let l = listing.read(cx);
            let selected = l.selection().sorted();
            out.push_str(&format!(
                " items={} selected={} focused={:?} sort={:?} view={:?}",
                l.len(),
                if selected.len() > 8 {
                    format!("{} items", selected.len())
                } else {
                    format!("{selected:?}")
                },
                l.focused_entry().map(|e| e.name.as_str()),
                l.sort(),
                l.view_mode(),
            ));
            if l.view_mode() == crate::listing::ViewMode::Icons {
                out.push_str(&format!(" icon_size={}", l.icon_size()));
            }
        }
        if let Some(comparison) = self.comparison(cx) {
            let state = comparison.read(cx).debug_state();
            out.push_str(&format!(" compare=[{state}]"));
        }
        if self.sidebar.read(cx).shows_drop_stack(cx) {
            out.push_str(" drop_stack=open");
        }
        if crate::terminal_bar::is_enabled(cx) {
            let terminal = self.chrome.terminal.read(cx).debug_state();
            out.push_str(&format!(" terminal=[{terminal}]"));
        }
        out
    }

    /// Developer tool: what the sidebar and each pane highlight for a file
    /// drag, left to right (`Sidebar::drop_highlight`,
    /// `Listing::drop_highlight`).
    pub fn drop_highlights(&self, cx: &gpui::App) -> Vec<String> {
        let panes = self.panes.iter().map(|pane| {
            let tab = pane.read(cx).active_tab().read(cx);
            tab.listing()
                .map_or("", |listing| listing.read(cx).drop_highlight(cx))
                .to_string()
        });
        std::iter::once(self.sidebar.read(cx).drop_highlight(cx))
            .chain(panes)
            .collect()
    }

    fn on_sidebar_event(
        &mut self,
        _sidebar: &Entity<Sidebar>,
        event: &SidebarEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            SidebarEvent::Navigate(location) => {
                let location = location.clone();
                self.active_tab(cx)
                    .update(cx, |tab, cx| tab.navigate(location, None, cx));
                self.active_pane().read(cx).focus_active(window, cx);
            }
            SidebarEvent::OpenFile(path) if crate::smart_folders::location(path).is_some() => {
                self.active_tab(cx).update(cx, |tab, cx| {
                    tab.navigate(TabLocation::SmartFolder(path.clone()), None, cx)
                });
                self.active_pane().read(cx).focus_active(window, cx);
            }
            SidebarEvent::OpenFile(path) => {
                let path = path.clone();
                let open = cx
                    .background_executor()
                    .spawn(async move { nf_macos::open_path(&path) });
                cx.spawn(async move |_, cx| {
                    if let Err(e) = open.await {
                        cx.update(|cx| crate::notices::show_error(cx, e.to_string()))
                            .ok();
                    }
                })
                .detach();
            }
            SidebarEvent::ContextMenu { position, target } => {
                let entries = crate::sidebar::menus::entries(target, cx);
                self.show_menu(entries, *position, window, cx);
            }
            SidebarEvent::Eject { name, path } => {
                // Later: it reads every window's workspace, this one too.
                let (name, path) = (name.clone(), path.clone());
                cx.defer(move |cx| crate::sidebar::eject::eject(name, path, cx));
            }
        }
    }

    fn on_pane_event(
        &mut self,
        pane: &Entity<Pane>,
        event: &PaneEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let index = self.panes.iter().position(|p| p == pane);
        match event {
            PaneEvent::Activated => {
                if let Some(index) = index.filter(|&i| i != self.active_pane) {
                    self.activate_pane(index, window, cx);
                }
            }
            PaneEvent::LocationChanged if index == Some(self.active_pane) => {
                self.sync_active(window, cx)
            }
            PaneEvent::LocationChanged => self.sync_comparison(cx),
            PaneEvent::ContentChanged => {}
            PaneEvent::ContextMenu { position, item } => {
                self.show_file_menu(pane, *position, *item, window, cx);
            }
            PaneEvent::OpenArchive(archive) => {
                let origin = pane.read(cx).active_tab().downgrade();
                self.open_archive(archive.clone(), origin, cx);
            }
            other => self.on_chrome_pane_event(pane, other, window, cx),
        }
    }
}
