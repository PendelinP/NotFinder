//! A pane: a tab strip and the active tab's content (spec 11). The canvas
//! holds one pane today; split panes add a second one in `workspace`.
//!
//! Files: `tab.rs` (one tab), `location.rs` (what a tab shows),
//! `history.rs` (back/forward), `content.rs` (view per location kind),
//! `tab_bar.rs`, `path_bar.rs`, `toolbar.rs` (chrome).

mod content;
pub mod history;
pub mod location;
mod path_bar;
pub mod tab;
mod tab_bar;
mod toolbar;

use gpui::{
    div, prelude::*, Context, Entity, EventEmitter, IntoElement, Pixels, Point, Render,
    Subscription, Window,
};

use crate::listing::Listing;
pub use location::TabLocation;
use tab::{Tab, TabEvent};

pub enum PaneEvent {
    /// The active tab changed or now shows another place.
    LocationChanged,
    /// The active tab's listing changed (selection, contents).
    ContentChanged,
    /// The user pressed the mouse inside the pane.
    Activated,
    ContextMenu {
        position: Point<Pixels>,
        item: Option<usize>,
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
}

impl EventEmitter<PaneEvent> for Pane {}

impl Pane {
    pub fn new(location: TabLocation, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut pane = Pane {
            tabs: Vec::new(),
            active: 0,
            is_active_pane: true,
        };
        pane.insert_tab(0, location, window, cx);
        pane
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
        let subscription =
            cx.subscribe_in(&tab, window, |this, tab, event: &TabEvent, window, cx| {
                let is_active = this.active_tab() == tab;
                match event {
                    TabEvent::LocationChanged if is_active => {
                        // The tab may have a new listing (e.g. Settings → folder).
                        if let Some(listing) = tab.read(cx).listing().cloned() {
                            listing.update(cx, |l, cx| l.set_active(true, cx));
                        }
                        cx.emit(PaneEvent::LocationChanged)
                    }
                    TabEvent::ContentChanged if is_active => cx.emit(PaneEvent::ContentChanged),
                    TabEvent::OpenInNewTab(location) => {
                        let index = this.active + 1;
                        this.insert_tab(index, location.clone(), window, cx);
                    }
                    TabEvent::ContextMenu { position, item } => cx.emit(PaneEvent::ContextMenu {
                        position: *position,
                        item: *item,
                    }),
                    _ => {}
                }
                cx.notify();
            });
        let index = index.min(self.tabs.len());
        self.tabs.insert(
            index,
            TabSlot {
                tab,
                _subscription: subscription,
            },
        );
        self.activate(index, window, cx);
    }

    /// New tab after the others, on the active tab's location.
    pub fn new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let location = self.active_tab().read(cx).location().clone();
        let location = if location.is_folder() {
            location
        } else {
            TabLocation::local(nf_core::places::home_dir())
        };
        self.insert_tab(self.tabs.len(), location, window, cx);
    }

    /// Close the tab at `index`. Returns `false` if it is the pane's last tab
    /// (the caller decides what that means).
    pub fn close_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.tabs.len() <= 1 || index >= self.tabs.len() {
            return false;
        }
        if let Some(listing) = self.tabs[index].tab.read(cx).listing().cloned() {
            listing.update(cx, |l, cx| l.set_active(false, cx));
        }
        let was_active = index == self.active;
        self.tabs.remove(index);
        if was_active {
            // The tab that slides into its place, or the new last tab.
            self.activate(index.min(self.tabs.len() - 1), window, cx);
        } else {
            if index < self.active {
                self.active -= 1;
            }
            cx.notify();
        }
        true
    }

    /// Select the tab at `index` (`usize::MAX` = last) and focus it.
    pub fn activate(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let index = index.min(self.tabs.len().saturating_sub(1));
        self.active = index;
        // Only the active tab is watched (spec 17).
        let listings: Vec<_> = self
            .tabs
            .iter()
            .map(|slot| slot.tab.read(cx).listing().cloned())
            .collect();
        for (i, listing) in listings.into_iter().enumerate() {
            if let Some(listing) = listing {
                listing.update(cx, |l, cx| l.set_active(i == index, cx));
            }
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
        if let Some(handle) = self.active_tab().read(cx).focus_handle(cx) {
            window.focus(&handle);
        }
    }
}

impl Render for Pane {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .capture_any_mouse_down(cx.listener(|_, _, _, cx| cx.emit(PaneEvent::Activated)))
            .child(tab_bar::render(self, window, cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(self.active_tab().clone()),
            )
    }
}
