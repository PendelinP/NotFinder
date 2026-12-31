//! The line above each compared list (spec 44 "Layout"): Master or Copy,
//! the folder and its drive. The master's has the button that selects what
//! to copy, and next to it what the button leaves out.

use gpui::{div, prelude::*, px, AnyElement, App, Div, FontWeight, MouseButton};
use nf_i18n::{tf, tr};

use super::labels::{left_out_line, left_out_reasons, number};
use super::{Comparison, Role};
use crate::actions::compare::SelectToCopy;
use crate::pane::tab::Tab;
use crate::theme::{ActiveTheme, Colors};
use crate::ui::{tooltip, wrapped_tooltip};

pub const HEIGHT: f32 = 66.0;
/// Below this pane width the texts get short; the tooltips have the rest.
const SHORT_BELOW: f32 = 320.0;

/// The strip of `tab`, while its folder is compared.
pub fn render(tab: &Tab, cx: &App) -> Option<AnyElement> {
    let (comparison, role) = tab.listing()?.read(cx).comparison()?;
    let comparison = comparison.read(cx);
    let theme = cx.theme();
    let width = f32::from(comparison.listing(role).read(cx).measured_width());
    let short = width > 0. && width < SHORT_BELOW;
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
    let selecting = (role == Role::Master)
        .then(|| comparison.shown.as_ref())
        .flatten()
        .map(|_| render_selecting(comparison, short, theme));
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

/// The button, and what it leaves out.
fn render_selecting(comparison: &Comparison, short: bool, theme: &Colors) -> Div {
    let to_copy = comparison.shown.as_ref().map(|shown| &shown.to_copy);
    let n = to_copy.map_or(0, |picked| picked.items.len());
    let left_out = to_copy.map_or(&[][..], |picked| &picked.left_out);
    let enabled = n > 0;
    let (accent, hover) = (theme.accent, theme.accent.opacity(0.32));
    let count = number(n);
    let text = match n {
        0 => tr("Nothing to Copy").to_string(),
        _ if short => tf!("Select {count}"),
        _ => tf!("Select {count} to Copy"),
    };
    let button = div()
        .id("compare-select")
        .flex_none()
        .h(px(22.))
        .px(px(10.))
        .flex()
        .items_center()
        .rounded(px(5.))
        .border_1()
        .border_color(accent.opacity(0.6))
        .bg(accent.opacity(0.2))
        .text_size(px(12.5))
        .whitespace_nowrap()
        .child(text)
        .when(!enabled, |d| d.opacity(0.5))
        .when(enabled, |d| {
            d.cursor_pointer()
                .hover(move |s| s.bg(hover))
                .on_click(|_, window, cx| window.dispatch_action(Box::new(SelectToCopy), cx))
        })
        .tooltip(wrapped_tooltip(vec![
            tr("Selects what the copy is missing, what is older there, and what has another size.")
                .into(),
            tr("Then right-click one of them and choose Copy to Other Pane.").into(),
        ]));
    let reasons = left_out_reasons(left_out);
    div()
        .h(px(30.))
        .flex()
        .items_center()
        .gap(px(9.))
        .child(button)
        .children(left_out_line(left_out, short).map(|line| {
            div()
                .id("compare-left-out")
                .flex_1()
                .min_w_0()
                .text_size(px(11.5))
                .line_height(px(14.))
                .text_color(theme.text_muted)
                .line_clamp(2)
                .child(line)
                .tooltip(wrapped_tooltip(reasons))
        }))
}
