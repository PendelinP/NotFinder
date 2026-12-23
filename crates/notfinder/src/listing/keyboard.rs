//! Keyboard handling inside the focused list (spec 12 "Keyboard navigation
//! and selection", "Type-to-filter"; spec 35 §4 fixed keys).

use gpui::{prelude::*, Context, Div, KeyDownEvent, Stateful, Window};

use super::Listing;
use crate::actions::selection::*;

/// How far a key moves the focus.
#[derive(Clone, Copy)]
pub(super) enum Step {
    By(isize),
    First,
    Last,
    PageUp,
    PageDown,
}

pub(super) fn register(element: Stateful<Div>, cx: &mut Context<Listing>) -> Stateful<Div> {
    element
        .on_action(cx.listener(|this, _: &SelectNext, _, cx| this.step(Step::By(1), false, cx)))
        .on_action(
            cx.listener(|this, _: &SelectPrevious, _, cx| this.step(Step::By(-1), false, cx)),
        )
        .on_action(cx.listener(|this, _: &ExtendNext, _, cx| this.step(Step::By(1), true, cx)))
        .on_action(cx.listener(|this, _: &ExtendPrevious, _, cx| this.step(Step::By(-1), true, cx)))
        .on_action(cx.listener(|this, _: &SelectFirst, _, cx| this.step(Step::First, false, cx)))
        .on_action(cx.listener(|this, _: &SelectLast, _, cx| this.step(Step::Last, false, cx)))
        .on_action(cx.listener(|this, _: &ExtendFirst, _, cx| this.step(Step::First, true, cx)))
        .on_action(cx.listener(|this, _: &ExtendLast, _, cx| this.step(Step::Last, true, cx)))
        .on_action(cx.listener(|this, _: &PageUp, _, cx| this.step(Step::PageUp, false, cx)))
        .on_action(cx.listener(|this, _: &PageDown, _, cx| this.step(Step::PageDown, false, cx)))
        .on_action(cx.listener(|this, _: &ExtendPageUp, _, cx| this.step(Step::PageUp, true, cx)))
        .on_action(
            cx.listener(|this, _: &ExtendPageDown, _, cx| this.step(Step::PageDown, true, cx)),
        )
        .on_action(cx.listener(|this, _: &ClearSelection, _, cx| {
            if this.cancel_reorder(cx) {
                return;
            }
            this.selection.clear();
            this.selection_changed(cx);
        }))
        .on_key_down(cx.listener(Listing::on_key_down))
}

impl Listing {
    fn step(&mut self, step: Step, extend: bool, cx: &mut Context<Self>) {
        // Icon and Column view move differently (`view_keys.rs`).
        if self.view_step(step, extend, cx) {
            return;
        }
        let len = self.order.len();
        let page = self.page_size(cx) as isize;
        self.selection.move_focus(len, extend, |focus| {
            let focus = focus as isize;
            match step {
                Step::By(delta) => focus + delta,
                Step::First => 0,
                Step::Last => len as isize - 1,
                Step::PageUp => focus - page,
                Step::PageDown => focus + page,
            }
        });
        if let Some(focus) = self.selection.focused() {
            self.scroll_to(focus, cx);
        }
        self.selection_changed(cx);
    }

    /// Rows that fit in the viewport minus one (at least 1).
    fn page_size(&self, cx: &Context<Self>) -> usize {
        let state = self.scroll.0.borrow();
        let viewport = state.base_handle.bounds().size.height;
        let row = super::list_view::row_height(cx);
        ((viewport / row).floor() as usize).saturating_sub(1).max(1)
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_renaming() {
            return; // Typing goes to the rename field.
        }
        // Keys typed into the filter field (a child) are its own.
        if !self.focus_handle.is_focused(window) {
            return;
        }
        let keystroke = &event.keystroke;
        let mods = keystroke.modifiers;
        if mods.platform || mods.control || mods.alt || mods.function {
            return;
        }
        let Some(text) = keystroke.key_char.as_deref() else {
            return;
        };
        if text.is_empty() || text.chars().any(|c| c.is_control() || c.is_whitespace()) {
            return;
        }
        self.on_printable_key(text, window, cx);
        cx.stop_propagation();
    }

    /// Typing in the list opens the filter pre-filled with what was typed
    /// (type-to-filter, spec 31 §1). Keys bound to commands never get here.
    fn on_printable_key(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.open_filter(text, window, cx);
    }
}
