//! A sidebar row (spec 13 "Sidebar item rows"): 16 px icon and label, or
//! the icon alone in the rail. Shared by every section.

use std::path::PathBuf;

use gpui::{
    div, img, prelude::*, px, App, ClickEvent, Div, ElementId, IntoElement, ParentElement,
    SharedString, Stateful, Styled, Window,
};

use super::SectionContext;
use crate::pane::TabLocation;
use crate::theme::ActiveTheme;

#[derive(Clone)]
pub struct SidebarItem {
    pub id: ElementId,
    pub label: SharedString,
    /// Shown in the tooltip and used for the real macOS icon.
    pub path: Option<PathBuf>,
    /// Glyph for items without a file icon (servers, actions).
    pub glyph: Option<&'static str>,
    pub location: TabLocation,
}

/// Draw `item`. `on_click` runs when the row is clicked.
pub fn render_item(
    item: &SidebarItem,
    context: &SectionContext,
    cx: &mut App,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let theme = cx.theme().clone();
    let is_current = context.current.as_ref() == Some(&item.location);
    let icon = item
        .path
        .as_ref()
        .and_then(|p| crate::icons::path_icon(p, cx));
    let icon_el = match (icon, item.glyph) {
        (Some(image), _) => img(image).size(px(16.)).flex_none().into_any_element(),
        (None, Some(glyph)) => div()
            .w(px(16.))
            .flex_none()
            .text_center()
            .child(glyph)
            .into_any_element(),
        (None, None) => div().size(px(16.)).flex_none().into_any_element(),
    };
    let home = nf_core::places::home_dir();
    let path_text = item
        .path
        .as_ref()
        .map(|p| nf_core::places::abbreviate_home(p, &home));
    let tooltip_text = match (&path_text, context.rail) {
        (Some(path), true) => format!("{}\n{path}", item.label),
        (Some(path), false) if path.as_str() != item.label.as_ref() => path.clone(),
        _ => item.label.to_string(),
    };
    let (hover, pressed) = (theme.sidebar_hover, theme.pressed);
    div()
        .id(item.id.clone())
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.))
        .rounded(px(6.))
        .py(px(4.))
        .text_size(px(13.))
        .cursor_pointer()
        .when(context.rail, |d| d.mx(px(4.)).justify_center())
        .when(!context.rail, |d| d.mx(px(8.)).px(px(8.)))
        .when(is_current, |d| {
            d.bg(theme.sidebar_current)
                .text_color(theme.sidebar_current_text)
        })
        .when(!is_current, |d| {
            d.text_color(theme.sidebar_text)
                .hover(move |s| s.bg(hover))
                .active(move |s| s.bg(pressed))
        })
        .child(icon_el)
        .when(!context.rail, |d| {
            d.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(item.label.clone()),
            )
        })
        .tooltip(crate::ui::tooltip(tooltip_text))
        .on_click(on_click)
}
