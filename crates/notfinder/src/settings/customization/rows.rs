//! Customization › List Rows (docs/specs/40-extended-features.md F39): the
//! two colours of alternate rows in List view, and back to the theme's.

use gpui::{div, prelude::*, px, AnyElement, Context};
use nf_i18n::tr;

use super::super::capture::HexTarget;
use super::super::widgets::{self, card, row};
use super::super::SettingsView;
use super::colors::color_block;
use crate::theme::{self as app_theme, ActiveTheme};

pub fn render(view: &mut SettingsView, cx: &mut Context<SettingsView>) -> AnyElement {
    let theme = cx.theme().clone();
    let mut rows = Vec::new();
    if !crate::prefs::prefs(cx).listing.alternate_row_colors {
        rows.push(
            div()
                .px(px(16.))
                .py(px(10.))
                .child(widgets::note(
                    tr(
                        "These show in List view once Alternate row colors is on, in General › \
                     Explorer.",
                    ),
                    &theme,
                ))
                .into_any_element(),
        );
    }
    rows.push(color_block(
        view,
        HexTarget::Row,
        "row-color",
        tr("Row color"),
        tr("The first row and every second one after it."),
        cx,
    ));
    rows.push(color_block(
        view,
        HexTarget::AlternateRow,
        "alternate-row-color",
        tr("Alternate row color"),
        tr("The rows in between."),
        cx,
    ));
    rows.push(
        row(
            tr("Follow the theme"),
            tr(
                "Until you pick a color, the rows use the theme's background and a light shade \
             of it.",
            ),
            widgets::destructive_button("row-colors-reset", tr("Reset"), &theme).on_click(
                cx.listener(|this, _, _, cx| {
                    this.cancel_capture(cx);
                    app_theme::update(cx, |c| {
                        let theme = c.theme.clone();
                        *c.row_colors.picked_mut(&theme) = Default::default();
                    });
                }),
            ),
            &theme,
        )
        .into_any_element(),
    );
    card(
        tr("List Rows"),
        Some(tr(
            "The two row colors of List view. Light and dark themes each keep their own.",
        )),
        rows,
        &theme,
    )
    .into_any_element()
}
