//! Customization › Colors (docs/specs/33-themes.md §3): Background, Sidebar,
//! Text and Mouseover as hex field + swatch grid, and the hex fields' typing
//! rules (shared with the List Rows and Menu sections).

use gpui::{div, prelude::*, px, AnyElement, Context, Keystroke};
use nf_i18n::tr;
use nf_theme::{Customization, Rgba, RowShades};

use super::super::capture::{self, Capture, HexKey, HexTarget, HEX_MAX};
use super::super::widgets::{self, card};
use super::super::SettingsView;
use crate::theme::{self as app_theme, ActiveTheme};

/// The colour a hex target currently has.
pub fn current(target: HexTarget, c: &Customization) -> Rgba {
    let p = &c.theme.palette;
    match target {
        HexTarget::Background => p.background,
        HexTarget::Sidebar => c.sidebar_color.shown(&c.theme),
        HexTarget::Text => p.text,
        HexTarget::Hover => p.hover,
        HexTarget::Row => RowShades::new(&c.theme, &c.row_colors).plain.background,
        HexTarget::AlternateRow => RowShades::new(&c.theme, &c.row_colors).alternate.background,
        HexTarget::MenuBackground => c.menu.background,
        HexTarget::MenuText => c.menu.text,
    }
}

/// Set one colour. A palette edit changes only that role; the theme then
/// no longer equals a preset. The sidebar's and the row colours lie on top
/// of the theme and count for the themes as light or dark as this one. A
/// menu colour makes the menu custom.
pub fn apply(target: HexTarget, color: Rgba, c: &mut Customization) {
    let color = color.opaque();
    let mut theme = c.theme.clone();
    let p = &mut theme.palette;
    match target {
        HexTarget::Background => p.background = color,
        HexTarget::Sidebar => {
            *c.sidebar_color.picked_mut(&theme) = Some(color);
            return;
        }
        HexTarget::Text => p.text = color,
        HexTarget::Hover => p.hover = color,
        HexTarget::Row => {
            c.row_colors.picked_mut(&theme).plain = Some(color);
            return;
        }
        HexTarget::AlternateRow => {
            c.row_colors.picked_mut(&theme).alternate = Some(color);
            return;
        }
        HexTarget::MenuBackground => return c.menu.set_background(color),
        HexTarget::MenuText => return c.menu.set_text(color),
    }
    if !theme.same_colors(&c.theme) {
        theme.name = "Custom".to_string();
        c.set_theme(theme);
    }
}

/// A key press in a hex field.
pub fn on_hex_key(
    view: &mut SettingsView,
    target: HexTarget,
    mut typed: String,
    keystroke: &Keystroke,
    cx: &mut Context<SettingsView>,
) {
    let mut error = false;
    match capture::hex_key(keystroke) {
        HexKey::Ignore => return,
        HexKey::Cancel => {
            view.capture = None;
            cx.notify();
            return;
        }
        HexKey::Digit(c) => {
            if typed.len() < HEX_MAX {
                typed.push(c);
            }
        }
        HexKey::Backspace => {
            typed.pop();
        }
        HexKey::Apply => match capture::parse_hex_input(&typed) {
            Some(color) => {
                view.capture = None;
                app_theme::update(cx, |c| apply(target, color, c));
                cx.notify();
                return;
            }
            None => error = true,
        },
    }
    view.capture = Some(Capture::Hex {
        target,
        typed,
        error,
    });
    cx.notify();
}

/// Back to the theme's sidebar colour, for themes as light or dark as the
/// current one.
fn reset_sidebar(c: &mut Customization) {
    let theme = c.theme.clone();
    *c.sidebar_color.picked_mut(&theme) = None;
}

/// "Reset" next to the hex field of a picked sidebar colour. Without one
/// there is nothing to reset, and no button.
fn sidebar_reset_button(cx: &mut Context<SettingsView>) -> Option<AnyElement> {
    let custom = app_theme::customization(cx);
    custom.sidebar_color.picked(&custom.theme)?;
    let theme = cx.theme().clone();
    let button = widgets::destructive_button("sidebar-color-reset", tr("Reset"), &theme).on_click(
        cx.listener(|this, _, _, cx| {
            this.cancel_capture(cx);
            app_theme::update(cx, reset_sidebar);
        }),
    );
    Some(button.into_any_element())
}

/// The switch below the swatches: everything else in the sidebar's colour
/// has the picked one too, or keeps the theme's. Like "Reset" it is only
/// there while a colour is picked.
fn sidebar_areas_row(cx: &mut Context<SettingsView>) -> Option<AnyElement> {
    let custom = app_theme::customization(cx);
    custom.sidebar_color.picked(&custom.theme)?;
    let only_sidebar = custom.sidebar_color.only_sidebar;
    let theme = cx.theme();
    let switch =
        widgets::switch("sidebar-color-areas", !only_sidebar, theme).on_click(move |_, _, cx| {
            app_theme::update(cx, |c| c.sidebar_color.only_sidebar = !only_sidebar)
        });
    let row = widgets::row(
        tr("Tabs, path bar and inspector too"),
        tr("Off: only the sidebar has this color."),
        switch,
        theme,
    );
    Some(row.p(px(0.)).into_any_element())
}

/// One colour block: title and description, the hex field, the swatches.
pub fn color_block(
    view: &SettingsView,
    target: HexTarget,
    id: &'static str,
    title: &'static str,
    description: &'static str,
    cx: &mut Context<SettingsView>,
) -> AnyElement {
    let theme = cx.theme().clone();
    let value = current(target, app_theme::customization(cx));
    let (reset, areas) = match target {
        HexTarget::Sidebar => (sidebar_reset_button(cx), sidebar_areas_row(cx)),
        _ => (None, None),
    };
    let field = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.))
        .children(reset)
        .child(super::hex_field_for(view, target, id, cx));
    let view_handle = cx.weak_entity();
    let grid = widgets::swatch_grid(id, Some(value), &theme, move |color, cx| {
        app_theme::update(cx, |c| apply(target, color, c));
        // A swatch click ends typing in that colour's hex field.
        view_handle
            .update(cx, |view, cx| {
                if matches!(&view.capture, Some(Capture::Hex { target: t, .. }) if *t == target) {
                    view.cancel_capture(cx);
                }
            })
            .ok();
    });
    div()
        .px(px(16.))
        .py(px(12.))
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(widgets::row(title, description, field, &theme).p(px(0.)))
        .child(grid)
        .children(areas)
        .into_any_element()
}

pub fn render(view: &mut SettingsView, cx: &mut Context<SettingsView>) -> AnyElement {
    let theme = cx.theme().clone();
    let matching = app_theme::customization(cx).match_appearance.enabled;
    let mut rows = vec![
        color_block(
            view,
            HexTarget::Background,
            "color-background",
            tr("Background"),
            tr("The main window and the file list."),
            cx,
        ),
        color_block(
            view,
            HexTarget::Sidebar,
            "color-sidebar",
            tr("Sidebar"),
            tr("Light and dark themes each keep their own."),
            cx,
        ),
        color_block(
            view,
            HexTarget::Text,
            "color-text",
            tr("Text"),
            tr("Primary text."),
            cx,
        ),
        color_block(
            view,
            HexTarget::Hover,
            "color-hover",
            tr("Mouseover"),
            tr("The highlight behind hovered rows and buttons."),
            cx,
        ),
    ];
    if matching {
        rows.insert(
            0,
            div()
                .px(px(16.))
                .py(px(10.))
                .child(widgets::note(
                    tr(
                        "Match macOS appearance is on: Background, Text and Mouseover are \
                     replaced the next time the appearance switches. Sidebar stays.",
                    ),
                    &theme,
                ))
                .into_any_element(),
        );
    }
    card(
        tr("Colors"),
        Some(tr(
            "Core interface colors; each edit changes only that color.",
        )),
        rows,
        &theme,
    )
    .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use nf_theme::presets;

    #[test]
    fn editing_one_role_changes_only_that_role() {
        let mut c = Customization::default();
        c.set_theme(presets::by_name("Nord").unwrap());
        let before = c.theme.palette;
        apply(HexTarget::Background, Rgba::hex(0x101010), &mut c);
        assert_eq!(c.theme.palette.background, Rgba::hex(0x101010));
        assert_eq!(c.theme.palette.sidebar, before.sidebar);
        assert_eq!(c.theme.palette.surface, before.surface);
        assert_eq!(c.theme.name, "Custom");
        assert_eq!(presets::matching(&c.theme), None);
    }

    #[test]
    fn the_sidebar_colour_leaves_the_theme_alone() {
        let white = Rgba::hex(0xffffff);
        let github = presets::by_name("GitHub Light").unwrap();
        let mut c = Customization::default();
        c.set_theme(github.clone());
        let before = c.clone();
        assert_eq!(current(HexTarget::Sidebar, &c), github.palette.sidebar);

        apply(HexTarget::Sidebar, white, &mut c);
        assert_eq!(current(HexTarget::Sidebar, &c), white);
        assert_eq!(c.theme, github);
        // A dark theme has its own, and the light one is back afterwards.
        c.set_theme(presets::by_name("Nord").unwrap());
        assert_ne!(current(HexTarget::Sidebar, &c), white);
        reset_sidebar(&mut c);
        c.set_theme(github);
        assert_eq!(current(HexTarget::Sidebar, &c), white);

        reset_sidebar(&mut c);
        assert_eq!(c, before);
    }

    /// The dark themes may still need it, and the next colour gets it too.
    #[test]
    fn reset_keeps_whether_the_colour_is_for_the_sidebar_alone() {
        let mut c = Customization::default();
        c.set_theme(presets::by_name("GitHub Light").unwrap());
        apply(HexTarget::Sidebar, Rgba::hex(0xffffff), &mut c);
        assert!(!c.sidebar_color.only_sidebar);
        c.sidebar_color.only_sidebar = true;

        apply(HexTarget::Sidebar, Rgba::hex(0xfafafa), &mut c);
        assert!(c.sidebar_color.only_sidebar);
        reset_sidebar(&mut c);
        assert!(c.sidebar_color.only_sidebar);
        assert_eq!(c.colors(), c.theme.colors());
    }

    #[test]
    fn row_colours_leave_the_theme_alone() {
        let mut c = Customization::default();
        c.set_theme(presets::by_name("Nord").unwrap());
        apply(HexTarget::AlternateRow, Rgba::hex(0x223344), &mut c);
        assert_eq!(current(HexTarget::AlternateRow, &c), Rgba::hex(0x223344));
        assert_eq!(current(HexTarget::Row, &c), c.theme.palette.background);
        assert_eq!(presets::matching(&c.theme), Some("Nord"));
        // A light theme has its own.
        c.set_theme(presets::by_name("Mint").unwrap());
        assert_ne!(current(HexTarget::AlternateRow, &c), Rgba::hex(0x223344));
    }

    #[test]
    fn menu_colours_become_custom() {
        let mut c = Customization::default();
        apply(HexTarget::MenuText, Rgba::hex(0xff0000), &mut c);
        assert!(c.menu.custom);
        assert_eq!(current(HexTarget::MenuText, &c), Rgba::hex(0xff0000));
        assert_eq!(c.theme, nf_theme::Theme::default());
    }
}
