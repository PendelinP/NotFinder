//! The path bar under the tab strip (spec 14 "Path bar"): back/forward,
//! a breadcrumb of the current folder, and the pane toolbar on the right.

use gpui::{
    div, prelude::*, px, Context, IntoElement, ParentElement, SharedString, Styled, Window,
};

use super::location::TabLocation;
use super::tab::Tab;
use crate::theme::ActiveTheme;
use crate::ui::{icon_button, tooltip};

pub(super) fn render(tab: &Tab, window: &mut Window, cx: &mut Context<Tab>) -> impl IntoElement {
    let theme = cx.theme().clone();
    let back = icon_button("path-back", "‹", tab.can_go_back(), cx)
        .tooltip(tooltip("Back"))
        .on_click(cx.listener(|tab, _, _, cx| tab.go_back(cx)));
    let forward = icon_button("path-forward", "›", tab.can_go_forward(), cx)
        .tooltip(tooltip("Forward"))
        .on_click(cx.listener(|tab, _, _, cx| tab.go_forward(cx)));

    div()
        .flex_none()
        .w_full()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(4.))
        .px(px(8.))
        .py(px(4.))
        .bg(theme.background)
        .border_b_1()
        .border_color(theme.border)
        .child(back)
        .child(forward)
        .child(breadcrumb(tab, cx))
        .child(super::toolbar::render(tab, window, cx))
}

/// Segments from the disk root to the current folder; click to go there.
fn breadcrumb(tab: &Tab, cx: &mut Context<Tab>) -> impl IntoElement {
    let theme = cx.theme().clone();
    let segments = segments(tab.location(), &crate::sidebar::boot_volume_name(cx));
    let last = segments.len().saturating_sub(1);
    let hover = theme.hover;
    div()
        .id("breadcrumb")
        .flex_1()
        .min_w_0()
        .flex()
        .flex_row()
        .items_center()
        .overflow_x_scroll()
        .text_size(px(13.))
        .children(
            segments
                .into_iter()
                .enumerate()
                .flat_map(move |(i, (label, location))| {
                    let separator =
                        (i > 0).then(|| div().px(px(2.)).text_color(theme.text_dim).child("/"));
                    let is_current = i == last;
                    let segment = div()
                        .id(("crumb", i))
                        .flex_none()
                        .h(px(20.))
                        .px(px(4.))
                        .flex()
                        .items_center()
                        .rounded(px(4.))
                        .whitespace_nowrap()
                        .text_color(if is_current {
                            theme.text
                        } else {
                            theme.text_muted
                        })
                        .hover(move |s| s.bg(hover))
                        .child(label)
                        .when(!is_current, |d| {
                            d.cursor_pointer()
                                .on_click(cx.listener(move |tab, _, _, cx| {
                                    tab.navigate(location.clone(), None, cx);
                                }))
                        });
                    [
                        separator.map(|s| s.into_any_element()),
                        Some(segment.into_any_element()),
                    ]
                    .into_iter()
                    .flatten()
                }),
        )
}

/// Labels and locations of the breadcrumb, root first.
fn segments(location: &TabLocation, boot_name: &str) -> Vec<(SharedString, TabLocation)> {
    // A results tab shows its query instead of a path (spec 40 F19).
    if let TabLocation::SearchResults(query) = location {
        let label = format!("Search results for “{}”", query.text);
        return vec![(label.into(), location.clone())];
    }
    let mut out = Vec::new();
    let mut current = Some(location.clone());
    while let Some(loc) = current {
        let label = loc.title(boot_name);
        current = loc.parent();
        out.push((label.into(), loc));
    }
    out.reverse();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn breadcrumb_segments() {
        let segs = segments(&TabLocation::local("/Users/me/Docs"), "Macintosh HD");
        let labels: Vec<_> = segs.iter().map(|(l, _)| l.to_string()).collect();
        assert_eq!(labels, vec!["Macintosh HD", "Users", "me", "Docs"]);
        assert_eq!(segs[1].1, TabLocation::local("/Users"));
    }
}
