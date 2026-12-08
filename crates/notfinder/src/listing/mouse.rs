//! Mouse handling in the list (spec 12 "Selection model (mouse)").

use std::time::{Duration, Instant};

use gpui::{ClickEvent, Context, MouseDownEvent, Window};

use super::{Listing, ListingEvent};

/// The second click of a double-click that opened a folder must not act on
/// the row that is now under the pointer in the new folder.
const DOUBLE_CLICK_GUARD: Duration = Duration::from_millis(600);

impl Listing {
    /// A click on the item at display index `ix`.
    pub(super) fn on_row_click(
        &mut self,
        ix: usize,
        event: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.stop_propagation();
        window.focus(&self.focus_handle);
        let marquee_click = self.marquee_swallows_click();
        let drag_click = self.suppress_click_after_drag();
        if marquee_click || drag_click {
            return;
        }
        let Some(entry) = self.entry(ix) else { return };
        let is_folder = entry.is_navigable_dir();
        let mods = event.modifiers();
        let clicks = event.click_count();

        if clicks >= 2
            && self
                .last_click_navigation
                .is_some_and(|t| t.elapsed() < DOUBLE_CLICK_GUARD)
        {
            return;
        }
        if mods.platform {
            self.selection.toggle(ix);
        } else if mods.shift {
            self.selection.extend_to(ix);
        } else if clicks >= 2 {
            self.open_index(ix, cx);
            return;
        } else if is_folder && !crate::prefs::prefs(cx).explorer.double_click_opens_folders {
            // Folders open on a single click by default.
            self.last_click_navigation = Some(Instant::now());
            self.open_index(ix, cx);
            return;
        } else {
            self.selection.click(ix);
        }
        self.type_select.reset();
        self.selection_changed(cx);
    }

    /// A click on the ".." row: up to the parent, without revealing.
    pub(super) fn on_parent_row_click(
        &mut self,
        event: &ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.stop_propagation();
        if self.marquee_swallows_click() {
            return;
        }
        if event.click_count() >= 2
            && self
                .last_click_navigation
                .is_some_and(|t| t.elapsed() < DOUBLE_CLICK_GUARD)
        {
            return;
        }
        if let Some(location) = self.location.parent() {
            self.last_click_navigation = Some(Instant::now());
            cx.emit(ListingEvent::Navigate {
                location,
                reveal: None,
            });
        }
    }

    /// A click on empty space clears the selection and the focus.
    pub(super) fn on_background_click(
        &mut self,
        _event: &ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.marquee_swallows_click() {
            return;
        }
        if self.selection.focused().is_some() || !self.selection.is_empty() {
            self.selection.reset();
            self.selection_changed(cx);
        }
    }

    /// Right-click on an item (or empty space): the selection is unchanged
    /// unless the item isn't part of it; the context-menu module decides
    /// what to show.
    pub(super) fn on_secondary_mouse_down(
        &mut self,
        item: Option<usize>,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.stop_propagation();
        window.focus(&self.focus_handle);
        cx.emit(ListingEvent::ContextMenu {
            position: event.position,
            item,
        });
    }
}
