//! The filter box and the "Filter" pill in the pane's bottom-right corner
//! (spec 31 §1 "UI", spec 14 "Filter pill and filter box placement").

use gpui::{div, prelude::*, px, AnyElement, App, Context, MouseButton, Window};
use nf_core::format::format_count;
use nf_i18n::tr;

use super::Listing;
use crate::pane::TabLocation;
use crate::theme::ActiveTheme;

/// Distance from the pane's bottom-right corner.
const INSET: f32 = 16.;
/// The box's height; the pill is a little lower.
const HEIGHT: f32 = 32.;

/// How much of the pane's bottom the box or the pill covers.
pub(super) fn covered(this: &Listing, cx: &App) -> f32 {
    let shown = this.filter.open || crate::prefs::prefs(cx).explorer.filter_button;
    if shown {
        INSET + HEIGHT
    } else {
        0.0
    }
}

/// The box while the filter is open, else the pill (when enabled).
pub(super) fn render(
    this: &mut Listing,
    window: &mut Window,
    cx: &mut Context<Listing>,
) -> Option<AnyElement> {
    if std::mem::take(&mut this.filter.refocus) && window.focused(cx).is_none() {
        window.focus(&this.focus_handle);
    }
    if let Some(cut) = this.flat.take_cut_notice() {
        cx.defer(move |cx| crate::notices::show(cx, cut));
    }
    if matches!(this.location, TabLocation::Settings) {
        return None;
    }
    let theme = cx.theme().clone();
    if this.filter.open {
        if let Some(input) = this.filter.input.clone() {
            let label_color = if this.filter.has_operator() {
                theme.accent
            } else {
                theme.text_muted
            };
            let count = if this.filter.is_searching_content() || this.is_reading_media() {
                tr("searching…").to_string()
            } else {
                format_count(this.order.len(), tr("item"), tr("items"))
            };
            let element = div()
                .id("filter-box")
                .absolute()
                .bottom(px(INSET))
                .right(px(INSET))
                .w(px(340.))
                .px(px(10.))
                .py(px(4.))
                .flex()
                .flex_row()
                .items_center()
                .gap(px(8.))
                .rounded(px(8.))
                .bg(theme.surface.opacity(0.95))
                .border_1()
                .border_color(theme.accent)
                .shadow_lg()
                .text_size(px(13.))
                .occlude()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
                .child(
                    div()
                        .flex_none()
                        .text_color(label_color)
                        .child(tr("Filter")),
                )
                .child(div().flex_1().min_w_0().child(input))
                .child(
                    div()
                        .flex_none()
                        .text_size(px(11.))
                        .text_color(theme.text_muted)
                        .child(count),
                );
            return Some(element.into_any_element());
        }
    }
    if !crate::prefs::prefs(cx).explorer.filter_button {
        return None;
    }
    let (border, accent, text) = (theme.border_strong, theme.accent, theme.text);
    let pill = div()
        .id("filter-pill")
        .absolute()
        .bottom(px(INSET))
        .right(px(INSET))
        .px(px(10.))
        .py(px(3.))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(5.))
        .rounded(px(12.))
        .bg(theme.surface.opacity(0.9))
        .border_1()
        .border_color(border)
        .text_size(px(12.))
        .text_color(theme.text_muted)
        .cursor_pointer()
        .occlude()
        .hover(move |s| s.text_color(text).border_color(accent))
        .child("⌕")
        .child(tr("Filter"))
        .on_click(cx.listener(|this, _, window, cx| this.open_filter("", window, cx)));
    Some(pill.into_any_element())
}
