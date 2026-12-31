//! The canvas's panes (spec 11): closing tabs and panes, moving tabs
//! between panes, creating and collapsing the split.

use std::time::Instant;

use gpui::{prelude::*, App, Context, Entity, EntityId, Window};

use super::Workspace;
use crate::pane::split::{self, SplitAnimation, TabDrag};
use crate::pane::{Pane, TabLocation};

/// What goes away when a tab is closed. ⌥ follows from it: next to other
/// tabs ⌥⌘W closes those, on a window's only tab it closes all windows, and
/// on the only tab of one side of a split it does nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Closes {
    Tab,
    Pane,
    Window,
}

/// What closing one of a pane's `tabs` closes, with `panes` in the canvas
/// (spec 11 "Close tab" and "Close Other Tabs").
fn closes(tabs: usize, panes: usize) -> Closes {
    match (tabs, panes) {
        (2.., _) => Closes::Tab,
        (_, 2..) => Closes::Pane,
        _ => Closes::Window,
    }
}

impl Workspace {
    pub(super) fn pane_index(&self, id: EntityId) -> Option<usize> {
        self.panes.iter().position(|p| p.entity_id() == id)
    }

    /// The canvas's panes, left to right.
    pub fn panes(&self) -> &[Entity<Pane>] {
        &self.panes
    }

    pub fn is_split(&self) -> bool {
        self.panes.len() > 1
    }

    /// Put `pane` into the canvas at `index` and follow its events.
    pub(super) fn insert_pane(
        &mut self,
        index: usize,
        pane: Entity<Pane>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let subscription = cx.subscribe_in(&pane, window, Self::on_pane_event);
        self.chrome
            .pane_subscriptions
            .push((pane.entity_id(), subscription));
        let index = index.min(self.panes.len());
        self.panes.insert(index, pane);
    }

    /// Remove the (empty or unwanted) pane at `index`; the survivor grows to
    /// the full canvas with the closing animation (spec 11 "Closing a side").
    fn remove_pane(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if index >= self.panes.len() || self.panes.len() < 2 {
            return;
        }
        let from_share = if index == 0 {
            1.0 - self.chrome.split.ratio
        } else {
            self.chrome.split.ratio
        };
        let pane = self.panes.remove(index);
        let id = pane.entity_id();
        self.chrome.pane_subscriptions.retain(|(p, _)| *p != id);
        self.chrome.split.animation = Some(SplitAnimation::Closing {
            started: Instant::now(),
            from_share,
            anchored_right: index == 0,
        });
        self.chrome.split.ratio = split::DEFAULT_RATIO;
        let active = if self.active_pane == index {
            0
        } else {
            self.active_pane.min(self.panes.len() - 1)
        };
        self.activate_pane(active, window, cx);
        self.active_pane().read(cx).focus_active(window, cx);
    }

    /// Close the tab at `tab` in pane `pane_ix` (⌘W, the chip's ×, the tab
    /// menu). A pane's last tab closes the pane when the canvas is split;
    /// the window's very last tab closes the window.
    pub fn close_tab_at(
        &mut self,
        pane_ix: usize,
        tab: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(pane) = self.panes.get(pane_ix).cloned() else {
            return;
        };
        let tabs = pane.read(cx).tab_count();
        if tab >= tabs {
            return;
        }
        match closes(tabs, self.panes.len()) {
            Closes::Tab => {
                pane.update(cx, |pane, cx| pane.close_tab(tab, window, cx));
            }
            Closes::Pane => {
                pane.update(cx, |pane, cx| {
                    pane.take_tab(tab, window, cx);
                });
                self.remove_pane(pane_ix, window, cx);
            }
            Closes::Window => self.close_window(window, cx),
        }
    }

    /// What closing the active tab closes.
    pub(super) fn active_tab_closes(&self, cx: &App) -> Closes {
        closes(self.active_pane().read(cx).tab_count(), self.panes.len())
    }

    /// Keep only the active tab of the active pane (⌥⌘W). The other side of
    /// a split keeps its tabs.
    pub(super) fn close_other_tabs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.active_pane().clone().update(cx, |pane, cx| {
            pane.close_other_tabs(pane.active_index(), window, cx)
        });
    }

    /// A tab chip was dropped on pane `to_pane`'s strip.
    pub(super) fn drop_tab(
        &mut self,
        drag: &TabDrag,
        to_pane: usize,
        index: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(from_pane) = self.pane_index(drag.pane) else {
            return;
        };
        let Some(target) = self.panes.get(to_pane).cloned() else {
            return;
        };
        if from_pane == to_pane {
            let to = index.unwrap_or(usize::MAX);
            if Some(drag.index) != index {
                target.update(cx, |pane, cx| {
                    let to = to.min(pane.tab_count() - 1);
                    pane.move_tab(drag.index, to, window, cx)
                });
            }
            self.activate_pane(to_pane, window, cx);
            return;
        }
        self.move_tab_between(from_pane, drag.index, to_pane, index, window, cx);
    }

    /// Move a tab into another pane at `index` (`None`: at the end). The
    /// emptied source pane closes.
    fn move_tab_between(
        &mut self,
        from_pane: usize,
        from_index: usize,
        to_pane: usize,
        index: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let source = self.panes[from_pane].clone();
        let target = self.panes[to_pane].clone();
        let Some(tab) = source.update(cx, |pane, cx| pane.take_tab(from_index, window, cx)) else {
            return;
        };
        target.update(cx, |pane, cx| {
            let at = index.unwrap_or(pane.tab_count());
            pane.insert_existing(at, tab, window, cx);
        });
        let target_id = target.entity_id();
        if source.read(cx).tab_count() == 0 {
            self.remove_pane(from_pane, window, cx);
        }
        if let Some(ix) = self.pane_index(target_id) {
            self.activate_pane(ix, window, cx);
            self.active_pane().read(cx).focus_active(window, cx);
        }
    }

    /// A tab dropped on the split zone: into a new right pane, or at the end
    /// of the right pane when the canvas is already split.
    pub(super) fn split_with(
        &mut self,
        drag: &TabDrag,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(from_pane) = self.pane_index(drag.pane) else {
            return;
        };
        self.split_tab(from_pane, drag.index, window, cx);
    }

    /// Move the tab at `index` of pane `from_pane` to the right side.
    pub(super) fn split_tab(
        &mut self,
        from_pane: usize,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_split() {
            let right = self.panes.len() - 1;
            if from_pane != right {
                self.move_tab_between(from_pane, index, right, None, window, cx);
            }
            return;
        }
        let source = self.panes[from_pane].clone();
        // The only tab of the only pane stays where it is.
        if source.read(cx).tab_count() < 2 || self.panes.len() >= split::MAX_PANES {
            return;
        }
        let Some(tab) = source.update(cx, |pane, cx| pane.take_tab(index, window, cx)) else {
            return;
        };
        let pane = cx.new(|cx| Pane::with_tabs(vec![tab], 0, window, cx));
        self.insert_pane(self.panes.len(), pane, window, cx);
        self.chrome.split.ratio = split::DEFAULT_RATIO;
        self.chrome.split.animation = Some(SplitAnimation::Opening {
            started: Instant::now(),
        });
        let right = self.panes.len() - 1;
        self.activate_pane(right, window, cx);
        self.active_pane().read(cx).focus_active(window, cx);
    }

    /// Open `location` in a new tab of the active pane, unless the active
    /// tab already shows it. `reveal` selects an item once it is listed.
    pub fn open_in_new_tab(
        &mut self,
        location: TabLocation,
        reveal: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let pane = self.active_pane().clone();
        let tab = self.active_tab(cx);
        if tab.read(cx).location() != &location {
            pane.update(cx, |pane, cx| {
                let at = pane.tab_count();
                pane.insert_tab(at, location, window, cx);
            });
        }
        if let Some(name) = reveal {
            if let Some(listing) = self.active_listing(cx) {
                listing.update(cx, |l, cx| l.reveal(name, cx));
            }
        }
        self.active_pane().read(cx).focus_active(window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #99: ⌘W did nothing in a window with a single tab.
    #[test]
    fn the_last_tab_closes_the_window() {
        assert_eq!(closes(1, 1), Closes::Window);
    }

    #[test]
    fn other_tabs_or_a_split_keep_the_window() {
        assert_eq!(closes(2, 1), Closes::Tab);
        assert_eq!(closes(5, 2), Closes::Tab);
        assert_eq!(closes(1, 2), Closes::Pane);
    }
}
