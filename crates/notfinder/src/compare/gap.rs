//! The hatched gap in a list where only the other folder has an item
//! (spec 44 "Rows").

use gpui::{div, pattern_slash, prelude::*, px, AnyElement, Pixels};
use nf_i18n::tr;

use crate::listing::Gap;
use crate::theme::Colors;
use crate::ui::glyphs::{glyph, Glyph};

/// What a gap says. A missing file needs no words: the result next to it
/// has them.
pub fn text(gap: Gap) -> &'static str {
    match gap {
        Gap::Missing => "",
        Gap::Unread => tr("Couldn't be read"),
        Gap::Stopped => tr("Not read"),
    }
}

pub fn render(gap: Gap, row_height: Pixels, theme: &Colors) -> AnyElement {
    let hatch = pattern_slash(theme.text.opacity(0.09), 5., 6.);
    div()
        .w_full()
        .h(row_height)
        .px(px(8.))
        .py(px(3.))
        .child(
            div()
                .size_full()
                .rounded(px(4.))
                .bg(hatch)
                .px(px(8.))
                .flex()
                .items_center()
                .gap(px(6.))
                .text_size(px(12.))
                .text_color(theme.text_muted)
                .when(gap != Gap::Missing, |d| {
                    d.child(glyph(Glyph::MarkUnknown, 11., theme.text_muted))
                        .child(div().truncate().child(text(gap)))
                }),
        )
        .into_any_element()
}
