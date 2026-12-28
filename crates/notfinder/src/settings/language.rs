//! The "Language" row of Settings › General (docs/specs/42-languages.md):
//! the language of macOS, or one of NotFinder's own.

use gpui::{prelude::*, px, AnyElement, App, SharedString};
use nf_i18n::{tf, tr, Language};

use super::widgets::{row, segment, segments};
use crate::theme::ActiveTheme;

pub fn row_element(cx: &App) -> AnyElement {
    let theme = cx.theme();
    let current = crate::prefs::prefs(cx).interface.language();
    let choices = std::iter::once(None).chain(Language::all().map(Some));
    let buttons = choices.map(|choice| {
        let label: SharedString = match choice {
            None => tf!("Like macOS ({})", crate::language::system().own_name()).into(),
            Some(language) => language.own_name().into(),
        };
        let id = format!(
            "settings-language-{}",
            choice.map_or("system", Language::code)
        );
        segment(SharedString::from(id), label, choice == current, theme).on_click(
            move |_, _, cx| crate::prefs::update(cx, |p| p.interface.set_language(choice)),
        )
    });
    row(
        tr("Language"),
        tr(
            "The language of menus, buttons and messages. The names of your files and folders \
             stay as they are.",
        ),
        // With many languages the choices go on in a second line.
        segments(buttons, theme).flex_wrap().max_w(px(420.)),
        theme,
    )
    .into_any_element()
}
