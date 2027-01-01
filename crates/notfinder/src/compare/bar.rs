//! The bar below the compared lists (spec 44 "Layout"): what decides whether
//! files are the same, the totals, Only Differences, Subfolders, and ✕ to
//! stop comparing.

use gpui::{
    canvas, div, prelude::*, px, Action, AnyElement, App, ClickEvent, Entity, FontWeight,
    MouseButton,
};
use nf_i18n::{tf, tr, tr_in};

use super::colors::tone_colors;
use super::labels::{number, totals, Total};
use super::Comparison;
use crate::actions::compare::{
    CompareFolders, ShowCompareByMenu, ToggleOnlyDifferences, ToggleSubfolders,
};
use crate::theme::{ActiveTheme, Colors};
use crate::ui::glyphs::{glyph, Glyph};
use crate::ui::{icon_button, tooltip, wrapped_tooltip};

const HEIGHT: f32 = 42.0;

pub fn render(comparison: &Entity<Comparison>, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let comparison = comparison.read(cx);
    let only_differences = comparison.only_differences();
    let shown = comparison.shown.as_ref();
    let counts = shown.map_or_else(Vec::new, |s| {
        totals(&s.totals, only_differences, s.by_contents)
    });
    let hidden = shown.map_or(0, |s| s.hidden);
    let hidden = (hidden > 0).then(|| {
        div()
            .id("compare-hidden")
            .text_color(theme.text_muted)
            .child(match hidden {
                1 => tr("1 hidden item differs").to_string(),
                n => {
                    let n = number(n);
                    tf!("{n} hidden items differ")
                }
            })
            .tooltip(tooltip(tr("Show hidden files to see them")))
    });
    let only_differences = checkbox(
        "compare-only-differences",
        tr("Only Differences"),
        tr("Hide what is the same on both sides"),
        only_differences,
        ToggleOnlyDifferences,
        theme,
    );
    let subfolders = checkbox(
        "compare-subfolders",
        tr_in("compared folders", "Subfolders"),
        tr("Show the items in the folders that are on both sides"),
        comparison.with_subfolders(),
        ToggleSubfolders,
        theme,
    );
    let close = icon_button("compare-close", Glyph::Close, true, cx)
        .tooltip(tooltip(tr("Stop comparing")))
        .on_click(|_, window, cx| window.dispatch_action(Box::new(CompareFolders), cx));
    let height = comparison.bar_height.clone();
    div()
        .relative()
        .flex_none()
        .w_full()
        .min_h(px(HEIGHT))
        .py(px(6.))
        .pl(px(12.))
        .pr(px(8.))
        .flex()
        .items_center()
        .gap(px(12.))
        .bg(theme.tab_bar)
        .border_t_1()
        .border_color(theme.border)
        .text_size(px(13.))
        .child(compare_by(comparison, theme, cx))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_x(px(14.))
                .gap_y(px(2.))
                .children(counts.into_iter().map(|total| render_total(total, theme)))
                .children(hidden),
        )
        .child(only_differences)
        .child(subfolders)
        .child(close)
        .child(
            canvas(
                move |bounds, _, _| height.set(bounds.size.height),
                |_, _, _, _| {},
            )
            .absolute()
            .size_full(),
        )
        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
        .into_any_element()
}

/// "Compare by Date & Size": a button with a menu. By contents it stands
/// out, because that is slow, and "the same" means something else then.
fn compare_by(comparison: &Comparison, theme: &Colors, cx: &App) -> impl IntoElement {
    let by_contents = comparison.by_contents();
    let hover = theme.tab_hover;
    let button = div()
        .id("compare-by")
        .flex_none()
        .h(px(24.))
        .px(px(9.))
        .flex()
        .items_center()
        .gap(px(5.))
        .rounded(px(5.))
        .border_1()
        .border_color(match by_contents {
            true => theme.accent,
            false => theme.border,
        })
        .when(by_contents, |d| d.bg(theme.accent.opacity(0.2)))
        .whitespace_nowrap()
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .child(match by_contents {
            true => tr("Contents"),
            false => tr("Date & Size"),
        })
        .child(glyph(Glyph::ChevronDown, 10., theme.text_muted))
        .tooltip(wrapped_tooltip(vec![match by_contents {
            true => tr("Files are identical when their contents are, whatever their dates say. Date and size are much faster."),
            false => tr("Files are the same when their date and size are. Comparing the contents is safer, but has to read the files."),
        }
        .into()]))
        .on_click(|event: &ClickEvent, window, cx| {
            let position = event.position();
            window.dispatch_action(Box::new(ShowCompareByMenu { position }), cx)
        });
    let label = comparison.has_room(cx).then(|| {
        div()
            .font_weight(FontWeight::SEMIBOLD)
            .child(tr("Compare by"))
    });
    div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(7.))
        .children(label)
        .child(button)
}

/// A checkbox with its text, which does `action`.
fn checkbox(
    id: &'static str,
    text: &'static str,
    hint: &'static str,
    checked: bool,
    action: impl Action,
    theme: &Colors,
) -> impl IntoElement {
    let mark = checked.then(|| glyph(Glyph::MarkSame, 10., theme.on_accent));
    div()
        .id(id)
        .flex_none()
        .flex()
        .items_center()
        .gap(px(6.))
        .cursor_pointer()
        .child(
            div()
                .size(px(14.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(3.))
                .border_1()
                .border_color(theme.text_muted)
                .when(checked, |d| d.bg(theme.accent).border_color(theme.accent))
                .children(mark),
        )
        .child(text)
        .tooltip(tooltip(hint))
        .on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx))
}

fn render_total(total: Total, theme: &Colors) -> impl IntoElement {
    let color = tone_colors(total.tone, theme).plain;
    div()
        .id(gpui::SharedString::from(format!(
            "compare-total-{:?}",
            total.mark
        )))
        .flex()
        .items_center()
        .gap(px(5.))
        .text_color(color)
        .font_weight(FontWeight::SEMIBOLD)
        .child(glyph(total.mark, 13., color))
        .child(total.text)
        .tooltip(tooltip(total.meaning))
}
