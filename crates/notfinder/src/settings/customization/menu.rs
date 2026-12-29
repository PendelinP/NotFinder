//! Customization › Menu (docs/specs/33-themes.md §4): a live sample menu,
//! menu and letter colours, opacity and text size.

use gpui::{div, prelude::*, px, AnyElement, App, Context};
use nf_i18n::tr;

use super::super::capture::HexTarget;
use super::super::widgets::{self, card, row};
use super::super::SettingsView;
use super::colors::color_block;
use crate::theme::{self as app_theme, ActiveTheme};

/// The sample menu, drawn exactly like the real ones.
fn sample_menu(cx: &App) -> impl IntoElement {
    let style = app_theme::menu_style(cx);
    let hover = cx.theme().hover;
    let item = |label: &'static str, highlighted: bool| {
        div()
            .mx(px(4.))
            .px(px(10.))
            .py(px(3.))
            .rounded(px(4.))
            .when(highlighted, |d| d.bg(hover))
            .child(label)
    };
    div()
        .flex_none()
        .min_w(px(200.))
        .py(px(4.))
        .flex()
        .flex_col()
        .rounded(px(8.))
        .bg(style.background)
        .border_1()
        .border_color(style.border)
        .shadow_lg()
        .text_size(style.font_size)
        .text_color(style.text)
        .child(item(tr("Open"), false))
        .child(item(tr("Rename"), true))
        .child(item(tr("Add to Bookmarks"), false))
        .child(div().my(px(4.)).h(px(1.)).bg(style.border))
        .child(item(tr("Move to Trash"), false))
}

fn stepper(
    id: &'static str,
    value: String,
    step: fn(&mut nf_theme::MenuStyle, i32),
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    div()
        .flex()
        .flex_row()
        .items_center()
        .child(
            widgets::step_button((id, 0usize), "−", theme)
                .on_click(move |_, _, cx| app_theme::update(cx, |c| step(&mut c.menu, -1))),
        )
        .child(widgets::step_value(value, theme))
        .child(
            widgets::step_button((id, 1usize), "+", theme)
                .on_click(move |_, _, cx| app_theme::update(cx, |c| step(&mut c.menu, 1))),
        )
}

pub fn render(view: &mut SettingsView, cx: &mut Context<SettingsView>) -> AnyElement {
    let theme = cx.theme().clone();
    let menu = app_theme::customization(cx).menu.clone();
    let preview = div()
        .px(px(16.))
        .py(px(14.))
        .flex()
        .flex_row()
        .flex_wrap()
        .items_center()
        .gap_x(px(20.))
        .gap_y(px(12.))
        .child(sample_menu(cx))
        .child(
            div()
                .flex_1()
                .min_w(px(160.))
                .text_size(px(12.))
                .text_color(theme.text_muted)
                .child(tr(
                    "A live preview of NotFinder's own pop-up menus (right-click menus, the \
                     sidebar's menus, dropdowns). Until you pick a menu colour they follow \
                     the theme.",
                )),
        )
        .into_any_element();
    let rows = vec![
        preview,
        color_block(
            view,
            HexTarget::MenuBackground,
            "menu-background",
            tr("Menu color"),
            tr("The menu background."),
            cx,
        ),
        color_block(
            view,
            HexTarget::MenuText,
            "menu-text",
            tr("Letter color"),
            tr("The menu text."),
            cx,
        ),
        row(
            tr("Opacity"),
            tr("How opaque the menu background is."),
            stepper(
                "menu-opacity",
                format!("{} %", menu.opacity),
                nf_theme::MenuStyle::step_opacity,
                cx,
            ),
            &theme,
        )
        .into_any_element(),
        row(
            tr("Text size"),
            tr("The menu font size, 9–24 px."),
            stepper(
                "menu-size",
                format!("{} px", menu.font_size),
                nf_theme::MenuStyle::step_font_size,
                cx,
            ),
            &theme,
        )
        .into_any_element(),
    ];
    card(
        tr("Menu"),
        Some(tr("How NotFinder's pop-up menus look.")),
        rows,
        &theme,
    )
    .into_any_element()
}
