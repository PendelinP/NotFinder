//! Customization › App Icon (docs/specs/33-themes.md §5) and Icon Pack
//! (§6).

use gpui::{div, img, prelude::*, px, AnyElement, App, Context, PathPromptOptions, Window};
use nf_theme::{AppIcon, AppIconMode};

use super::super::widgets::{self, card};
use super::super::SettingsView;
use crate::theme::{self as app_theme, ActiveTheme};

/// Ask for a background image, copy it into the support folder and use it.
fn upload_background(cx: &mut App) {
    let paths = cx.prompt_for_paths(PathPromptOptions {
        files: true,
        directories: false,
        multiple: false,
        prompt: Some("Choose Background Image".into()),
    });
    cx.spawn(async move |cx| {
        let Ok(Ok(Some(paths))) = paths.await else {
            return;
        };
        let Some(source) = paths.into_iter().next() else {
            return;
        };
        let Ok(stored) = cx
            .background_executor()
            .spawn(async move {
                image::open(&source)?;
                app_theme::store_icon_image(&source)
            })
            .await
            .map_err(|e| {
                cx.update(|cx| {
                    crate::notices::show_error(
                        cx,
                        format!("Couldn't use that image as the icon background: {e}"),
                    )
                })
                .ok();
            })
        else {
            return;
        };
        cx.update(|cx| app_theme::update(cx, |c| c.app_icon = AppIcon::image(stored)))
            .ok();
    })
    .detach();
}

pub fn render_app_icon(
    _view: &mut SettingsView,
    _window: &mut Window,
    cx: &mut Context<SettingsView>,
) -> AnyElement {
    let theme = cx.theme().clone();
    let setting = app_theme::customization(cx).app_icon.clone();
    let current = (setting.mode == AppIconMode::Color)
        .then_some(setting.color)
        .flatten();
    let header = div()
        .px(px(16.))
        .py(px(14.))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(16.))
        .child(
            img(app_theme::dock_icon_preview(cx))
                .size(px(80.))
                .flex_none(),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(widgets::note(
                    "Pick a colour below or upload an image for the icon's background. PNG \
                     or JPG; square looks best.",
                    &theme,
                ))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .gap(px(8.))
                        .child(
                            widgets::button("app-icon-upload", "Upload Background…", &theme)
                                .on_click(|_, _, cx| upload_background(cx)),
                        )
                        .child(
                            widgets::destructive_button("app-icon-reset", "Reset", &theme)
                                .on_click(|_, _, cx| {
                                    app_theme::update(cx, |c| c.app_icon = AppIcon::default())
                                }),
                        ),
                ),
        )
        .into_any_element();
    let swatches = div()
        .px(px(16.))
        .py(px(12.))
        .child(widgets::swatch_grid(
            "app-icon-swatch",
            current,
            &theme,
            |color, cx| app_theme::update(cx, |c| c.app_icon = AppIcon::color(color)),
        ))
        .into_any_element();
    card(
        "App Icon",
        Some("The Dock icon."),
        vec![header, swatches],
        &theme,
    )
    .into_any_element()
}

/// After the pack changes: rebuild every icon.
pub fn icon_pack_changed(cx: &mut App) {
    crate::icons::clear_cache(cx);
}

fn choose_pack(cx: &mut App) {
    let paths = cx.prompt_for_paths(PathPromptOptions {
        files: false,
        directories: true,
        multiple: false,
        prompt: Some("Choose Icon Pack".into()),
    });
    cx.spawn(async move |cx| {
        let Ok(Ok(Some(paths))) = paths.await else {
            return;
        };
        let Some(folder) = paths.into_iter().next() else {
            return;
        };
        cx.update(|cx| {
            app_theme::update(cx, |c| c.icon_pack = Some(folder));
            icon_pack_changed(cx);
        })
        .ok();
    })
    .detach();
}

pub fn render_icon_pack(_view: &mut SettingsView, cx: &mut Context<SettingsView>) -> AnyElement {
    let theme = cx.theme().clone();
    let status = match app_theme::icon_pack::current(cx) {
        Some(path) => format!(
            "Current pack: {}",
            path.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.display().to_string())
        ),
        None => "Using macOS icons".to_string(),
    };
    let body = div()
        .px(px(16.))
        .py(px(12.))
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(div().text_color(theme.text).child(status))
        .child(
            div()
                .flex()
                .flex_row()
                .gap(px(8.))
                .child(
                    widgets::button("icon-pack-choose", "Choose Folder…", &theme)
                        .on_click(|_, _, cx| choose_pack(cx)),
                )
                .child(
                    widgets::button("icon-pack-clear", "Use macOS icons", &theme).on_click(
                        |_, _, cx| {
                            app_theme::update(cx, |c| c.icon_pack = None);
                            icon_pack_changed(cx);
                        },
                    ),
                ),
        )
        .child(widgets::note(
            "Name the images folder.png, file.png, <extension>.png (pdf.png, rs.png) and \
             applications, desktop, documents, downloads, pictures, music, movies, home or \
             computer for the sidebar. PNG, JPG, GIF, TIFF, BMP or WebP; square PNGs with \
             transparency work best. Missing images keep the macOS icon.",
            &theme,
        ))
        .into_any_element();
    card(
        "Icon Pack",
        Some("Replace macOS file icons with your own image set."),
        vec![body],
        &theme,
    )
    .into_any_element()
}
