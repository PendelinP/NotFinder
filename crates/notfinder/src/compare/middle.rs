//! The column between the two lists (spec 44 "Layout"): from top to bottom
//! the progress, the arrow from the master to the copy, Swap Sides, and one
//! result per row.

use std::ops::Range;

use gpui::{
    canvas, div, fill, point, prelude::*, px, size, uniform_list, AnyElement, Bounds, Context,
    FontWeight, Hsla, MouseButton, PathBuilder, Pixels, Window,
};
use nf_core::format::format_size;
use nf_i18n::{tf, tr};

use super::colors::tone_colors;
use super::labels::{explanation, label, number};
use super::reading::Progress;
use super::rows::Outcome;
use super::{scroll, strip, Comparison};
use crate::actions::compare::SwapSides;
use crate::dialogs::common::{button, ButtonKind};
use crate::listing::{row_height, rows_and_toast_rows, with_toast_rows};
use crate::theme::{ActiveTheme, Colors};
use crate::ui::glyphs::{glyph, Glyph};
use crate::ui::{tooltip, wrapped_tooltip};

/// Height of the lists' headers and of Swap Sides between them.
pub const HEADER_HEIGHT: f32 = 28.0;
const WIDTH: f32 = 160.0;
/// The column in a window with little room.
const NARROW: f32 = 134.0;
/// Below this width of both panes and the column, it is narrow.
const NARROW_BELOW: f32 = 720.0;

/// Above this width the bar below the lists says "Compare by".
const ROOMY: f32 = 860.0;

/// How wide the column is in a canvas of `canvas` px (0: not measured yet).
pub(super) fn width_for(canvas: f32) -> f32 {
    match canvas > 0. && canvas < NARROW_BELOW {
        true => NARROW,
        false => WIDTH,
    }
}

/// How far reading has come. First come the names, then what is compared.
fn counted(progress: &Progress) -> String {
    if let Some((read, total)) = progress.bytes {
        return match total {
            // Nobody knows yet what has to be read.
            0 => String::new(),
            _ => tf!("{} of {}", format_size(read), format_size(total)),
        };
    }
    match (progress.read, progress.found) {
        (0, found) if found > 0 => {
            let n = number(found);
            tf!("{n} found")
        }
        (1, _) => tr("1 item").to_string(),
        (read, _) => {
            let n = number(read);
            tf!("{n} items")
        }
    }
}

impl Comparison {
    /// Whether the bar below both lists has room for every word.
    pub(super) fn has_room(&self, cx: &gpui::App) -> bool {
        let panes = self.sides.iter();
        let widths = panes.map(|side| f32::from(side.listing.read(cx).measured_width()));
        widths.sum::<f32>() + self.middle_width >= ROOMY
    }

    /// The width of the column, for a canvas as wide as in the last frame.
    pub fn update_width(&mut self, cx: &gpui::App) -> f32 {
        let panes = self.sides.iter().map(|side| {
            let width = side.listing.read(cx).measured_width();
            f32::from(width)
        });
        let panes: Vec<f32> = panes.collect();
        if panes.iter().all(|width| *width > 0.) {
            self.middle_width = width_for(panes.iter().sum::<f32>() + self.middle_width);
        }
        self.middle_width
    }

    fn render_top(&self, theme: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let area = div()
            .flex_none()
            .h(crate::pane::header_height(cx))
            .w_full()
            .px(px(10.))
            .flex()
            .flex_col()
            .justify_center()
            .gap(px(5.))
            .overflow_hidden();
        let small = |id: &'static str, text: &'static str, cx: &Context<Self>| {
            button(id, text, ButtonKind::Normal, true, cx)
                .h(px(21.))
                .px(px(8.))
                .text_size(px(12.))
        };
        let strong = |text: String| {
            div()
                .min_w_0()
                .flex_1()
                .truncate()
                .text_size(px(12.5))
                .font_weight(FontWeight::SEMIBOLD)
                .child(text)
        };
        if let Some(progress) = self.progress() {
            let (title, details) = match progress.waiting_for {
                Some(name) => (tr("Waiting for"), name),
                None => (tr("Comparing…"), counted(&progress)),
            };
            let stop = small("compare-stop", tr("Stop"), cx)
                .tooltip(tooltip(tr("Stop, and show what was compared so far")))
                .on_click(cx.listener(|this, _, _, cx| this.stop(cx)));
            return area
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(strong(title.into()))
                        .child(stop),
                )
                .child(
                    div()
                        .id("compare-progress")
                        .w_full()
                        .text_size(px(12.))
                        .text_color(theme.text_muted)
                        .truncate()
                        .child(details.clone())
                        .tooltip(tooltip(details)),
                )
                .into_any_element();
        }
        let Some(shown) = &self.shown else {
            return area.into_any_element();
        };
        let (text, again) = if shown.not_compared > 0 || shown.totals.incomplete {
            let text = match shown.not_compared {
                0 => tr("Not compared").to_string(),
                n => {
                    let n = number(n);
                    tf!("{n} not compared")
                }
            };
            let again = small("compare-again", tr("Try Again"), cx)
                .tooltip(tooltip(tr("Read again what couldn't be read")))
                .on_click(cx.listener(|this, _, _, cx| this.try_again(cx)));
            (text, again)
        } else if (self.subfolders.is_stopped() && self.unread) || self.contents.is_stopped() {
            let go_on = small("compare-go-on", tr("Continue"), cx)
                .tooltip(tooltip(match self.contents.is_stopped() {
                    true => tr("Compare the files that weren't checked yet"),
                    false => tr("Look into the folders that weren't checked yet"),
                }))
                .on_click(cx.listener(|this, _, _, cx| this.go_on(cx)));
            (tr("Stopped").to_string(), go_on)
        } else {
            return area.into_any_element();
        };
        area.child(div().w_full().flex().child(strong(text)))
            .child(again.w_full())
            .into_any_element()
    }

    fn render_results(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement> {
        let shown = self.shown.as_ref()?;
        let parent = usize::from(shown.master.rows.parent);
        let height = row_height(cx);
        let count = parent + shown.results.len();
        let list = uniform_list(
            "compare-results",
            with_toast_rows(count, height, window, cx),
            cx.processor(move |this: &mut Self, range: Range<usize>, _, cx| {
                let theme = cx.theme().clone();
                let by_contents = this.shown.as_ref().is_some_and(|s| s.by_contents);
                rows_and_toast_rows(range, count, height, |range| {
                    let results = this.shown.as_ref().map_or(&[][..], |s| &s.results);
                    let result = |row: usize| results.get(row.checked_sub(parent)?).copied();
                    let subfolders = this.with_subfolders;
                    range
                        .map(|row| {
                            let result = result(row);
                            render_result(row, result, subfolders, by_contents, height, &theme)
                        })
                        .collect()
                })
            }),
        );
        Some(list.track_scroll(self.middle.clone()).size_full())
    }
}

/// One result: a colored field with its mark and word.
fn render_result(
    row: usize,
    result: Option<Outcome>,
    subfolders: bool,
    by_contents: bool,
    height: Pixels,
    theme: &Colors,
) -> AnyElement {
    let base = div().w_full().h(height).px(px(6.)).py(px(2.));
    let known = result.and_then(|result| Some((result, label(result.status, by_contents)?)));
    let Some((result, label)) = known else {
        return base.into_any_element();
    };
    let colors = tone_colors(label.tone, theme);
    base.child(
        div()
            .id(("compare-result", row))
            .size_full()
            .px(px(8.))
            .flex()
            .items_center()
            .gap(px(7.))
            .rounded(px(5.))
            .when_some(colors.fill, |d, fill| d.bg(fill))
            .border_1()
            .border_color(colors.border.unwrap_or(gpui::transparent_black()))
            .when(colors.dashed, |d| d.border_dashed())
            .text_size(px(12.5))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(colors.text)
            .child(glyph(label.mark, 12., colors.text))
            .child(div().min_w_0().truncate().child(label.word))
            .tooltip(wrapped_tooltip(explanation(
                &result,
                subfolders,
                by_contents,
            ))),
    )
    .into_any_element()
}

/// The arrow from the master to the copy.
fn arrow(color: Hsla) -> impl IntoElement {
    const SHAFT: Pixels = px(11.);
    const HEAD: gpui::Size<Pixels> = gpui::Size {
        width: px(23.),
        height: px(32.),
    };
    canvas(
        |_, _, _| {},
        move |bounds: Bounds<Pixels>, _, window, _| {
            let (y, tip) = (bounds.center().y, bounds.right());
            let neck = tip - HEAD.width;
            let shaft = Bounds::new(
                point(bounds.left(), y - SHAFT / 2.),
                size(neck - bounds.left() + px(1.), SHAFT),
            );
            window.paint_quad(fill(shaft, color).corner_radii(px(3.)));
            let mut head = PathBuilder::fill();
            head.move_to(point(neck, y - HEAD.height / 2.));
            head.line_to(point(tip, y));
            head.line_to(point(neck, y + HEAD.height / 2.));
            head.close();
            if let Ok(head) = head.build() {
                window.paint_path(head, color);
            }
        },
    )
    .w_full()
    .h(HEAD.height)
}

impl Render for Comparison {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let hover = theme.tab_hover;
        let swap = div()
            .id("compare-swap")
            .flex_none()
            .h(px(HEADER_HEIGHT))
            .w_full()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(6.))
            .border_b_1()
            .border_color(theme.border)
            .text_size(px(12.))
            .text_color(theme.header_text)
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .child(glyph(Glyph::Swap, 13., theme.header_text))
            .child(tr("Swap Sides"))
            .tooltip(tooltip(tr("The copy becomes the master")))
            .on_click(|_, window, cx| window.dispatch_action(Box::new(SwapSides), cx));
        div()
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(theme.tab_bar)
            .border_l_1()
            .border_r_1()
            .border_color(theme.border)
            .child(self.render_top(&theme, cx))
            .child(
                div()
                    .flex_none()
                    .h(px(strip::HEIGHT))
                    .w_full()
                    .px(px(20.))
                    .flex()
                    .items_center()
                    .border_t_1()
                    .border_b_1()
                    .border_color(theme.border)
                    .child(arrow(theme.accent)),
            )
            .child(swap)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .children(self.render_results(window, cx)),
            )
            // Clicks here leave the keyboard with the list.
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
    }
}

/// Placed after both lists (`scroll.rs`).
pub fn scroll_watch(comparison: &gpui::Entity<Comparison>) -> impl IntoElement {
    scroll::watch(comparison.downgrade())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_window_leaves_more_room_for_the_lists() {
        assert_eq!(width_for(0.), WIDTH);
        assert_eq!(width_for(960.), WIDTH);
        assert_eq!(width_for(480.), NARROW);
    }
}
