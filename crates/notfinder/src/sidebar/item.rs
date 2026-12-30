//! A sidebar row (spec 13 "Sidebar item rows"): 16 px icon and label, or
//! the icon alone in the rail. Shared by every section.
//!
//! [`render_item`] draws a plain row. [`render_row`] adds what the richer
//! sections need: indentation and a disclosure slot for the folder trees
//! (spec 40 F01, waterfall), a trailing control (⏏), a generic folder icon.
//! The label is the part that shrinks: the leading slot and the trailing
//! control survive narrow widths (F02).

use std::f32::consts::FRAC_PI_2;
use std::path::PathBuf;
use std::rc::Rc;

use gpui::{
    div, img, prelude::*, px, radians, AnyElement, App, ClickEvent, Div, ElementId, Hsla,
    IntoElement, ParentElement, SharedString, Stateful, Styled, Svg, Transformation, Window,
};
use nf_i18n::tf;

use super::SectionContext;
use crate::pane::TabLocation;
use crate::theme::ActiveTheme;
use crate::ui::glyphs::{glyph, Glyph};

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

/// The slot left of the icon in a folder tree (F01, waterfall).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Disclosure {
    /// No slot at all (tree off).
    #[default]
    None,
    /// An empty slot of the triangle's width, so names line up.
    Spacer,
    /// The triangle, turned this far: 0 closed, 1 open, in between while
    /// it moves (`motion.rs`).
    Triangle(f32),
}

/// Width of the disclosure slot.
pub const DISCLOSURE_WIDTH: f32 = 12.0;

/// A click handler without the event (row actions, toggles, accessories).
pub type Handler = Rc<dyn Fn(&mut Window, &mut App)>;
pub type ToggleHandler = Handler;

/// Extras for [`render_row`].
#[derive(Default)]
pub struct RowStyle {
    /// Nesting level in a tree (0 = top-level row).
    pub depth: usize,
    /// Indentation per level in px.
    pub indent: f32,
    pub disclosure: Disclosure,
    /// Clicking the triangle (never navigates).
    pub on_toggle: Option<ToggleHandler>,
    /// Use the generic folder icon instead of the path's own icon
    /// (Recents, tree children).
    pub generic_folder_icon: bool,
    /// A control at the right end (the ⏏ eject button); hidden in the rail.
    pub trailing: Option<AnyElement>,
    /// Replaces the default tooltip.
    pub tooltip: Option<SharedString>,
    /// Never highlight this row (phones, servers, actions).
    pub never_current: bool,
    /// A monochrome icon instead of a file icon (Recents, spec 40 F27).
    pub icon: Option<Glyph>,
    /// A ready-made icon (computers in Network, spec 40 F34).
    pub image: Option<std::sync::Arc<gpui::RenderImage>>,
    /// Pale: there is nothing at the row's path.
    pub dimmed: bool,
}

/// Draw `item`. `on_click` runs when the row is clicked. With the Explorer
/// tree on it gets an empty disclosure slot, like other non-folder rows.
#[allow(dead_code)] // the simple row for new sections (saved searches)
pub fn render_item(
    item: &SidebarItem,
    context: &SectionContext,
    cx: &mut App,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    // With the Explorer tree on, plain rows get the spacer so names line up.
    let disclosure = if context.explorer_tree {
        Disclosure::Spacer
    } else {
        Disclosure::None
    };
    let style = RowStyle {
        disclosure,
        ..RowStyle::default()
    };
    render_row(item, context, style, cx, on_click)
}

/// Whether `item` is the active tab's current folder (exact match only;
/// the Disk Usage row is current for any folder of a disk usage tab).
pub fn is_current(item: &SidebarItem, context: &SectionContext) -> bool {
    match (&item.location, &context.current) {
        (TabLocation::DiskUsage(_), Some(TabLocation::DiskUsage(_))) => true,
        (location, current) => current.as_ref() == Some(location),
    }
}

/// The tooltip text: the friendly path, or label + path in the rail (or
/// when the label isn't the path).
pub fn tooltip_text(item: &SidebarItem, rail: bool) -> String {
    let home = nf_core::places::home_dir();
    let path_text = item
        .path
        .as_ref()
        .map(|p| nf_core::places::abbreviate_home(p, &home));
    match (&path_text, rail) {
        (Some(path), true) => format!("{}\n{path}", item.label),
        (Some(path), false) if path.as_str() != item.label.as_ref() => path.clone(),
        _ => item.label.to_string(),
    }
}

/// Draw `item` with tree indentation, a disclosure slot, a trailing
/// control and the other [`RowStyle`] options.
pub fn render_row(
    item: &SidebarItem,
    context: &SectionContext,
    style: RowStyle,
    cx: &mut App,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let theme = cx.theme().clone();
    let current = !style.never_current && is_current(item, context);
    let icon = if style.image.is_some() {
        style.image.clone()
    } else if style.generic_folder_icon {
        crate::icons::folder_icon(cx)
    } else {
        item.path
            .as_ref()
            .and_then(|p| crate::icons::path_icon(p, cx))
    };
    let icon_el = match (style.icon, icon, item.glyph) {
        // Monochrome icons take the accent, like Finder's sidebar symbols.
        (Some(icon), _, _) => {
            let color = if current {
                theme.sidebar_current_text
            } else {
                theme.accent
            };
            glyph(icon, 16., color).into_any_element()
        }
        (None, Some(image), _) => img(image).size(px(16.)).flex_none().into_any_element(),
        (None, None, Some(glyph)) => glyph_element(glyph),
        (None, None, None) => div().size(px(16.)).flex_none().into_any_element(),
    };
    let tooltip = style
        .tooltip
        .clone()
        .map(|t| t.to_string())
        .unwrap_or_else(|| tooltip_text(item, context.rail));
    let (hover, pressed) = (theme.sidebar_hover, theme.pressed);
    let rail = context.rail;
    let indent = if rail {
        0.0
    } else {
        style.depth as f32 * style.indent
    };
    let disclosure = (!rail)
        .then(|| disclosure_slot(item, style.disclosure, style.on_toggle.clone(), cx))
        .flatten();
    div()
        .id(item.id.clone())
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.))
        .rounded(px(6.))
        .py(px(4.))
        .text_size(px(crate::prefs::prefs(cx).listing.text_size()))
        .cursor_pointer()
        .when(rail, |d| d.mx(px(4.)).justify_center())
        .when(!rail, |d| d.mx(px(8.)).pl(px(8. + indent)).pr(px(8.)))
        .when(current, |d| {
            d.bg(theme.sidebar_current)
                .text_color(theme.sidebar_current_text)
        })
        .when(!current, |d| {
            d.text_color(theme.sidebar_text)
                .hover(move |s| s.bg(hover))
                .active(move |s| s.bg(pressed))
        })
        .when(style.dimmed, |d| d.opacity(0.6))
        .when_some(disclosure, |d, slot| d.gap(px(4.)).child(slot))
        .child(icon_el)
        .when(!rail, |d| {
            d.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(item.label.clone()),
            )
            .when_some(style.trailing, |d, trailing| d.child(trailing))
        })
        // Not under files that are about to be dropped here.
        .when(!cx.has_active_drag(), |d| {
            d.tooltip(crate::ui::tooltip(tooltip))
        })
        .on_click(on_click)
}

fn glyph_element(glyph: &'static str) -> AnyElement {
    div()
        .w(px(16.))
        .flex_none()
        .flex()
        .justify_center()
        .child(glyph)
        .into_any_element()
}

fn disclosure_slot(
    item: &SidebarItem,
    disclosure: Disclosure,
    on_toggle: Option<ToggleHandler>,
    cx: &App,
) -> Option<AnyElement> {
    let theme = cx.theme();
    let slot = div()
        .flex_none()
        .w(px(DISCLOSURE_WIDTH))
        .h(px(16.))
        .flex()
        .items_center()
        .justify_center();
    let turned = match disclosure {
        Disclosure::None => return None,
        Disclosure::Spacer => return Some(slot.into_any_element()),
        Disclosure::Triangle(turned) => turned,
    };
    let id = SharedString::from(format!("{}-disclosure", element_id_text(&item.id)));
    let triangle = triangle(turned, theme.text_dim, id.clone(), theme.text);
    Some(
        slot.id(id.clone())
            .group(id)
            .child(triangle)
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                if let Some(toggle) = &on_toggle {
                    toggle(window, cx);
                }
            })
            .into_any_element(),
    )
}

/// The disclosure triangle, `turned` from closed (0) to open (1). It takes
/// the `hover` colour while the pointer is over the element group `group`.
pub fn triangle(turned: f32, color: Hsla, group: SharedString, hover: Hsla) -> Svg {
    glyph(Glyph::Disclosure, 10., color)
        .with_transformation(Transformation::rotate(radians(turned * FRAC_PI_2)))
        .group_hover(group, move |s| s.text_color(hover))
}

fn element_id_text(id: &ElementId) -> String {
    match id {
        ElementId::Name(name) => name.to_string(),
        other => format!("{other:?}"),
    }
}

/// The ⏏ button at the right end of a volume row. `on_eject` runs instead
/// of the row's own click.
pub fn eject_button(
    id: impl Into<SharedString>,
    name: &str,
    cx: &App,
    on_eject: impl Fn(&mut Window, &mut App) + 'static,
) -> AnyElement {
    let theme = cx.theme();
    let (dim, hover_text, hover_bg) = (theme.text_dim, theme.text, theme.sidebar_hover);
    div()
        .id(ElementId::Name(id.into()))
        .flex_none()
        .px(px(3.))
        .rounded(px(4.))
        .text_size(px(11.))
        .text_color(dim)
        .hover(move |s| s.text_color(hover_text).bg(hover_bg))
        .child("⏏")
        .tooltip(crate::ui::tooltip(tf!("Eject “{name}”")))
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            on_eject(window, cx);
        })
        .into_any_element()
}
