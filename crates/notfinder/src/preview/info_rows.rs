//! How the rows of the Information section and of Get Info look (spec 32
//! §6): a muted label and a value on one line, except for paths and tags,
//! which take as many lines as they need.

use gpui::{div, prelude::*, px, App, Div, SharedString};
use nf_core::info::{Row, Value};
use nf_core::tags::Tag;

use crate::listing::fit_text;
use crate::theme::Colors;

const LABEL_WIDTH: f32 = 84.0;
/// Between a label and its value.
const LABEL_GAP: f32 = 8.0;
const TEXT_SIZE: f32 = 12.0;
const DOT: f32 = 9.0;
/// Between a tag's dot and its name.
const DOT_GAP: f32 = 6.0;
/// Between two tags on a line.
const TAG_GAP: f32 = 12.0;

/// The room for a value in rows `width` wide.
pub fn value_width(width: f32) -> f32 {
    width - LABEL_WIDTH - LABEL_GAP
}

/// The rows in `width`.
pub fn rows(rows: &[Row], width: f32, theme: &Colors, cx: &App) -> Div {
    table(rows.iter().map(|(label, value)| {
        let value = match value {
            Value::Text(text) => text_value(text.clone(), theme),
            Value::Path(path) => path_value(path.clone(), theme),
            Value::Tags(tags) => tags_value(tags.as_deref(), value_width(width), theme, cx),
        };
        row(label, value, theme)
    }))
}

pub fn table(rows: impl IntoIterator<Item = Div>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .text_size(px(TEXT_SIZE))
        .children(rows)
}

pub fn row(label: &'static str, value: Div, theme: &Colors) -> Div {
    div()
        .flex()
        .flex_row()
        .gap(px(LABEL_GAP))
        .child(
            div()
                .flex_none()
                .w(px(LABEL_WIDTH))
                .text_color(theme.text_muted)
                .child(label),
        )
        .child(value.flex_1().min_w_0())
}

pub fn text_value(text: impl Into<SharedString>, theme: &Colors) -> Div {
    div().truncate().text_color(theme.text).child(text.into())
}

/// A whole path, wrapped at its slashes where possible.
pub fn path_value(path: impl Into<SharedString>, theme: &Colors) -> Div {
    div().text_color(theme.text).child(path.into())
}

/// All tags with their colours, in the order they were added. A name that
/// is wider than a line, `width`, is cut off.
pub fn tags_value(tags: Option<&[Tag]>, width: f32, theme: &Colors, cx: &App) -> Div {
    let tags = match tags {
        None => return text_value("…", theme),
        Some([]) => return text_value("--", theme),
        Some(tags) => tags,
    };
    div()
        .flex()
        .flex_row()
        .flex_wrap()
        .gap_x(px(TAG_GAP))
        .text_color(theme.text)
        .children(tags.iter().map(|tag| {
            let dot = div().flex_none().size(px(DOT)).rounded_full();
            let dot = match crate::tags::rgb(tag.color) {
                Some(rgb) => dot.bg(gpui::rgb(rgb)),
                None => dot.border_1().border_color(theme.text_muted),
            };
            let name = fit_text(tag.name.clone(), width - DOT - DOT_GAP, TEXT_SIZE, cx);
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(DOT_GAP))
                .child(dot)
                .child(div().whitespace_nowrap().child(name))
        }))
}
