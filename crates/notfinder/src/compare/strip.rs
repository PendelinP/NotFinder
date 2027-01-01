//! The line above each compared list (spec 44 "Layout"): Master or Copy,
//! the folder and its drive. The master's has the button that selects what
//! to copy, the one that copies it, and below them what is left out.

use gpui::{div, prelude::*, px, AnyElement, App, Div, FontWeight, MouseButton, Stateful};
use nf_i18n::{tf, tr};

use super::labels::{left_out_line, left_out_reasons, number};
use super::{Comparison, Role};
use crate::actions::compare::{CopyAcross, SelectToCopy};
use crate::pane::tab::Tab;
use crate::theme::{ActiveTheme, Colors};
use crate::ui::glyphs::{glyph, Glyph};
use crate::ui::{tooltip, wrapped_tooltip};

pub const HEIGHT: f32 = 86.0;
/// Below this pane width the texts get short; the tooltips have the rest.
const SHORT_BELOW: f32 = 320.0;

fn is_short(width: f32) -> bool {
    width > 0. && width < SHORT_BELOW
}

/// The strip of `tab`, while its folder is compared.
pub fn render(tab: &Tab, cx: &App) -> Option<AnyElement> {
    let (comparison, role) = tab.listing()?.read(cx).comparison()?;
    let comparison = comparison.read(cx);
    let theme = cx.theme();
    let width = f32::from(comparison.listing(role).read(cx).measured_width());
    let short = is_short(width);
    let name = nf_core::entry::display_name(comparison.folder(role));
    let place_name = match &comparison.side(role).drive {
        Some(Some(drive)) => tf!("on {drive}"),
        Some(None) => tr("on this Mac").to_string(),
        None => String::new(),
    };
    let title = div()
        .id("compare-title")
        .flex()
        .items_center()
        .gap(px(8.))
        .child(badge(role, theme))
        .child(div().min_w_0().truncate().child(name.clone()))
        .when(!short, |d| {
            let place = div().min_w_0().truncate().text_color(theme.text_muted);
            d.child(place.child(place_name.clone()))
        })
        .tooltip(tooltip(format!("{name} {place_name}")));
    let selecting = (role == Role::Master && comparison.shown.is_some())
        .then(|| render_selecting(comparison, width, theme, cx));
    Some(
        div()
            .flex_none()
            .h(px(HEIGHT))
            .w_full()
            .px(px(12.))
            .flex()
            .flex_col()
            .justify_center()
            .gap(px(6.))
            .bg(theme.tab_bar)
            .border_b_1()
            .border_color(theme.border)
            .text_size(px(13.))
            .overflow_hidden()
            .child(title)
            .children(selecting)
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .into_any_element(),
    )
}

fn badge(role: Role, theme: &Colors) -> Div {
    let badge = div()
        .flex_none()
        .h(px(19.))
        .px(px(6.))
        .flex()
        .items_center()
        .rounded(px(4.))
        .border_2()
        .border_color(theme.accent)
        .text_size(px(11.))
        .font_weight(FontWeight::BOLD);
    match role {
        Role::Master => badge
            .bg(theme.accent)
            .text_color(theme.on_accent)
            .child(tr("MASTER")),
        Role::Copy => badge.text_color(theme.accent).child(tr("COPY")),
    }
}

/// The button that selects, the one that copies what is selected, and below
/// them what the first one leaves out.
fn render_selecting(comparison: &Comparison, width: f32, theme: &Colors, cx: &App) -> Div {
    let short = is_short(width);
    let to_copy = comparison.shown.as_ref().map(|shown| &shown.to_copy);
    let n = to_copy.map_or(0, |picked| picked.items.len());
    let left_out = to_copy.map_or(&[][..], |picked| &picked.left_out);
    let count = number(n);
    let text = match n {
        0 => tr("Nothing to Copy").to_string(),
        _ if short => tf!("Select {count}"),
        _ => tf!("Select {count} to Copy"),
    };
    let accent = theme.accent;
    let select = strip_button("compare-select", n > 0)
        .border_color(accent.opacity(0.6))
        .bg(accent.opacity(0.2))
        .child(text)
        .when(n > 0, |d| {
            d.hover(move |s| s.bg(accent.opacity(0.32)))
                .on_click(|_, window, cx| window.dispatch_action(Box::new(SelectToCopy), cx))
        })
        .tooltip(wrapped_tooltip(vec![match comparison.by_contents() {
            true => tr("Selects what the copy is missing, what is older there, and what has other contents."),
            false => tr("Selects what the copy is missing, what is older there, and what has another size."),
        }
        .into()]));
    let selected = comparison.selected_to_copy(cx).count();
    let copy = strip_button("compare-copy", selected > 0)
        .border_color(accent)
        .bg(accent)
        .text_color(theme.on_accent)
        .font_weight(FontWeight::SEMIBOLD)
        .child(copy_text(selected, short))
        .child(glyph(Glyph::ArrowRight, 12., theme.on_accent))
        .when(selected > 0, |d| {
            d.hover(move |s| s.bg(accent.opacity(0.85)))
                .on_click(|_, window, cx| window.dispatch_action(Box::new(CopyAcross), cx))
        })
        .tooltip(wrapped_tooltip(copy_hint(selected, comparison)));
    let reasons = left_out_reasons(left_out, comparison.with_subfolders());
    let left_out = left_out_line(left_out).map(|line| {
        let line = div()
            .id("compare-left-out")
            .flex_1()
            .min_w_0()
            .text_size(px(11.5))
            .line_height(px(14.))
            .text_color(theme.text_muted)
            // Not `truncate`: here it cuts the text off without an ellipsis.
            .line_clamp(1)
            .text_ellipsis()
            .child(line)
            .tooltip(wrapped_tooltip(reasons));
        div().w_full().flex().child(line)
    });
    div()
        .flex()
        .flex_col()
        .gap(px(5.))
        .child(div().flex().gap(px(8.)).child(select).child(copy))
        .children(left_out)
}

fn strip_button(id: &'static str, enabled: bool) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .h(px(22.))
        .px(px(10.))
        .flex()
        .items_center()
        .gap(px(5.))
        .rounded(px(5.))
        .border_1()
        .text_size(px(12.5))
        .whitespace_nowrap()
        .when(!enabled, |d| d.opacity(0.5))
        .when(enabled, |d| d.cursor_pointer())
}

/// What the button that copies says, with `n` items to copy.
fn copy_text(n: usize, short: bool) -> String {
    let count = number(n);
    match n {
        0 => tr("Copy").to_string(),
        _ if short => tf!("Copy {count}"),
        1 => tr("Copy 1 Item").to_string(),
        _ => tf!("Copy {count} Items"),
    }
}

/// What the button that copies will do, or why it is off.
fn copy_hint(n: usize, comparison: &Comparison) -> Vec<String> {
    if n > 0 {
        let folder = nf_core::entry::display_name(comparison.folder(Role::Copy));
        return vec![
            tf!("Copies what is selected on the left to “{folder}” on the right, each item into its folder."),
            tr("Before it replaces anything, NotFinder asks. ⌘Z takes it all back.").into(),
        ];
    }
    vec![
        tr("Nothing has been copied yet.").into(),
        tr("Select on the left what you want to copy. What is the same on both sides doesn't count.").into(),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_button_says_how_much_it_copies() {
        for (n, short, expected) in [
            (0, false, "Copy"),
            (0, true, "Copy"),
            (1, false, "Copy 1 Item"),
            (5, false, "Copy 5 Items"),
            (1, true, "Copy 1"),
            (51_428, true, "Copy 51,428"),
        ] {
            assert_eq!(copy_text(n, short), expected);
        }
    }
}
