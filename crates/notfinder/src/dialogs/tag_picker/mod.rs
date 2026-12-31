//! The tag picker (spec 40 F38 "Editing in the Tags column"): a panel at an
//! item's Tags cell with a field and a list of tags to tick. The field
//! filters the list, and makes a new tag of a name that isn't in it.
//!
//! Return with a text, or after ↑ / ↓, ticks the highlighted tag; otherwise
//! it closes the picker. Closing keeps the ticks, also with a click
//! elsewhere. Only Esc drops them. The owner hears of every tick
//! (`on_change`, for a preview) and writes the files once, in `on_close`.

mod model;
mod place;

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    div, linear_color_stop, linear_gradient, prelude::*, px, AnyElement, App, Bounds, Context,
    DismissEvent, Div, ElementId, Entity, EventEmitter, FocusHandle, Focusable, IntoElement,
    KeyDownEvent, MouseButton, MouseDownEvent, Pixels, Render, ScrollHandle, SharedString,
    Stateful, Subscription, Window,
};
use nf_core::tags::{Choices, Tag, TagChange, COLOR_ORDER};
use nf_i18n::{tf, tr};

use super::common::tag_swatch;
use crate::listing::fit_text;
use crate::theme::{ActiveTheme, Colors};
use crate::ui::glyphs::{glyph, Glyph};
use crate::ui::{text_input, TextInput, TextInputEvent};
use model::{step, Mark, Model, Row};

const WIDTH: f32 = 256.0;
const FIELD_HEIGHT: f32 = 26.0;
const ROW_HEIGHT: f32 = 25.0;
const SEPARATOR_HEIGHT: f32 = 9.0;
/// What the colours add to the New Tag row while it is highlighted.
const SWATCHES_HEIGHT: f32 = 31.0;
const FOOT_HEIGHT: f32 = 27.0;
/// Between the field and the list, and below the list.
const LIST_MARGIN: f32 = 5.0;
/// Around the field.
const FIELD_MARGIN: f32 = 8.0;
/// Everything but the list, the borders included.
const CHROME: f32 = FIELD_MARGIN + FIELD_HEIGHT + 2.0 * LIST_MARGIN + FOOT_HEIGHT + 2.0;
/// The fade over the end of a list that goes on.
const FADE: f32 = 10.0;
const TEXT_SIZE: f32 = 13.0;
const FOOT_TEXT_SIZE: f32 = 11.5;
/// Room for a tag's name, and what "12 of 34" takes of it.
const LABEL_WIDTH: f32 = 188.0;
const SHARE_WIDTH: f32 = 62.0;
/// Room for the name of the targets beside "↩ Remove" and "Esc Cancel", and
/// how much more there is beside the shorter "↩ Done" and "↩ Add".
const TARGETS_WIDTH: f32 = 94.0;
const TARGETS_MORE: f32 = 14.0;

/// Where the cell is that the panel opens at, in window coordinates. Its
/// owner keeps it up to date while more tags make the cell taller.
pub type CellBounds = Rc<Cell<Bounds<Pixels>>>;

type OnChange = Box<dyn Fn(Option<TagChange>, &mut App)>;
type OnClose = Box<dyn FnOnce(Option<TagChange>, &mut App)>;

pub struct TagPicker {
    model: Model,
    /// What the ticks are for: "a.txt" or "3 items".
    targets: SharedString,
    /// The cell the panel opens at, and where it was then.
    cell: CellBounds,
    cell_at_open: Bounds<Pixels>,
    /// The list's full height when the picker opened: the panel keeps its
    /// side of the cell while the list gets shorter.
    list_at_open: f32,
    input: Entity<TextInput>,
    /// The highlighted row.
    highlight: Option<usize>,
    /// Return ticks the highlighted row: a text was typed or ↑ / ↓ pressed.
    return_ticks: bool,
    /// The colour of a new tag.
    color: u8,
    /// ← and → choose that colour (after Tab).
    choosing_color: bool,
    scroll: ScrollHandle,
    on_change: OnChange,
    on_close: Option<OnClose>,
    _subscriptions: [Subscription; 2],
}

impl EventEmitter<DismissEvent> for TagPicker {}

impl Focusable for TagPicker {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

/// The ▾ button that opens the picker, for the owner of the cell to place
/// and to show while the pointer is in its row.
pub fn edit_tags_button(id: impl Into<ElementId>, theme: &Colors) -> Stateful<Div> {
    let hover = theme.border_strong;
    div()
        .id(id)
        .absolute()
        .w(px(20.))
        .h(px(18.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(4.))
        .bg(theme.surface)
        .border_1()
        .border_color(theme.border_strong)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .child(glyph(Glyph::ChevronDown, 12., theme.text_muted))
}

fn row_height(row: &Row, highlighted: bool) -> f32 {
    match row {
        Row::Separator => SEPARATOR_HEIGHT,
        Row::New(_) if highlighted => ROW_HEIGHT + SWATCHES_HEIGHT,
        _ => ROW_HEIGHT,
    }
}

fn list_height(rows: &[Row], highlight: Option<usize>) -> f32 {
    let heights = rows
        .iter()
        .enumerate()
        .map(|(ix, row)| row_height(row, highlight == Some(ix)));
    heights.sum()
}

/// `height`, or a little less, so that a list that goes on ends in the
/// middle of a row: that tells there is more.
fn ending_in_a_row(rows: &[Row], height: f32) -> f32 {
    let mut top = 0.0;
    let mut ends = height;
    for row in rows {
        let middle = top + ROW_HEIGHT * 0.6;
        if !row.is_separator() && middle <= height {
            ends = middle;
        }
        top += row_height(row, false);
    }
    if top > height {
        ends
    } else {
        height
    }
}

impl TagPicker {
    /// `files` are the tags of each item. `on_change` gets what the ticks
    /// change after each one, `on_close` once at the end what to write;
    /// `None` is nothing.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        targets: impl Into<SharedString>,
        files: &[Vec<Tag>],
        choices: Choices,
        cell: CellBounds,
        on_change: impl Fn(Option<TagChange>, &mut App) + 'static,
        on_close: impl FnOnce(Option<TagChange>, &mut App) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| TextInput::new(cx).with_placeholder(tr("Find or create a tag")));
        let typing =
            cx.subscribe_in(
                &input,
                window,
                |this, _, event: &TextInputEvent, _, cx| match event {
                    TextInputEvent::Changed => this.typed(cx),
                    TextInputEvent::Submit => this.submit(cx),
                    TextInputEvent::Cancel => this.close(false, cx),
                },
            );
        // Another overlay takes its place: that is a click elsewhere too.
        let released = cx.on_release(|this, cx| {
            if let Some(on_close) = this.on_close.take() {
                on_close(this.model.change(), cx);
            }
        });
        let model = Model::new(files, choices);
        TagPicker {
            targets: targets.into(),
            cell_at_open: cell.get(),
            cell,
            list_at_open: list_height(&model.rows(""), None),
            model,
            input,
            highlight: None,
            return_ticks: false,
            color: 0,
            choosing_color: false,
            scroll: ScrollHandle::new(),
            on_change: Box::new(on_change),
            on_close: Some(Box::new(on_close)),
            _subscriptions: [typing, released],
        }
    }

    fn rows(&self, cx: &App) -> Vec<Row> {
        self.model.rows(self.input.read(cx).text())
    }

    fn close(&mut self, keep: bool, cx: &mut Context<Self>) {
        cx.emit(DismissEvent);
        if let Some(on_close) = self.on_close.take() {
            on_close(self.model.change().filter(|_| keep), cx);
        }
    }

    fn typed(&mut self, cx: &mut Context<Self>) {
        let any = !self.input.read(cx).text().trim().is_empty();
        self.highlight = any.then_some(0);
        self.return_ticks = any;
        self.choosing_color = false;
        self.scroll.set_offset(Default::default());
        cx.notify();
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        match self.highlight.filter(|_| self.return_ticks) {
            Some(ix) => self.activate(ix, cx),
            None => self.close(true, cx),
        }
    }

    /// Tick the tag of row `ix`, or make the new one. The next Return
    /// closes the picker.
    fn activate(&mut self, ix: usize, cx: &mut Context<Self>) {
        match self.rows(cx).into_iter().nth(ix) {
            Some(Row::Tag(tag, _)) => self.model.toggle(&tag),
            Some(Row::New(name)) => {
                self.model.create(Tag::new(name, self.color));
                self.color = 0;
            }
            Some(Row::Separator) | None => return,
        }
        self.return_ticks = false;
        self.choosing_color = false;
        (self.on_change)(self.model.change(), cx);
        if !self.input.read(cx).text().is_empty() {
            self.input.update(cx, |input, cx| input.set_text("", cx));
        }
        cx.notify();
    }

    fn point_at(&mut self, ix: usize, cx: &mut Context<Self>) {
        if self.highlight != Some(ix) {
            self.highlight = Some(ix);
            self.choosing_color = false;
            cx.notify();
        }
    }

    fn move_highlight(&mut self, delta: isize, cx: &mut Context<Self>) {
        self.highlight = step(&self.rows(cx), self.highlight, delta);
        self.return_ticks = self.highlight.is_some();
        self.choosing_color = false;
        if let Some(ix) = self.highlight {
            self.scroll.scroll_to_item(ix);
        }
        cx.notify();
    }

    /// Tab: to the new tag's colours and back.
    fn toggle_choosing_color(&mut self, cx: &mut Context<Self>) {
        let rows = self.rows(cx);
        let Some(new) = rows.iter().position(|row| matches!(row, Row::New(_))) else {
            return;
        };
        self.choosing_color = !self.choosing_color || self.highlight != Some(new);
        self.highlight = Some(new);
        self.return_ticks = true;
        self.scroll.scroll_to_item(new);
        cx.notify();
    }

    fn move_color(&mut self, delta: isize, cx: &mut Context<Self>) {
        let colors: Vec<u8> = std::iter::once(0).chain(COLOR_ORDER).collect();
        let at = colors.iter().position(|&c| c == self.color).unwrap_or(0);
        self.color = colors[at.saturating_add_signed(delta).min(colors.len() - 1)];
        cx.notify();
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "down" => self.move_highlight(1, cx),
            "up" => self.move_highlight(-1, cx),
            "tab" => self.toggle_choosing_color(cx),
            // The rest is for the field: a key stopped here isn't typed.
            _ => return,
        }
        cx.stop_propagation();
    }

    /// A press outside the panel. The second one of a double-click on the
    /// cell's button, which has just opened the picker, isn't meant so.
    fn on_press_elsewhere(
        &mut self,
        event: &MouseDownEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.stop_propagation();
        if event.click_count < 2 {
            self.close(true, cx);
        }
    }

    fn render_tag(
        &self,
        ix: usize,
        tag: Option<(&Tag, Mark)>,
        label: String,
        theme: &Colors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mark = tag.map_or(Mark::None, |(_, mark)| mark);
        let dim = match self.highlight == Some(ix) {
            true => theme.text,
            false => theme.text_muted,
        };
        let color = tag.map_or(self.color, |(tag, _)| tag.color);
        let dot = div().flex_none().size(px(9.)).rounded_full();
        let dot = match crate::tags::rgb(color) {
            Some(rgb) => dot.bg(gpui::rgb(rgb)),
            None => dot.border_1().border_color(theme.text),
        };
        let (sign, share) = match mark {
            Mark::None => (None, None),
            Mark::Some(n) => (
                Some(div().text_color(dim).child("–")),
                Some(tf!("{n} of {}", self.model.items())),
            ),
            Mark::All => (Some(div().child("✓")), None),
        };
        let room = LABEL_WIDTH - share.as_ref().map_or(0., |_| SHARE_WIDTH);
        let label = fit_text(label, room, TEXT_SIZE, cx);
        div()
            .id(("tag-picker-row", ix))
            .h(px(ROW_HEIGHT))
            .pl(px(6.))
            .pr(px(9.))
            .flex()
            .flex_row()
            .items_center()
            .gap(px(7.))
            .child(
                div()
                    .flex_none()
                    .w(px(16.))
                    .flex()
                    .justify_center()
                    .children(sign),
            )
            .child(dot)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .child(label),
            )
            .children(share.map(|share| {
                div()
                    .flex_none()
                    .text_size(px(12.))
                    .text_color(dim)
                    .child(share)
            }))
            .on_click(cx.listener(move |this, _, _, cx| this.activate(ix, cx)))
    }

    fn render_swatches(&self, theme: &Colors, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .h(px(SWATCHES_HEIGHT))
            .pl(px(26.))
            .flex()
            .flex_row()
            .items_start()
            .gap(px(1.))
            .children(std::iter::once(0).chain(COLOR_ORDER).map(|color| {
                tag_swatch(color, color == self.color, 13., theme)
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.color = color;
                        cx.notify();
                    }))
            }))
    }

    fn render_row(
        &self,
        ix: usize,
        row: &Row,
        theme: &Colors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let highlighted = self.highlight == Some(ix);
        let (tag, label) = match row {
            Row::Separator => {
                return div()
                    .flex_none()
                    .h(px(SEPARATOR_HEIGHT))
                    .flex()
                    .items_center()
                    .px(px(10.))
                    .child(div().h(px(1.)).w_full().bg(theme.border_strong))
                    .into_any_element()
            }
            Row::Tag(tag, mark) => (Some((tag, *mark)), tag.name.clone()),
            Row::New(name) => (None, tf!("New Tag “{name}”")),
        };
        let is_new = tag.is_none();
        div()
            .flex_none()
            .h(px(row_height(row, highlighted)))
            .mx(px(5.))
            .rounded(px(5.))
            .when(highlighted, |d| d.bg(theme.accent.opacity(0.32)))
            .on_mouse_move(cx.listener(move |this, _, _, cx| this.point_at(ix, cx)))
            .child(self.render_tag(ix, tag, label, theme, cx))
            .when(is_new && highlighted, |d| {
                d.child(self.render_swatches(theme, cx))
            })
            .into_any_element()
    }

    /// The targets, and what Return and Esc do now.
    fn render_foot(&self, rows: &[Row], theme: &Colors, cx: &App) -> impl IntoElement {
        let row = self.highlight.filter(|_| self.return_ticks);
        let (enter, more) = match row.and_then(|ix| rows.get(ix)) {
            Some(Row::Tag(_, Mark::All)) => (tr("↩ Remove"), 0.),
            Some(Row::Tag(..) | Row::New(_)) => (tr("↩ Add"), TARGETS_MORE),
            Some(Row::Separator) | None => (tr("↩ Done"), TARGETS_MORE),
        };
        let about = match self.choosing_color {
            true => tr("← → Color").into(),
            false => fit_text(
                self.targets.clone(),
                TARGETS_WIDTH + more,
                FOOT_TEXT_SIZE,
                cx,
            ),
        };
        div()
            .h(px(FOOT_HEIGHT))
            .px(px(11.))
            .flex()
            .flex_row()
            .items_center()
            .gap(px(10.))
            .border_t_1()
            .border_color(theme.border_strong)
            .text_size(px(FOOT_TEXT_SIZE))
            .text_color(theme.text_muted)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .child(about),
            )
            .child(div().flex_none().child(enter))
            .child(div().flex_none().child(tr("Esc Cancel")))
    }
}

impl Render for TagPicker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let viewport = window.viewport_size();
        let rows = self.rows(cx);
        let content = list_height(&rows, self.highlight);
        let place = place::place(
            self.cell_at_open,
            (WIDTH, CHROME),
            self.list_at_open,
            content,
            viewport,
        )
        .clear_of(self.cell_at_open, self.cell.get());
        let goes_on = content + f32::from(self.scroll.offset().y) > place.list_height + 1.0;
        let shown_height = match place.above {
            true => place.list_height,
            false => ending_in_a_row(&rows, place.list_height),
        };
        let list = div()
            .id("tag-picker-list")
            .size_full()
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .children(
                rows.iter()
                    .enumerate()
                    .map(|(ix, row)| self.render_row(ix, row, &theme, cx)),
            );
        let surface = theme.surface;
        let fade = div()
            .absolute()
            .bottom_0()
            .left_0()
            .right_0()
            .h(px(FADE))
            .bg(linear_gradient(
                0.,
                linear_color_stop(surface, 0.),
                linear_color_stop(surface.opacity(0.), 1.),
            ));
        let panel = div()
            .id("tag-picker-panel")
            .absolute()
            .left(px(place.x))
            .top(px(place.y))
            .w(px(WIDTH))
            .flex()
            .flex_col()
            .bg(surface)
            .border_1()
            .border_color(theme.border_strong)
            .rounded(px(8.))
            .shadow_lg()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .mt(px(FIELD_MARGIN))
                    .mx(px(FIELD_MARGIN))
                    .h(px(FIELD_HEIGHT))
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .rounded(px(5.))
                    .bg(theme.background)
                    .border_1()
                    .border_color(theme.accent)
                    .child(self.input.clone()),
            )
            .child(
                div()
                    .relative()
                    .my(px(LIST_MARGIN))
                    .h(px(shown_height))
                    .child(list)
                    .children(goes_on.then_some(fade)),
            )
            .child(self.render_foot(&rows, &theme, cx));
        div()
            .id("tag-picker")
            .key_context("TagPicker")
            .relative()
            .w(viewport.width)
            .h(viewport.height)
            .text_size(px(TEXT_SIZE))
            .text_color(theme.text)
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_press_elsewhere))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::on_press_elsewhere))
            .on_key_down(cx.listener(Self::on_key_down))
            // The field has the keyboard: while the colours do, its ← and →
            // are caught before it.
            .capture_action(cx.listener(|this, _: &text_input::Left, _, cx| {
                if this.choosing_color {
                    this.move_color(-1, cx);
                    cx.stop_propagation();
                }
            }))
            .capture_action(cx.listener(|this, _: &text_input::Right, _, cx| {
                if this.choosing_color {
                    this.move_color(1, cx);
                    cx.stop_propagation();
                }
            }))
            .child(panel)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_that_goes_on_ends_in_the_middle_of_a_row() {
        let row = || Row::New("x".into());
        let rows = [row(), row(), Row::Separator, row(), row()];
        assert_eq!(list_height(&rows, None), 109.0);
        assert_eq!(ending_in_a_row(&rows, 109.0), 109.0);
        // The last row starts at 84, the one before at 59.
        assert_eq!(ending_in_a_row(&rows, 100.0), 99.0);
        assert_eq!(ending_in_a_row(&rows, 90.0), 74.0);
        assert_eq!(ending_in_a_row(&rows, 55.0), 40.0);
        assert_eq!(list_height(&[row()], Some(0)), 56.0);
    }
}
