//! A calendar popover for date fields (spec 40 F32 "Date & Size"): one
//! month, weeks from Monday, the chosen day filled, today outlined. A
//! click on a day picks it; ‹ › change the month; Today and Clear below.
//! Keys: arrows move a day or a week, Page Up / Page Down a month, Return
//! picks, Esc closes.

mod month;

use chrono::{Datelike, Days, Local, NaiveDate};
use gpui::{
    div, prelude::*, px, App, Context, DismissEvent, EventEmitter, FocusHandle, Focusable,
    IntoElement, KeyDownEvent, Render, SharedString, Window,
};

use crate::dialogs::common::{button, ButtonKind};
use crate::theme::{ActiveTheme, Colors};
use crate::ui::glyphs::{glyph, Glyph};

type OnPick = Box<dyn FnOnce(Option<NaiveDate>, &mut Window, &mut App)>;

const CELL: f32 = 30.0;
const WEEKDAYS: [&str; 7] = ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"];

pub struct DatePicker {
    /// The day the keys move; its month is shown.
    cursor: NaiveDate,
    chosen: Option<NaiveDate>,
    today: NaiveDate,
    focus_handle: FocusHandle,
    on_pick: Option<OnPick>,
}

impl EventEmitter<DismissEvent> for DatePicker {}

impl Focusable for DatePicker {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl DatePicker {
    /// A calendar showing `chosen` (this month when `None`); `on_pick`
    /// gets the picked day, or `None` for Clear.
    pub fn new(
        chosen: Option<NaiveDate>,
        on_pick: impl FnOnce(Option<NaiveDate>, &mut Window, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) -> Self {
        let today = Local::now().date_naive();
        DatePicker {
            cursor: chosen.unwrap_or(today),
            chosen,
            today,
            focus_handle: cx.focus_handle(),
            on_pick: Some(Box::new(on_pick)),
        }
    }

    fn pick(&mut self, day: Option<NaiveDate>, window: &mut Window, cx: &mut Context<Self>) {
        cx.emit(DismissEvent);
        if let Some(on_pick) = self.on_pick.take() {
            on_pick(day, window, cx);
        }
    }

    fn move_days(&mut self, days: i64, cx: &mut Context<Self>) {
        let step = Days::new(days.unsigned_abs());
        let moved = if days >= 0 {
            self.cursor.checked_add_days(step)
        } else {
            self.cursor.checked_sub_days(step)
        };
        self.cursor = moved.unwrap_or(self.cursor);
        cx.notify();
    }

    fn move_months(&mut self, months: i32, cx: &mut Context<Self>) {
        self.cursor = month::add_months(self.cursor, months);
        cx.notify();
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "left" => self.move_days(-1, cx),
            "right" => self.move_days(1, cx),
            "up" => self.move_days(-7, cx),
            "down" => self.move_days(7, cx),
            "pageup" => self.move_months(-1, cx),
            "pagedown" => self.move_months(1, cx),
            "enter" => self.pick(Some(self.cursor), window, cx),
            "escape" => cx.emit(DismissEvent),
            _ => return,
        }
        cx.stop_propagation();
    }

    fn header(&self, theme: &Colors, cx: &mut Context<Self>) -> impl IntoElement {
        let arrow = |id: &'static str, icon: Glyph, by: i32, cx: &mut Context<Self>| {
            let hover = theme.hover;
            div()
                .id(id)
                .size(px(24.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(5.))
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .child(glyph(icon, 14., theme.text_muted))
                .on_click(cx.listener(move |this, _, _, cx| this.move_months(by, cx)))
        };
        div()
            .flex()
            .items_center()
            .child(arrow("date-prev", Glyph::ChevronLeft, -1, cx))
            .child(
                div()
                    .flex_1()
                    .text_center()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(self.cursor.format("%B %Y").to_string()),
            )
            .child(arrow("date-next", Glyph::ChevronRight, 1, cx))
    }

    fn day_cell(&self, day: NaiveDate, theme: &Colors, cx: &mut Context<Self>) -> impl IntoElement {
        let in_month = day.month() == self.cursor.month();
        let chosen = self.chosen == Some(day);
        let at_cursor = day == self.cursor;
        let hover = theme.hover;
        let color = match (chosen, in_month) {
            (true, _) => theme.on_accent,
            (false, true) => theme.text,
            (false, false) => theme.text_dim,
        };
        div()
            .id(SharedString::from(format!("date-{day}")))
            .size(px(CELL))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(6.))
            .border_1()
            .border_color(if day == self.today {
                theme.accent
            } else {
                gpui::transparent_black()
            })
            .text_color(color)
            .cursor_pointer()
            .when(chosen, |d| d.bg(theme.accent))
            .when(!chosen && at_cursor, |d| d.bg(theme.accent_tint))
            .when(!chosen, |d| d.hover(move |s| s.bg(hover)))
            .child(day.day().to_string())
            .on_click(cx.listener(move |this, _, window, cx| this.pick(Some(day), window, cx)))
    }
}

impl Render for DatePicker {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let weekdays = WEEKDAYS.iter().map(|name| {
            div()
                .w(px(CELL))
                .text_center()
                .text_size(px(11.))
                .text_color(theme.text_dim)
                .child(*name)
        });
        let days = month::grid(self.cursor);
        let weeks: Vec<_> = days
            .chunks(7)
            .map(|week| {
                let cells: Vec<_> = week
                    .iter()
                    .map(|day| self.day_cell(*day, &theme, cx))
                    .collect();
                div().flex().children(cells)
            })
            .collect();
        let today = self.today;
        div()
            .id("date-picker")
            .key_context("DatePicker")
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(|this, event, window, cx| this.key_down(event, window, cx)))
            .p(px(10.))
            .flex()
            .flex_col()
            .gap(px(6.))
            .rounded(px(10.))
            .bg(theme.surface)
            .border_1()
            .border_color(theme.border_strong)
            .shadow_lg()
            .text_size(px(13.))
            .text_color(theme.text)
            .child(self.header(&theme, cx))
            .child(div().flex().children(weekdays))
            .children(weeks)
            .child(
                div()
                    .pt(px(4.))
                    .flex()
                    .justify_between()
                    .child(
                        button("date-clear", "Clear", ButtonKind::Normal, true, cx).on_click(
                            cx.listener(|this, _, window, cx| this.pick(None, window, cx)),
                        ),
                    )
                    .child(
                        button("date-today", "Today", ButtonKind::Normal, true, cx).on_click(
                            cx.listener(move |this, _, window, cx| {
                                this.pick(Some(today), window, cx)
                            }),
                        ),
                    ),
            )
    }
}
