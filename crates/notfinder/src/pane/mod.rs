//! A pane: a tab strip and the active tab's content (spec 11). The canvas
//! holds one or two panes; the workspace moves tabs between them.
//!
//! Files: `tab.rs` (one tab), `location.rs` (what a tab shows),
//! `history.rs` (back/forward), `trail.rs` (breadcrumb tail, "came up
//! from"), `content.rs` (view per location kind), `tab_bar.rs`,
//! `path_bar.rs`, `path_editor.rs`, `toolbar.rs`, `trash_header.rs`
//! (chrome), `menus.rs` (tab and path bar menus as data), `split.rs` (split
//! canvas rules, drags).

mod content;
pub mod history;
pub mod location;
pub mod menus;
mod path_bar;
pub mod path_editor;
pub mod split;
pub mod tab;
mod tab_bar;
pub mod toolbar;
pub mod trail;
mod trash_header;

use gpui::{
    div, prelude::*, App, Context, Entity, EventEmitter, IntoElement, MouseButton, MouseDownEvent,
    NavigationDirection, Pixels, Point, Render, ScrollWheelEvent, Subscription, Window,
};

use crate::listing::swipe::{Swipe, SwipeDetector};
use crate::listing::Listing;
pub use location::{TabLocation, UsagePlace};
use split::TabDrag;
use tab::{Tab, TabEvent};

pub enum PaneEvent {
    /// The active tab changed or now shows another place.
    LocationChanged,
    /// The active tab's listing changed (selection, contents).
    ContentChanged,
    /// The user pressed the mouse inside the pane (or scrolled it).
    Activated,
    ContextMenu {
        position: Point<Pixels>,
        item: Option<usize>,
    },
    /// A local archive was opened in the active tab (spec 12).
    OpenArchive(std::path::PathBuf),
    /// A dragged tab was dropped on this pane's tab strip: insert it at
    /// `index` (`None`: after the last tab).
    TabDropped { drag: TabDrag, index: Option<usize> },
    /// Close the tab at `index` (its × button). The workspace decides:
    /// closing a pane's last tab closes the pane when the canvas is split.
    CloseTabRequested { index: usize },
    /// Right-click on the chip of the tab at `index`.
    TabMenu {
        position: Point<Pixels>,
        index: usize,
    },
    /// Right-click on the active tab's path bar.
    PathBarMenu { position: Point<Pixels> },
    /// Click on the current folder's breadcrumb segment.
    FolderActions { position: Point<Pixels> },
    /// The active tab's view asks for this menu (the disk usage view).
    ShowMenu {
        entries: std::rc::Rc<std::cell::RefCell<Option<Vec<crate::ui::MenuEntry>>>>,
        position: Point<Pixels>,
    },
}

struct TabSlot {
    tab: Entity<Tab>,
    _subscription: Subscription,
}

pub struct Pane {
    tabs: Vec<TabSlot>,
    active: usize,
    /// Whether this is the window's active pane (highlights its tab chip).
    is_active_pane: bool,
    swipe: SwipeDetector,
}

impl EventEmitter<PaneEvent> for Pane {}

impl Pane {
    pub fn new(location: TabLocation, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut pane = Pane::empty();
        pane.insert_tab(0, location, window, cx);
        pane
    }

    /// A pane holding existing tabs (a split, a restored session).
    pub fn with_tabs(
        tabs: Vec<Entity<Tab>>,
        active: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut pane = Pane::empty();
        for tab in tabs {
            let index = pane.tabs.len();
            pane.attach(index, tab, window, cx);
        }
        pane.activate(active, window, cx);
        pane
    }

    fn empty() -> Self {
        Pane {
            tabs: Vec::new(),
            active: 0,
            is_active_pane: true,
            swipe: SwipeDetector::default(),
        }
    }

    pub fn tabs(&self) -> impl Iterator<Item = &Entity<Tab>> {
        self.tabs.iter().map(|slot| &slot.tab)
    }

    pub fn tab_count(&self) -> usize {
        self.tabs.len()
    }

    pub fn active_index(&self) -> usize {
        self.active
    }

    pub fn active_tab(&self) -> &Entity<Tab> {
        &self.tabs[self.active].tab
    }

    pub fn active_listing(&self, cx: &gpui::App) -> Option<Entity<Listing>> {
        self.active_tab().read(cx).listing().cloned()
    }

    pub fn set_is_active_pane(&mut self, active: bool, cx: &mut Context<Self>) {
        self.is_active_pane = active;
        cx.notify();
    }

    /// Add a tab at `index` showing `location` and select it.
    pub fn insert_tab(
        &mut self,
        index: usize,
        location: TabLocation,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tab = cx.new(|cx| Tab::new(location, cx));
        self.insert_existing(index, tab, window, cx);
    }

    /// Add an existing tab (moved from another pane) at `index` and select it.
    pub fn insert_existing(
        &mut self,
        index: usize,
        tab: Entity<Tab>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let index = index.min(self.tabs.len());
        self.attach(index, tab, window, cx);
        self.activate(index, window, cx);
    }

    fn attach(
        &mut self,
        index: usize,
        tab: Entity<Tab>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let subscription =
            cx.subscribe_in(&tab, window, |this, tab, event: &TabEvent, window, cx| {
                let is_active = !this.tabs.is_empty() && this.active_tab() == tab;
                match event {
                    TabEvent::LocationChanged if is_active => {
                        // The tab may have a new listing (e.g. Settings → folder).
                        if let Some(listing) = tab.read(cx).listing().cloned() {
                            listing.update(cx, |l, cx| l.set_active(true, cx));
                        }
                        // New content (disk usage ↔ listing): keep the keyboard on it.
                        let replaced = tab.update(cx, |t, _| t.replaced_focus.take());
                        if replaced.is_some_and(|old| old.is_focused(window)) {
                            this.focus_active(window, cx);
                        }
                        cx.emit(PaneEvent::LocationChanged)
                    }
                    TabEvent::ContentChanged if is_active => cx.emit(PaneEvent::ContentChanged),
                    TabEvent::OpenInNewTab(location) => {
                        let index = this.active + 1;
                        this.insert_tab(index, location.clone(), window, cx);
                    }
                    TabEvent::OpenArchive(path) => cx.emit(PaneEvent::OpenArchive(path.clone())),
                    TabEvent::ContextMenu { position, item } => cx.emit(PaneEvent::ContextMenu {
                        position: *position,
                        item: *item,
                    }),
                    TabEvent::PathBarMenu { position } => cx.emit(PaneEvent::PathBarMenu {
                        position: *position,
                    }),
                    TabEvent::FolderActions { position } => cx.emit(PaneEvent::FolderActions {
                        position: *position,
                    }),
                    TabEvent::ShowMenu { entries, position } => cx.emit(PaneEvent::ShowMenu {
                        entries: entries.clone(),
                        position: *position,
                    }),
                    _ => {}
                }
                cx.notify();
            });
        self.tabs.insert(
            index,
            TabSlot {
                tab,
                _subscription: subscription,
            },
        );
    }

    /// New tab after the others, on the active tab's location.
    pub fn new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let location = self.new_tab_location(cx);
        self.insert_tab(self.tabs.len(), location, window, cx);
    }

    /// Where a new tab or window starts: in the active tab's folder, or at
    /// home when it shows something else.
    pub fn new_tab_location(&self, cx: &App) -> TabLocation {
        let location = self.active_tab().read(cx).location();
        if location.is_folder() {
            location.clone()
        } else {
            TabLocation::local(nf_core::places::home_dir())
        }
    }

    /// A new tab right after the tab at `index`, on the same folder (history,
    /// view and sort are not copied).
    pub fn duplicate_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(slot) = self.tabs.get(index) else {
            return;
        };
        let location = slot.tab.read(cx).location().clone();
        self.insert_tab(index + 1, location, window, cx);
    }

    /// Close the tab at `index`. Returns `false` if it is the pane's last tab
    /// (the caller decides what that means).
    pub fn close_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.tabs.len() <= 1 || index >= self.tabs.len() {
            return false;
        }
        self.take_tab(index, window, cx);
        true
    }

    /// Keep only the tab at `index`.
    pub fn close_other_tabs(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if index >= self.tabs.len() || self.tabs.len() < 2 {
            return;
        }
        let keep = self.tabs.remove(index);
        for slot in self.tabs.drain(..) {
            set_listing_active(&slot.tab, false, cx);
        }
        self.tabs.push(keep);
        self.activate(0, window, cx);
    }

    /// Remove the tab at `index` and hand it out (to move it elsewhere). The
    /// pane may be left without tabs; the caller must then remove it.
    pub fn take_tab(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Entity<Tab>> {
        if index >= self.tabs.len() {
            return None;
        }
        let slot = self.tabs.remove(index);
        set_listing_active(&slot.tab, false, cx);
        if self.tabs.is_empty() {
            self.active = 0;
        } else if index == self.active {
            // The tab that slides into its place, or the new last tab.
            self.activate(index.min(self.tabs.len() - 1), window, cx);
        } else {
            if index < self.active {
                self.active -= 1;
            }
            cx.notify();
        }
        Some(slot.tab)
    }

    /// Put `tab` in the place of the active one and hand that out: two panes
    /// exchange what they show (Swap Sides, spec 44). The caller moves the
    /// keyboard.
    pub fn replace_active(
        &mut self,
        tab: Entity<Tab>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<Tab> {
        self.attach(self.active, tab, window, cx);
        let old = self.tabs.remove(self.active + 1).tab;
        self.active_tab().read(cx).reveal_current_crumb();
        cx.emit(PaneEvent::LocationChanged);
        cx.notify();
        old
    }

    /// Move the tab at `from` to position `to` (the position of the chip it
    /// was dropped on) and select it.
    pub fn move_tab(
        &mut self,
        from: usize,
        to: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if from >= self.tabs.len() {
            return;
        }
        let slot = self.tabs.remove(from);
        let to = to.min(self.tabs.len());
        self.tabs.insert(to, slot);
        self.activate(to, window, cx);
    }

    /// Select the tab at `index` (`usize::MAX` = last) and focus it.
    pub fn activate(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.tabs.is_empty() {
            return;
        }
        let index = index.min(self.tabs.len() - 1);
        self.active = index;
        // The newly shown breadcrumb shows its current folder.
        self.tabs[index].tab.read(cx).reveal_current_crumb();
        // Only the active tab is watched (spec 17).
        let tabs: Vec<_> = self.tabs.iter().map(|slot| slot.tab.clone()).collect();
        for (i, tab) in tabs.iter().enumerate() {
            set_listing_active(tab, i == index, cx);
        }
        self.focus_active(window, cx);
        cx.emit(PaneEvent::LocationChanged);
        cx.notify();
    }

    /// Next (`1`) or previous (`-1`) tab, wrapping around.
    pub fn cycle(&mut self, delta: isize, window: &mut Window, cx: &mut Context<Self>) {
        let len = self.tabs.len() as isize;
        if len > 1 {
            let next = (self.active as isize + delta).rem_euclid(len) as usize;
            self.activate(next, window, cx);
        }
    }

    /// Give keyboard focus to the active tab's content.
    pub fn focus_active(&self, window: &mut Window, cx: &gpui::App) {
        if self.tabs.is_empty() {
            return;
        }
        if let Some(handle) = self.active_tab().read(cx).focus_handle(cx) {
            window.focus(&handle);
        }
    }

    /// Scrolling makes the pane active, and a two-finger swipe navigates
    /// (spec 40 F21).
    fn on_scroll(&mut self, event: &ScrollWheelEvent, _: &mut Window, cx: &mut Context<Self>) {
        if !self.is_active_pane {
            cx.emit(PaneEvent::Activated);
        }
        let Some(swipe) = self.swipe.feed(event) else {
            return;
        };
        if self.tabs.is_empty() {
            return;
        }
        cx.emit(PaneEvent::Activated);
        let tab = self.active_tab().clone();
        tab.update(cx, |tab, cx| match swipe {
            Swipe::Left => tab.swipe_up(cx),
            Swipe::Right => tab.go_back_down(cx),
        });
    }

    /// The back and forward buttons of a mouse move through the active
    /// tab's history, like the path bar's arrows (spec 11). GPUI also
    /// reports true swipe gestures as these buttons: some mice send them.
    pub fn on_history_button(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let MouseButton::Navigate(direction) = event.button else {
            return;
        };
        // The workspace handles presses outside the panes: not this one too.
        cx.stop_propagation();
        if self.tabs.is_empty() {
            return;
        }
        cx.emit(PaneEvent::Activated);
        let tab = self.active_tab().clone();
        let moved = tab.update(cx, |tab, cx| match direction {
            NavigationDirection::Back if tab.can_go_back() => {
                tab.go_back(cx);
                true
            }
            NavigationDirection::Forward if tab.can_go_forward() => {
                tab.go_forward(cx);
                true
            }
            _ => false,
        });
        if moved {
            self.focus_active(window, cx);
        }
    }
}

/// Height of the tab strip and the path bar, with the line that marks the
/// active pane of a split canvas: what is above a pane's content.
pub fn header_height(cx: &App) -> Pixels {
    split::ACTIVE_LINE + tab_bar::height(cx) + path_bar::HEIGHT
}

fn set_listing_active(tab: &Entity<Tab>, active: bool, cx: &mut gpui::App) {
    if let Some(listing) = tab.read(cx).listing().cloned() {
        listing.update(cx, |l, cx| l.set_active(active, cx));
    }
}

impl Render for Pane {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let root = div()
            .size_full()
            .flex()
            .flex_col()
            .capture_any_mouse_down(cx.listener(|_, event: &MouseDownEvent, _, cx| {
                // `on_history_button` does it for these: not behind a dialog.
                if !matches!(event.button, MouseButton::Navigate(_)) {
                    cx.emit(PaneEvent::Activated);
                }
            }))
            .on_any_mouse_down(cx.listener(Self::on_history_button))
            .on_scroll_wheel(cx.listener(Self::on_scroll));
        if self.tabs.is_empty() {
            return root;
        }
        root.child(tab_bar::render(self, window, cx)).child(
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .child(self.active_tab().clone()),
        )
    }
}
