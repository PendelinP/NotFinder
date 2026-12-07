//! The shared menu widget (spec 21 "General menu behaviour"): renders any
//! `Vec<MenuEntry>` as a panel at a point, with one level of flyout
//! submenus, keyboard navigation, shortcut hints and dismissal on Esc or a
//! click outside.
//!
//! Show it as an overlay covering the window:
//!
//! ```ignore
//! let menu = cx.new(|cx| ContextMenu::new(entries, position, cx));
//! workspace.show_overlay(menu, Placement::At(Point::default()), window, cx);
//! ```
//!
//! Choosing an item closes the menu, then dispatches the item's action to
//! the element that had focus before the menu opened.

use std::time::Duration;

use gpui::{
    div, prelude::*, px, App, Context, DismissEvent, EventEmitter, FocusHandle, Focusable,
    IntoElement, KeyDownEvent, MouseButton, Pixels, Point, Render, SharedString, Task, Window,
};

use super::menu_model::{MenuEntry, MenuItem};
use crate::theme::{ActiveTheme, Colors};
use crate::ui::text_input;

const ROW_HEIGHT: f32 = 26.;
const SEPARATOR_HEIGHT: f32 = 9.;
const HEADER_HEIGHT: f32 = 22.;
const PADDING_Y: f32 = 5.;
const PADDING_X: f32 = 10.;
const LEAD_SLOT: f32 = 16.;
const GAP: f32 = 6.;
const HINT_GAP: f32 = 24.;
/// Keep panels this far from the window edges.
const MARGIN: f32 = 8.;
const MIN_WIDTH: f32 = 210.;
const FONT_SIZE: f32 = 13.;
/// A different flyout opens only if the pointer stays this long.
const SWITCH_GRACE: Duration = Duration::from_millis(260);

pub struct ContextMenu {
    entries: Vec<MenuEntry>,
    at: Point<Pixels>,
    focus_handle: FocusHandle,
    /// Highlighted row of the root panel.
    root_hover: Option<usize>,
    /// Root row whose flyout is open.
    open_sub: Option<usize>,
    /// Highlighted row of the flyout.
    sub_hover: Option<usize>,
    /// The keyboard works in the flyout.
    in_sub: bool,
    /// A pending flyout switch (target row) after the grace period.
    switch: Option<(usize, Task<()>)>,
    on_dismiss: Option<Box<dyn FnOnce(&mut App)>>,
}

impl EventEmitter<DismissEvent> for ContextMenu {}

impl Focusable for ContextMenu {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

fn selectable(entry: &MenuEntry) -> bool {
    match entry {
        MenuEntry::Item(item) => item.enabled,
        MenuEntry::Submenu { .. } => true,
        MenuEntry::Separator | MenuEntry::Header(_) => false,
    }
}

fn entry_height(entry: &MenuEntry) -> f32 {
    match entry {
        MenuEntry::Separator => SEPARATOR_HEIGHT,
        MenuEntry::Header(_) => HEADER_HEIGHT,
        _ => ROW_HEIGHT,
    }
}

fn panel_height(entries: &[MenuEntry]) -> f32 {
    entries.iter().map(entry_height).sum::<f32>() + 2. * PADDING_Y
}

/// The next selectable row from `from` in direction `delta`, wrapping.
/// From nothing, ↓ starts at the top and ↑ at the bottom. Pure.
pub fn step(selectable: &[bool], from: Option<usize>, delta: isize) -> Option<usize> {
    let len = selectable.len() as isize;
    if len == 0 || !selectable.iter().any(|&s| s) {
        return None;
    }
    let mut ix = match from {
        Some(ix) => ix as isize,
        None if delta > 0 => -1,
        None => len,
    };
    for _ in 0..len {
        ix = (ix + delta).rem_euclid(len);
        if selectable[ix as usize] {
            return Some(ix as usize);
        }
    }
    None
}

/// Place a panel of `size` at `at`, kept inside `bounds` with the margin.
/// Pure.
pub fn clamp_origin(at: (f32, f32), size: (f32, f32), bounds: (f32, f32)) -> (f32, f32) {
    let x = at.0.min(bounds.0 - size.0 - MARGIN).max(MARGIN);
    let y = at.1.min(bounds.1 - size.1 - MARGIN).max(MARGIN);
    (x, y)
}

/// Where a flyout goes: beside its parent row, to the left when there is
/// no room on the right, slid up just enough to fit. Pure.
pub fn flyout_origin(
    root: (f32, f32),
    root_width: f32,
    row_top: f32,
    size: (f32, f32),
    bounds: (f32, f32),
) -> (f32, f32) {
    let right = root.0 + root_width - 2.;
    let x = if right + size.0 + MARGIN <= bounds.0 {
        right
    } else {
        (root.0 - size.0 + 2.).max(MARGIN)
    };
    let y = (row_top - PADDING_Y)
        .min(bounds.1 - size.1 - MARGIN)
        .max(MARGIN);
    (x, y)
}

impl ContextMenu {
    pub fn new(entries: Vec<MenuEntry>, at: Point<Pixels>, cx: &mut Context<Self>) -> Self {
        let entries = super::menu_model::tidy(entries);
        let entries = if entries.is_empty() {
            vec![MenuEntry::Item(
                MenuItem::new("No actions", gpui::NoAction).enabled(false),
            )]
        } else {
            entries
        };
        ContextMenu {
            entries,
            at,
            focus_handle: cx.focus_handle(),
            root_hover: None,
            open_sub: None,
            sub_hover: None,
            in_sub: false,
            switch: None,
            on_dismiss: None,
        }
    }

    /// Run `f` when the menu closes (chosen, Esc, or a click outside).
    pub fn on_dismiss(mut self, f: impl FnOnce(&mut App) + 'static) -> Self {
        self.on_dismiss = Some(Box::new(f));
        self
    }

    fn sub_entries(&self) -> Option<&[MenuEntry]> {
        match self.entries.get(self.open_sub?)? {
            MenuEntry::Submenu { entries, .. } => Some(entries),
            _ => None,
        }
    }

    fn dismiss(&mut self, cx: &mut Context<Self>) {
        cx.emit(DismissEvent);
        if let Some(f) = self.on_dismiss.take() {
            f(cx);
        }
    }

    fn choose(&mut self, item_action: Box<dyn gpui::Action>, window: &mut Window, cx: &mut Context<Self>) {
        self.dismiss(cx);
        // After the menu is gone and focus is back where it was.
        window.defer(cx, move |window, cx| window.dispatch_action(item_action, cx));
    }

    fn hover_root(&mut self, ix: usize, cx: &mut Context<Self>) {
        if self.root_hover == Some(ix) && !self.in_sub {
            return;
        }
        self.root_hover = Some(ix);
        self.in_sub = false;
        let is_sub = matches!(self.entries.get(ix), Some(MenuEntry::Submenu { .. }));
        match self.open_sub {
            None if is_sub => self.open(ix),
            None => {}
            Some(open) if open == ix => self.switch = None,
            Some(_) => {
                if self.switch.as_ref().map(|(to, _)| *to) != Some(ix) {
                    let task = cx.spawn(async move |this, cx| {
                        cx.background_executor().timer(SWITCH_GRACE).await;
                        this.update(cx, |this, cx| {
                            if this.root_hover == Some(ix) && !this.in_sub {
                                this.switch = None;
                                if is_sub {
                                    this.open(ix);
                                } else {
                                    this.open_sub = None;
                                }
                                cx.notify();
                            }
                        })
                        .ok();
                    });
                    self.switch = Some((ix, task));
                }
            }
        }
        cx.notify();
    }

    fn open(&mut self, ix: usize) {
        self.open_sub = Some(ix);
        self.sub_hover = None;
        self.switch = None;
    }

    fn hover_sub(&mut self, ix: usize, cx: &mut Context<Self>) {
        // Reaching the flyout cancels a pending switch.
        self.switch = None;
        self.root_hover = self.open_sub;
        if self.sub_hover != Some(ix) || !self.in_sub {
            self.sub_hover = Some(ix);
            self.in_sub = true;
            cx.notify();
        }
    }

    fn activate_root(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        match self.entries.get(ix) {
            Some(MenuEntry::Item(item)) if item.enabled => {
                let action = item.action.boxed_clone();
                self.choose(action, window, cx);
            }
            Some(MenuEntry::Submenu { entries, .. }) => {
                let flags: Vec<bool> = entries.iter().map(selectable).collect();
                self.root_hover = Some(ix);
                self.open(ix);
                self.sub_hover = step(&flags, None, 1);
                self.in_sub = true;
                cx.notify();
            }
            _ => {}
        }
    }

    fn activate_sub(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let action = match self.sub_entries().and_then(|e| e.get(ix)) {
            Some(MenuEntry::Item(item)) if item.enabled => item.action.boxed_clone(),
            _ => return,
        };
        self.choose(action, window, cx);
    }

    fn move_highlight(&mut self, delta: isize, cx: &mut Context<Self>) {
        if self.in_sub {
            if let Some(entries) = self.sub_entries() {
                let flags: Vec<bool> = entries.iter().map(selectable).collect();
                self.sub_hover = step(&flags, self.sub_hover, delta);
            }
        } else {
            let flags: Vec<bool> = self.entries.iter().map(selectable).collect();
            self.root_hover = step(&flags, self.root_hover, delta);
            // Moving in the root closes an open flyout.
            self.open_sub = None;
            self.sub_hover = None;
            self.switch = None;
        }
        cx.notify();
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "down" => self.move_highlight(1, cx),
            "up" => self.move_highlight(-1, cx),
            _ => {}
        }
        // Every key goes to the menu while it is open.
        cx.stop_propagation();
    }

    fn on_submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.in_sub {
            if let Some(ix) = self.sub_hover {
                self.activate_sub(ix, window, cx);
            }
        } else if let Some(ix) = self.root_hover {
            self.activate_root(ix, window, cx);
        }
    }

    fn on_right(&mut self, cx: &mut Context<Self>) {
        if self.in_sub {
            return;
        }
        if let Some(ix) = self.root_hover {
            if let Some(MenuEntry::Submenu { entries, .. }) = self.entries.get(ix) {
                let flags: Vec<bool> = entries.iter().map(selectable).collect();
                self.open(ix);
                self.sub_hover = step(&flags, None, 1);
                self.in_sub = true;
                cx.notify();
            }
        }
    }

    fn on_left(&mut self, cx: &mut Context<Self>) {
        if self.open_sub.is_some() {
            self.open_sub = None;
            self.sub_hover = None;
            self.in_sub = false;
            cx.notify();
        }
    }
}

/// Text and hint of a row, measured for the panel width.
fn hint_for(item: &MenuItem, window: &Window) -> Option<SharedString> {
    if let Some(hint) = &item.hint {
        return Some(hint.clone());
    }
    let binding = window.highest_precedence_binding_for_action(item.action.as_ref())?;
    let keys: Vec<String> = binding
        .keystrokes()
        .iter()
        .map(|k| crate::keymap::keystroke::display(&k.unparse()))
        .collect();
    (!keys.is_empty()).then(|| keys.join(" ").into())
}

fn text_width(text: &str, window: &Window) -> f32 {
    if text.is_empty() {
        return 0.;
    }
    let run = window.text_style().to_run(text.len());
    let line = window.text_system().shape_line(
        SharedString::from(text.to_string()),
        px(FONT_SIZE),
        &[run],
        None,
    );
    f32::from(line.width)
}

fn panel_width(entries: &[MenuEntry], window: &Window) -> f32 {
    let widest = entries
        .iter()
        .map(|entry| match entry {
            MenuEntry::Item(item) => {
                let hint = hint_for(item, window)
                    .map(|h| HINT_GAP + text_width(&h, window))
                    .unwrap_or(0.);
                text_width(&item.label, window) + hint
            }
            MenuEntry::Submenu { label, .. } => text_width(label, window) + HINT_GAP + 8.,
            MenuEntry::Header(label) => text_width(label, window),
            MenuEntry::Separator => 0.,
        })
        .fold(0., f32::max);
    (2. * PADDING_X + LEAD_SLOT + GAP + widest + 4.).max(MIN_WIDTH)
}

fn row_tops(entries: &[MenuEntry]) -> Vec<f32> {
    let mut y = PADDING_Y;
    entries
        .iter()
        .map(|entry| {
            let top = y;
            y += entry_height(entry);
            top
        })
        .collect()
}

#[derive(Clone, Copy, PartialEq)]
enum Level {
    Root,
    Sub,
}

impl ContextMenu {
    fn render_row(
        &self,
        level: Level,
        ix: usize,
        entry: &MenuEntry,
        highlighted: bool,
        theme: &Colors,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let id = (if level == Level::Root { "menu-root" } else { "menu-sub" }, ix);
        match entry {
            MenuEntry::Separator => div()
                .h(px(SEPARATOR_HEIGHT))
                .flex()
                .items_center()
                .px(px(8.))
                .child(div().h(px(1.)).w_full().bg(theme.border))
                .into_any_element(),
            MenuEntry::Header(label) => div()
                .h(px(HEADER_HEIGHT))
                .px(px(PADDING_X))
                .flex()
                .items_center()
                .text_size(px(11.))
                .text_color(theme.text_dim)
                .child(label.clone())
                .into_any_element(),
            MenuEntry::Item(_) | MenuEntry::Submenu { .. } => {
                let (label, enabled, checked, destructive, dot, icon, trailing) = match entry {
                    MenuEntry::Item(item) => (
                        item.label.clone(),
                        item.enabled,
                        item.checked,
                        item.destructive,
                        item.dot,
                        item.icon.clone(),
                        hint_for(item, window),
                    ),
                    MenuEntry::Submenu { label, .. } => {
                        (label.clone(), true, false, false, None, None, Some("›".into()))
                    }
                    _ => unreachable!(),
                };
                let text_color = if !enabled {
                    theme.text_dim
                } else if highlighted {
                    theme.on_accent
                } else if destructive {
                    theme.error
                } else {
                    theme.text
                };
                let lead = div()
                    .flex_none()
                    .w(px(LEAD_SLOT))
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(checked, |d| d.child("✓"))
                    .when_some(dot, |d, rgb| {
                        d.child(div().size(px(9.)).rounded_full().bg(gpui::rgb(rgb)))
                    })
                    .when_some(icon.filter(|_| !checked && dot.is_none()), |d, glyph| {
                        d.child(glyph)
                    });
                div()
                    .id(id)
                    .h(px(ROW_HEIGHT))
                    .mx(px(4.))
                    .px(px(PADDING_X - 4.))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(GAP))
                    .rounded(px(4.))
                    .text_color(text_color)
                    .when(highlighted && enabled, |d| d.bg(theme.accent))
                    .child(lead)
                    .child(div().flex_1().min_w_0().truncate().child(label))
                    .when_some(trailing, |d, hint| {
                        d.child(
                            div()
                                .flex_none()
                                .text_color(if highlighted && enabled {
                                    theme.on_accent
                                } else {
                                    theme.text_dim
                                })
                                .child(hint),
                        )
                    })
                    .on_mouse_move(cx.listener(move |this, _, _, cx| match level {
                        Level::Root => this.hover_root(ix, cx),
                        Level::Sub => this.hover_sub(ix, cx),
                    }))
                    .on_click(cx.listener(move |this, _, window, cx| match level {
                        Level::Root => this.activate_root(ix, window, cx),
                        Level::Sub => this.activate_sub(ix, window, cx),
                    }))
                    .into_any_element()
            }
        }
    }

    fn render_panel(
        &self,
        level: Level,
        entries: &[MenuEntry],
        origin: (f32, f32),
        width: f32,
        theme: &Colors,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let highlight = match level {
            Level::Root => self.root_hover,
            Level::Sub => self.sub_hover,
        };
        let rows: Vec<_> = entries
            .iter()
            .enumerate()
            .map(|(ix, entry)| {
                self.render_row(level, ix, entry, highlight == Some(ix), theme, window, cx)
            })
            .collect();
        div()
            .id(if level == Level::Root { "menu-panel" } else { "menu-flyout" })
            .absolute()
            .left(px(origin.0))
            .top(px(origin.1))
            .w(px(width))
            .py(px(PADDING_Y))
            .flex()
            .flex_col()
            .bg(theme.surface)
            .border_1()
            .border_color(theme.border_strong)
            .rounded(px(7.))
            .shadow_lg()
            .text_size(px(FONT_SIZE))
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .children(rows)
    }
}

impl Render for ContextMenu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let viewport = window.viewport_size();
        let bounds = (f32::from(viewport.width), f32::from(viewport.height));
        let root_width = panel_width(&self.entries, window);
        let root_size = (root_width, panel_height(&self.entries));
        let root = clamp_origin(
            (f32::from(self.at.x), f32::from(self.at.y)),
            root_size,
            bounds,
        );
        let flyout = self.open_sub.and_then(|ix| {
            let entries = self.sub_entries()?;
            let width = panel_width(entries, window);
            let top = root.1 + row_tops(&self.entries)[ix];
            let origin = flyout_origin(root, root_width, top, (width, panel_height(entries)), bounds);
            Some((origin, width))
        });
        let root_panel = self.render_panel(Level::Root, &self.entries, root, root_width, &theme, window, cx);
        let flyout_panel = flyout.map(|(origin, width)| {
            let entries: Vec<MenuEntry> = Vec::new();
            let sub = self.sub_entries().unwrap_or(&entries);
            self.render_panel(Level::Sub, sub, origin, width, &theme, window, cx)
        });
        div()
            .id("context-menu")
            .key_context("TextInput ContextMenu")
            .track_focus(&self.focus_handle)
            .w(viewport.width)
            .h(viewport.height)
            .relative()
            .text_color(theme.text)
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| this.dismiss(cx)))
            .on_mouse_down(MouseButton::Right, cx.listener(|this, _, _, cx| this.dismiss(cx)))
            .on_key_down(cx.listener(Self::on_key_down))
            .on_action(cx.listener(|this, _: &text_input::Submit, window, cx| this.on_submit(window, cx)))
            .on_action(cx.listener(|this, _: &text_input::Cancel, _, cx| this.dismiss(cx)))
            .on_action(cx.listener(|this, _: &text_input::Right, _, cx| this.on_right(cx)))
            .on_action(cx.listener(|this, _: &text_input::Left, _, cx| this.on_left(cx)))
            .child(root_panel)
            .children(flyout_panel)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stepping_wraps_and_skips() {
        let rows = [true, false, true, true];
        assert_eq!(step(&rows, None, 1), Some(0));
        assert_eq!(step(&rows, None, -1), Some(3));
        assert_eq!(step(&rows, Some(0), 1), Some(2));
        assert_eq!(step(&rows, Some(3), 1), Some(0));
        assert_eq!(step(&rows, Some(0), -1), Some(3));
        assert_eq!(step(&[false, false], None, 1), None);
    }

    #[test]
    fn panels_stay_inside_the_window() {
        assert_eq!(clamp_origin((100., 100.), (200., 300.), (800., 600.)), (100., 100.));
        assert_eq!(clamp_origin((700., 500.), (200., 300.), (800., 600.)), (592., 292.));
        assert_eq!(clamp_origin((-5., -5.), (200., 300.), (800., 600.)), (8., 8.));
    }

    #[test]
    fn flyouts_open_beside_and_flip() {
        // Room on the right.
        assert_eq!(
            flyout_origin((100., 100.), 210., 150., (200., 100.), (800., 600.)),
            (308., 145.)
        );
        // No room on the right: to the left of the root.
        assert_eq!(
            flyout_origin((500., 100.), 210., 150., (200., 100.), (800., 600.)),
            (302., 145.)
        );
        // Slid up to fit.
        assert_eq!(
            flyout_origin((100., 100.), 210., 550., (200., 100.), (800., 600.)),
            (308., 492.)
        );
    }
}
