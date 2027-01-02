//! A single-line text field for every place that edits text: inline rename,
//! the palette and filter, the path editor, Settings fields.
//!
//! * Create: `cx.new(|cx| TextInput::new(cx).with_text("…").with_placeholder("…"))`.
//! * Render it as a child; it draws its own text, selection and caret, and
//!   goes through the macOS text input system (dead keys, IMEs).
//! * Subscribe to [`TextInputEvent`]: `Changed`, `Submit` (Return), `Cancel` (Esc).
//! * A field outside of dialogs can have a right-click menu with Cut, Copy,
//!   Paste and Select All: [`TextInput::with_menu`].
//! * Its key context is `TextInput`, so browser shortcuts don't fire while
//!   it has focus; its editing keys are bound in `keymap/fixed.rs`.

use std::ops::Range;

use gpui::{
    actions, canvas, div, fill, point, prelude::*, px, size, App, Bounds, Context,
    ElementInputHandler, EntityInputHandler, EventEmitter, FocusHandle, Focusable, IntoElement,
    MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Point, Render, ShapedLine, SharedString,
    UTF16Selection, Window,
};

use nf_i18n::tr;

use super::{MenuEntry, MenuItem};
use crate::theme::ActiveTheme;

actions!(
    text_input,
    [
        Backspace,
        Delete,
        Left,
        Right,
        SelectLeft,
        SelectRight,
        WordLeft,
        WordRight,
        SelectWordLeft,
        SelectWordRight,
        Home,
        End,
        SelectHome,
        SelectEnd,
        SelectAll,
        Copy,
        Cut,
        Paste,
        Submit,
        Cancel,
    ]
);

pub enum TextInputEvent {
    Changed,
    Submit,
    Cancel,
}

enum Placeholder {
    Text(SharedString),
    Translated(Box<dyn Fn() -> SharedString>),
}

/// Shows the entries as a menu at a point of the window.
type ShowMenu = Box<dyn Fn(Vec<MenuEntry>, Point<Pixels>, &mut Window, &mut App)>;

pub struct TextInput {
    focus_handle: FocusHandle,
    text: String,
    /// Asked for while drawing: it follows the language.
    placeholder: Placeholder,
    /// Selection as byte offsets; empty means a caret.
    selected: Range<usize>,
    reversed: bool,
    marked: Option<Range<usize>>,
    last_layout: Option<ShapedLine>,
    last_bounds: Option<Bounds<Pixels>>,
    scroll_x: Pixels,
    selecting: bool,
    /// Draws the text in this colour instead of the theme's text colour
    /// (an invalid name in the rename field is red).
    text_color: Option<gpui::Hsla>,
    /// Shows bullets instead of the text and never copies it (passwords).
    masked: bool,
    show_menu: Option<ShowMenu>,
}

impl EventEmitter<TextInputEvent> for TextInput {}

impl Focusable for TextInput {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl TextInput {
    pub fn new(cx: &mut Context<Self>) -> Self {
        TextInput {
            focus_handle: cx.focus_handle(),
            text: String::new(),
            placeholder: Placeholder::Text(SharedString::default()),
            selected: 0..0,
            reversed: false,
            marked: None,
            last_layout: None,
            last_bounds: None,
            scroll_x: px(0.),
            selecting: false,
            text_color: None,
            masked: false,
            show_menu: None,
        }
    }

    /// Draw the text in `color` (`None`: the theme's text colour).
    pub fn set_text_color(&mut self, color: Option<gpui::Hsla>, cx: &mut Context<Self>) {
        if self.text_color != color {
            self.text_color = color;
            cx.notify();
        }
    }

    /// Start with `text`, caret at the end.
    pub fn with_text(mut self, text: impl Into<String>) -> Self {
        self.text = text.into();
        self.selected = self.text.len()..self.text.len();
        self
    }

    pub fn with_placeholder(mut self, placeholder: impl Into<SharedString>) -> Self {
        self.placeholder = Placeholder::Text(placeholder.into());
        self
    }

    pub fn set_placeholder(&mut self, text: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.placeholder = Placeholder::Text(text.into());
        cx.notify();
    }

    /// [`with_placeholder`](Self::with_placeholder) for a field that stays
    /// while the language can change: `|| tr("Search settings")`.
    pub fn with_translated_placeholder<T: Into<SharedString>>(
        mut self,
        placeholder: impl Fn() -> T + 'static,
    ) -> Self {
        self.placeholder = Placeholder::Translated(Box::new(move || placeholder().into()));
        self
    }

    /// A password field: bullets instead of the text, no copy or cut.
    pub fn masked(mut self) -> Self {
        self.masked = true;
        self
    }

    /// A right click in the field opens its menu with `show`. The menu takes
    /// the focus until it closes: a field that goes away without the focus
    /// has to wait for that.
    pub fn with_menu(
        mut self,
        show: impl Fn(Vec<MenuEntry>, Point<Pixels>, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.show_menu = Some(Box::new(show));
        self
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    #[allow(dead_code)] // palette, filter
    pub fn set_text(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.text = text.into();
        self.selected = self.text.len()..self.text.len();
        self.marked = None;
        cx.emit(TextInputEvent::Changed);
        cx.notify();
    }

    /// Select a byte range (clamped), e.g. the base name for a rename.
    pub fn select(&mut self, range: Range<usize>, cx: &mut Context<Self>) {
        let end = clamp_to_char(&self.text, range.end);
        let start = clamp_to_char(&self.text, range.start.min(end));
        self.selected = start..end;
        self.reversed = false;
        cx.notify();
    }

    fn cursor(&self) -> usize {
        if self.reversed {
            self.selected.start
        } else {
            self.selected.end
        }
    }

    fn move_to(&mut self, offset: usize, cx: &mut Context<Self>) {
        self.selected = offset..offset;
        self.reversed = false;
        cx.notify();
    }

    fn select_to(&mut self, offset: usize, cx: &mut Context<Self>) {
        if self.reversed {
            self.selected.start = offset;
        } else {
            self.selected.end = offset;
        }
        if self.selected.end < self.selected.start {
            self.reversed = !self.reversed;
            self.selected = self.selected.end..self.selected.start;
        }
        cx.notify();
    }

    fn replace(&mut self, range: Range<usize>, new: &str, cx: &mut Context<Self>) {
        self.text.replace_range(range.clone(), new);
        let caret = range.start + new.len();
        self.selected = caret..caret;
        self.reversed = false;
        self.marked = None;
        cx.emit(TextInputEvent::Changed);
        cx.notify();
    }

    fn on_action_backspace(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected.is_empty() {
            self.select_to(prev_boundary(&self.text, self.cursor()), cx);
        }
        self.replace_text_in_range(None, "", window, cx);
    }

    fn on_action_delete(&mut self, _: &Delete, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected.is_empty() {
            self.select_to(next_boundary(&self.text, self.cursor()), cx);
        }
        self.replace_text_in_range(None, "", window, cx);
    }

    fn copy(&mut self, _: &Copy, _: &mut Window, _: &mut Context<Self>) {
        if self.masked {
            return;
        }
        let text = if self.selected.is_empty() {
            self.text.clone()
        } else {
            self.text[self.selected.clone()].to_string()
        };
        nf_macos::pasteboard::write_text(&text);
    }

    fn cut(&mut self, _: &Cut, window: &mut Window, cx: &mut Context<Self>) {
        if !self.selected.is_empty() && !self.masked {
            nf_macos::pasteboard::write_text(&self.text[self.selected.clone()]);
            self.replace_text_in_range(None, "", window, cx);
        }
    }

    fn paste(&mut self, _: &Paste, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = nf_macos::pasteboard::read_text() {
            let line = text.trim().replace(['\n', '\r'], " ");
            self.replace_text_in_range(None, &line, window, cx);
        }
    }

    fn index_for_point(&self, position: Point<Pixels>) -> usize {
        match (&self.last_layout, self.last_bounds) {
            (Some(layout), Some(bounds)) => {
                let x = position.x - bounds.left() + self.scroll_x;
                text_offset(&self.text, layout.closest_index_for_x(x), self.masked)
                    .min(self.text.len())
            }
            _ => self.text.len(),
        }
    }

    fn on_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle);
        let index = self.index_for_point(event.position);
        if event.click_count >= 2 {
            self.selected = 0..self.text.len();
            cx.notify();
        } else if event.modifiers.shift {
            self.select_to(index, cx);
        } else {
            self.selecting = true;
            self.move_to(index, cx);
        }
    }

    fn on_right_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(show) = &self.show_menu else {
            return;
        };
        cx.stop_propagation();
        window.focus(&self.focus_handle);
        self.selecting = false;
        let index = self.index_for_point(event.position);
        let kept = keeps_selection(&self.selected, index);
        let selection = kept && !self.selected.is_empty();
        let pasteable =
            nf_macos::pasteboard::read_text().is_some_and(|text| !text.trim().is_empty());
        let entries = edit_menu(selection && !self.masked, pasteable, !self.text.is_empty());
        show(entries, event.position, window, cx);
        if !kept {
            self.move_to(index, cx);
        }
    }

    fn on_mouse_move(&mut self, event: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.selecting && event.pressed_button == Some(MouseButton::Left) {
            self.select_to(self.index_for_point(event.position), cx);
        }
    }
}

impl EntityInputHandler for TextInput {
    fn text_for_range(
        &mut self,
        range_utf16: Range<usize>,
        actual: &mut Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<String> {
        let range = range_from_utf16(&self.text, &range_utf16);
        actual.replace(range_to_utf16(&self.text, &range));
        Some(self.text[range].to_string())
    }

    fn selected_text_range(
        &mut self,
        _: bool,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: range_to_utf16(&self.text, &self.selected),
            reversed: self.reversed,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked.as_ref().map(|r| range_to_utf16(&self.text, r))
    }

    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {
        self.marked = None;
    }

    fn replace_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16
            .map(|r| range_from_utf16(&self.text, &r))
            .or(self.marked.clone())
            .unwrap_or(self.selected.clone());
        self.replace(range, &new_text.replace(['\n', '\r'], " "), cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        range_utf16: Option<Range<usize>>,
        new_text: &str,
        new_selected_utf16: Option<Range<usize>>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let range = range_utf16
            .map(|r| range_from_utf16(&self.text, &r))
            .or(self.marked.clone())
            .unwrap_or(self.selected.clone());
        self.text.replace_range(range.clone(), new_text);
        self.marked = (!new_text.is_empty()).then(|| range.start..range.start + new_text.len());
        self.selected = new_selected_utf16
            .map(|r| range_from_utf16(new_text, &r))
            .map(|r| r.start + range.start..r.end + range.start)
            .unwrap_or_else(|| range.start + new_text.len()..range.start + new_text.len());
        cx.emit(TextInputEvent::Changed);
        cx.notify();
    }

    fn bounds_for_range(
        &mut self,
        range_utf16: Range<usize>,
        bounds: Bounds<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let layout = self.last_layout.as_ref()?;
        let range = range_from_utf16(&self.text, &range_utf16);
        let left = bounds.left() - self.scroll_x;
        Some(Bounds::from_corners(
            point(
                left + layout.x_for_index(shown_offset(&self.text, range.start, self.masked)),
                bounds.top(),
            ),
            point(
                left + layout.x_for_index(shown_offset(&self.text, range.end, self.masked)),
                bounds.bottom(),
            ),
        ))
    }

    fn character_index_for_point(
        &mut self,
        position: Point<Pixels>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) -> Option<usize> {
        let index = self.index_for_point(position);
        Some(range_to_utf16(&self.text, &(0..index)).end)
    }
}

impl Render for TextInput {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let entity = cx.entity();
        // Offsets into what is drawn (bullets when masked).
        let masked = self.masked;
        let shown_at = |offset: usize| shown_offset(&self.text, offset, masked);
        let (text, selected, cursor, scroll_x) = (
            shown_text(&self.text, masked),
            shown_at(self.selected.start)..shown_at(self.selected.end),
            shown_at(self.cursor()),
            self.scroll_x,
        );
        let placeholder = match &self.placeholder {
            Placeholder::Text(text) => text.clone(),
            Placeholder::Translated(text) => text(),
        };
        let text_color = self.text_color.unwrap_or(theme.text);
        let focus = self.focus_handle.clone();
        let field = canvas(
            move |_, _, _| (),
            move |bounds, _, window, cx| {
                let style = window.text_style();
                let font_size = style.font_size.to_pixels(window.rem_size());
                let (shown, color) = if text.is_empty() {
                    (placeholder.to_string(), theme.text_dim)
                } else {
                    (text.clone(), text_color)
                };
                let run = gpui::TextRun {
                    color,
                    ..style.to_run(shown.len())
                };
                let line = window
                    .text_system()
                    .shape_line(shown.into(), font_size, &[run], None);
                let line_height = window.line_height();
                let top = bounds.top() + (bounds.size.height - line_height) / 2.;
                let caret_x = if text.is_empty() {
                    px(0.)
                } else {
                    line.x_for_index(cursor)
                };
                // Keep the caret visible.
                let width = bounds.size.width;
                let mut scroll = scroll_x;
                if caret_x - scroll > width - px(2.) {
                    scroll = caret_x - width + px(2.);
                } else if caret_x < scroll {
                    scroll = caret_x;
                }
                let origin = point(bounds.left() - scroll, top);
                window.with_content_mask(Some(gpui::ContentMask { bounds }), |window| {
                    if !selected.is_empty() && !text.is_empty() {
                        let a = line.x_for_index(selected.start);
                        let b = line.x_for_index(selected.end);
                        window.paint_quad(fill(
                            Bounds::new(point(origin.x + a, top), size(b - a, line_height)),
                            theme.text_selection,
                        ));
                    }
                    line.paint(origin, line_height, window, cx).ok();
                    if focus.is_focused(window) && selected.is_empty() {
                        window.paint_quad(fill(
                            Bounds::new(
                                point(origin.x + caret_x, top + px(2.)),
                                size(px(1.5), line_height - px(4.)),
                            ),
                            theme.accent,
                        ));
                    }
                });
                window.handle_input(&focus, ElementInputHandler::new(bounds, entity.clone()), cx);
                let layout = if text.is_empty() { None } else { Some(line) };
                entity.update(cx, |this, _| {
                    this.last_layout = layout;
                    this.last_bounds = Some(bounds);
                    this.scroll_x = scroll;
                });
            },
        )
        .size_full();

        div()
            .id("text-input")
            .key_context("TextInput")
            .track_focus(&self.focus_handle)
            .cursor_text()
            .flex_1()
            .min_w_0()
            .h(px(22.))
            .on_action(cx.listener(Self::on_action_backspace))
            .on_action(cx.listener(Self::on_action_delete))
            .on_action(cx.listener(|this, _: &Left, _, cx| {
                let to = if this.selected.is_empty() {
                    prev_boundary(&this.text, this.cursor())
                } else {
                    this.selected.start
                };
                this.move_to(to, cx)
            }))
            .on_action(cx.listener(|this, _: &Right, _, cx| {
                let to = if this.selected.is_empty() {
                    next_boundary(&this.text, this.cursor())
                } else {
                    this.selected.end
                };
                this.move_to(to, cx)
            }))
            .on_action(cx.listener(|this, _: &SelectLeft, _, cx| {
                this.select_to(prev_boundary(&this.text, this.cursor()), cx)
            }))
            .on_action(cx.listener(|this, _: &SelectRight, _, cx| {
                this.select_to(next_boundary(&this.text, this.cursor()), cx)
            }))
            .on_action(cx.listener(|this, _: &WordLeft, _, cx| {
                this.move_to(word_left(&this.text, this.cursor()), cx)
            }))
            .on_action(cx.listener(|this, _: &WordRight, _, cx| {
                this.move_to(word_right(&this.text, this.cursor()), cx)
            }))
            .on_action(cx.listener(|this, _: &SelectWordLeft, _, cx| {
                this.select_to(word_left(&this.text, this.cursor()), cx)
            }))
            .on_action(cx.listener(|this, _: &SelectWordRight, _, cx| {
                this.select_to(word_right(&this.text, this.cursor()), cx)
            }))
            .on_action(cx.listener(|this, _: &Home, _, cx| this.move_to(0, cx)))
            .on_action(cx.listener(|this, _: &End, _, cx| this.move_to(this.text.len(), cx)))
            .on_action(cx.listener(|this, _: &SelectHome, _, cx| this.select_to(0, cx)))
            .on_action(
                cx.listener(|this, _: &SelectEnd, _, cx| this.select_to(this.text.len(), cx)),
            )
            .on_action(cx.listener(|this, _: &SelectAll, _, cx| {
                this.selected = 0..this.text.len();
                this.reversed = false;
                cx.notify();
            }))
            .on_action(cx.listener(Self::copy))
            .on_action(cx.listener(Self::cut))
            .on_action(cx.listener(Self::paste))
            .on_action(cx.listener(|_, _: &Submit, _, cx| cx.emit(TextInputEvent::Submit)))
            .on_action(cx.listener(|_, _: &Cancel, _, cx| cx.emit(TextInputEvent::Cancel)))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::on_right_mouse_down))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.selecting = false),
            )
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .child(field)
    }
}

/// Whether a right click at `index` leaves the selection as it is, so that
/// the menu works on it. Anywhere else it puts the caret there.
fn keeps_selection(selected: &Range<usize>, index: usize) -> bool {
    !selected.is_empty() && (selected.start..=selected.end).contains(&index)
}

/// The right-click menu of a field. `selection`: there is something to cut
/// and copy; `pasteable`: the pasteboard has text; `text`: the field has some.
fn edit_menu(selection: bool, pasteable: bool, text: bool) -> Vec<MenuEntry> {
    vec![
        MenuItem::new(tr("Cut"), Cut).enabled(selection).into(),
        MenuItem::new(tr("Copy"), Copy).enabled(selection).into(),
        MenuItem::new(tr("Paste"), Paste).enabled(pasteable).into(),
        MenuEntry::Separator,
        MenuItem::new(tr("Select All"), SelectAll)
            .enabled(text)
            .into(),
    ]
}

const BULLET: char = '•';

/// What a field draws: the text, or one bullet per character.
fn shown_text(text: &str, masked: bool) -> String {
    if masked {
        std::iter::repeat_n(BULLET, text.chars().count()).collect()
    } else {
        text.to_string()
    }
}

/// A byte offset into the text as an offset into [`shown_text`].
fn shown_offset(text: &str, offset: usize, masked: bool) -> usize {
    if masked {
        text[..offset.min(text.len())].chars().count() * BULLET.len_utf8()
    } else {
        offset
    }
}

/// An offset into [`shown_text`] as a byte offset into the text.
fn text_offset(text: &str, shown: usize, masked: bool) -> usize {
    if !masked {
        return shown;
    }
    let chars = shown / BULLET.len_utf8();
    text.char_indices()
        .nth(chars)
        .map(|(i, _)| i)
        .unwrap_or(text.len())
}

fn clamp_to_char(text: &str, offset: usize) -> usize {
    let mut offset = offset.min(text.len());
    while !text.is_char_boundary(offset) {
        offset -= 1;
    }
    offset
}

fn prev_boundary(text: &str, offset: usize) -> usize {
    text[..offset]
        .char_indices()
        .next_back()
        .map(|(i, _)| i)
        .unwrap_or(0)
}

fn next_boundary(text: &str, offset: usize) -> usize {
    text[offset..]
        .chars()
        .next()
        .map(|c| offset + c.len_utf8())
        .unwrap_or(text.len())
}

/// Start of the word before `offset`; only letters and digits form words.
fn word_left(text: &str, offset: usize) -> usize {
    let before: Vec<(usize, char)> = text[..offset].char_indices().collect();
    let mut i = before.len();
    while i > 0 && !before[i - 1].1.is_alphanumeric() {
        i -= 1;
    }
    while i > 0 && before[i - 1].1.is_alphanumeric() {
        i -= 1;
    }
    before
        .get(i)
        .map(|(b, _)| *b)
        .unwrap_or(if i == 0 { 0 } else { offset })
}

/// End of the word after `offset`.
fn word_right(text: &str, offset: usize) -> usize {
    let mut iter = text[offset..].char_indices().peekable();
    while iter.next_if(|(_, c)| !c.is_alphanumeric()).is_some() {}
    while iter.next_if(|(_, c)| c.is_alphanumeric()).is_some() {}
    iter.peek().map(|(i, _)| offset + i).unwrap_or(text.len())
}

fn offset_to_utf16(text: &str, offset: usize) -> usize {
    text[..offset.min(text.len())].encode_utf16().count()
}

fn offset_from_utf16(text: &str, utf16: usize) -> usize {
    let mut count = 0;
    for (i, c) in text.char_indices() {
        if count >= utf16 {
            return i;
        }
        count += c.len_utf16();
    }
    text.len()
}

fn range_to_utf16(text: &str, range: &Range<usize>) -> Range<usize> {
    offset_to_utf16(text, range.start)..offset_to_utf16(text, range.end)
}

fn range_from_utf16(text: &str, range: &Range<usize>) -> Range<usize> {
    offset_from_utf16(text, range.start)..offset_from_utf16(text, range.end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf16_offsets() {
        let text = "a😀b";
        assert_eq!(offset_to_utf16(text, 1), 1);
        assert_eq!(offset_to_utf16(text, 5), 3);
        assert_eq!(offset_from_utf16(text, 3), 5);
        assert_eq!(offset_from_utf16(text, 4), 6);
        assert_eq!(range_from_utf16(text, &(1..3)), 1..5);
    }

    /// What the menu offers, by action: `text_input::Paste`.
    fn offered(menu: &[MenuEntry]) -> Vec<&str> {
        menu.iter()
            .filter_map(|entry| match entry {
                MenuEntry::Item(item) if item.enabled => Some(item.action.name()),
                _ => None,
            })
            .collect()
    }

    /// Issue #108: the name is selected when a rename starts, and a right
    /// click on it has to offer Paste.
    #[test]
    fn the_menu_offers_what_is_possible() {
        assert_eq!(
            offered(&edit_menu(true, true, true)),
            [
                "text_input::Cut",
                "text_input::Copy",
                "text_input::Paste",
                "text_input::SelectAll"
            ]
        );
        assert_eq!(
            offered(&edit_menu(false, true, true)),
            ["text_input::Paste", "text_input::SelectAll"]
        );
        assert!(offered(&edit_menu(false, false, false)).is_empty());
    }

    #[test]
    fn a_right_click_on_the_selection_keeps_it() {
        // "file name.txt" with "name" selected.
        let selected = 5..9;
        for inside in [5, 7, 9] {
            assert!(keeps_selection(&selected, inside));
        }
        for outside in [0, 4, 10] {
            assert!(!keeps_selection(&selected, outside));
        }
        assert!(!keeps_selection(&(3..3), 3));
    }

    #[test]
    fn masked_offsets() {
        let text = "pä😀s";
        assert_eq!(shown_text(text, true), "••••");
        assert_eq!(shown_text(text, false), text);
        // After "pä" (3 bytes) come two bullets (6 bytes).
        assert_eq!(shown_offset(text, 3, true), 6);
        assert_eq!(text_offset(text, 6, true), 3);
        assert_eq!(text_offset(text, 12, true), text.len());
        assert_eq!(shown_offset(text, 3, false), 3);
    }

    #[test]
    fn boundaries() {
        let text = "aé😀";
        assert_eq!(next_boundary(text, 1), 3);
        assert_eq!(prev_boundary(text, 7), 3);
        assert_eq!(clamp_to_char(text, 2), 1);
    }

    #[test]
    fn words() {
        let text = "my file-name.txt";
        assert_eq!(word_left(text, text.len()), 13);
        assert_eq!(word_left(text, 13), 8);
        assert_eq!(word_left(text, 3), 0);
        assert_eq!(word_right(text, 0), 2);
        assert_eq!(word_right(text, 2), 7);
        assert_eq!(word_right(text, 12), text.len());
    }
}
