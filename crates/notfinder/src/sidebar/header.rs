//! Section headers (spec 13 "Section order and headers"): a disclosure
//! triangle, the upper-case title, an optional trailing control (Bookmarks'
//! **+**); a click folds the section, dragging it moves the section
//! (spec 40 F40, `sections.rs`). In the icon rail headers become 1 px
//! dividers. Shared by the sidebar frame and by Groups, which draws one
//! header per group.

use gpui::{div, prelude::*, px, App, Div, FontWeight, MouseButton, SharedString, Stateful};

use super::item::{triangle, Handler};
use super::motion::{Fold, Motions};
use super::{Emit, SidebarEvent, SidebarTarget};
use crate::theme::ActiveTheme;

/// Blank space above a header's title.
pub const SPACE_ABOVE: f32 = 16.0;

/// A small control at the right end of a header.
#[derive(Clone, Copy, Debug)]
pub struct HeaderAccessory {
    pub glyph: &'static str,
    pub tooltip: &'static str,
}

pub struct Header {
    /// The key the folded state is stored under (`collapsed_sections`).
    pub key: SharedString,
    pub title: SharedString,
    pub accessory: Option<(HeaderAccessory, Handler)>,
    /// Right-click target (group headers).
    pub menu: Option<(SidebarTarget, Emit)>,
    /// Where a click starts folding.
    pub motions: Motions,
}

pub fn render_header(header: Header, cx: &App) -> Stateful<Div> {
    let theme = cx.theme().clone();
    let collapsed = crate::prefs::prefs(cx).sidebar.is_collapsed(&header.key);
    let key = header.key.clone();
    let accessory = header.accessory.map(|(accessory, on_click)| {
        let (hover_text, hover_bg) = (theme.text, theme.sidebar_hover);
        div()
            .id(SharedString::from(format!(
                "sidebar-header-accessory-{key}"
            )))
            .flex_none()
            .px(px(5.))
            .rounded(px(4.))
            .text_size(px(14.))
            .font_weight(FontWeight::NORMAL)
            .text_color(theme.text_dim)
            .hover(move |s| s.text_color(hover_text).bg(hover_bg))
            .child(accessory.glyph)
            .tooltip(crate::ui::tooltip(accessory.tooltip))
            // Not a press on the header, which could drag the section.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                on_click(window, cx);
            })
    });
    let (motions, fold) = (header.motions, Fold::Section(header.key.clone()));
    let turned = match motions.get(&fold) {
        Some(motion) => motion.triangle(),
        None if collapsed => 0.0,
        None => 1.0,
    };
    let toggle_key = header.key.clone();
    let id = SharedString::from(format!("sidebar-header-{}", header.key));
    let mut el = div()
        .id(id.clone())
        .group(id.clone())
        .flex()
        .flex_row()
        .items_center()
        .gap(px(4.))
        .px(px(12.))
        .pt(px(SPACE_ABOVE))
        .pb(px(4.))
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(theme.sidebar_heading)
        .cursor_pointer()
        .hover(|s| s.text_color(theme.text))
        .child(div().flex_none().w(px(10.)).child(triangle(
            turned,
            theme.sidebar_heading,
            id,
            theme.text,
        )))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(header.title.to_uppercase()),
        )
        .children(accessory)
        .on_click(move |_, _, cx| {
            crate::prefs::update(cx, |p| p.sidebar.toggle_collapsed(&toggle_key));
            motions.start(fold.clone(), collapsed);
        });
    if let Some((target, emit)) = header.menu {
        el = el.on_mouse_down(MouseButton::Right, move |event, _, cx| {
            cx.stop_propagation();
            emit(
                SidebarEvent::ContextMenu {
                    position: event.position,
                    target: target.clone(),
                },
                cx,
            );
        });
    }
    el
}

/// The 1 px divider that replaces headers in the icon rail.
pub fn rail_divider(cx: &App) -> Div {
    div().h(px(1.)).mx(px(8.)).my(px(4.)).bg(cx.theme().border)
}

/// A dim hint shown in an empty section ("Click + to pin a folder").
pub fn empty_hint(text: &'static str, cx: &App) -> Div {
    div()
        .px(px(24.))
        .py(px(3.))
        .text_size(px(12.))
        .text_color(cx.theme().text_dim)
        .truncate()
        .child(text)
}
