//! CSV / TSV previews (spec 32 §4.5): a small quoted-field parser (pure)
//! and a grid of fixed-width cells that scrolls both ways.

use std::sync::Arc;

use gpui::{
    div, prelude::*, px, uniform_list, AnyElement, FontWeight, ListHorizontalSizingBehavior,
    SharedString, UniformListScrollHandle,
};
use nf_i18n::tr;

use super::content::PreviewContent;
use crate::theme::Colors;

pub const MAX_ROWS: usize = 500;
pub const MAX_COLUMNS: usize = 40;
const CELL_WIDTH: f32 = 120.0;
const ROW_HEIGHT: f32 = 22.0;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    pub rows: Vec<Vec<SharedString>>,
    /// The widest row's column count (after the cap).
    pub columns: usize,
    /// Rows or columns were cut, or the file was longer than what was read.
    pub cut: bool,
}

impl Table {
    pub fn byte_size(&self) -> usize {
        self.rows
            .iter()
            .flat_map(|r| r.iter())
            .map(|c| c.len() + 24)
            .sum()
    }
}

/// Parse `text` separated by `sep`: a field starting with `"` is quoted
/// (`""` inside is a literal quote; separators and newlines inside are part
/// of the field). CR characters are ignored. Keeps at most 500 rows × 40
/// columns.
pub fn parse(text: &str, sep: char, truncated_file: bool) -> Table {
    let mut table = Table {
        cut: truncated_file,
        ..Table::default()
    };
    let mut row: Vec<SharedString> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut field_started = false;
    let mut chars = text.chars().peekable();
    let mut row_cut = false;

    let end_field = |row: &mut Vec<SharedString>, field: &mut String, cut: &mut bool| {
        if row.len() < MAX_COLUMNS {
            row.push(std::mem::take(field).into());
        } else {
            field.clear();
            *cut = true;
        }
    };

    while let Some(c) = chars.next() {
        if c == '\r' {
            continue;
        }
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    field.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(c);
            }
            continue;
        }
        match c {
            '"' if !field_started => {
                in_quotes = true;
                field_started = true;
            }
            c if c == sep => {
                end_field(&mut row, &mut field, &mut row_cut);
                field_started = false;
            }
            '\n' => {
                end_field(&mut row, &mut field, &mut row_cut);
                field_started = false;
                if table.rows.len() >= MAX_ROWS {
                    table.cut = true;
                    row.clear();
                    break;
                }
                table.columns = table.columns.max(row.len());
                table.rows.push(std::mem::take(&mut row));
            }
            c => {
                field.push(c);
                field_started = true;
            }
        }
    }
    if field_started || !field.is_empty() || !row.is_empty() {
        end_field(&mut row, &mut field, &mut row_cut);
        if table.rows.len() < MAX_ROWS {
            table.columns = table.columns.max(row.len());
            table.rows.push(row);
        } else {
            table.cut = true;
        }
    }
    table.cut |= row_cut;
    table
}

/// The grid: the first row is the header.
pub fn render(
    content: &Arc<PreviewContent>,
    table: &Table,
    scroll: &UniformListScrollHandle,
    theme: &Colors,
) -> AnyElement {
    let content = content.clone();
    let columns = table.columns.max(1);
    let width = px(CELL_WIDTH * columns as f32);
    let (border, surface, text, muted) =
        (theme.border, theme.surface, theme.text, theme.text_muted);
    let list = uniform_list(
        "preview-table-rows",
        table.rows.len(),
        move |range, _, _| {
            let PreviewContent::Table(table) = &*content else {
                return Vec::new();
            };
            range
                .map(|ix| {
                    let row = &table.rows[ix];
                    let header = ix == 0;
                    div()
                        .w(width)
                        .h(px(ROW_HEIGHT))
                        .flex()
                        .flex_row()
                        .when(header, |d| d.bg(surface).font_weight(FontWeight::SEMIBOLD))
                        .children((0..columns).map(|col| {
                            let cell = row.get(col).cloned().unwrap_or_default();
                            div()
                                .flex_none()
                                .w(px(CELL_WIDTH))
                                .h_full()
                                .px(px(6.))
                                .flex()
                                .items_center()
                                .border_r_1()
                                .border_b_1()
                                .border_color(border)
                                .text_color(if header { text } else { text.opacity(0.9) })
                                .child(div().w_full().truncate().child(cell))
                        }))
                        .into_any_element()
                })
                .collect()
        },
    )
    .with_horizontal_sizing_behavior(ListHorizontalSizingBehavior::Unconstrained)
    .track_scroll(scroll.clone())
    .size_full();
    div()
        .size_full()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .rounded(px(6.))
                .border_1()
                .border_color(border)
                .bg(theme.background)
                .overflow_hidden()
                .text_size(px(12.))
                .child(list),
        )
        .when(table.cut, |d| {
            d.child(
                div()
                    .flex_none()
                    .text_size(px(11.))
                    .text_color(muted)
                    .child(tr("Showing the first rows")),
            )
        })
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(table: &Table) -> Vec<Vec<&str>> {
        table
            .rows
            .iter()
            .map(|r| r.iter().map(|c| c.as_ref()).collect())
            .collect()
    }

    #[test]
    fn plain_and_quoted_fields() {
        let t = parse(
            "a,b,c\r\n1,\"x, y\",\"say \"\"hi\"\"\"\n2,\"multi\nline\",\n",
            ',',
            false,
        );
        assert_eq!(
            rows(&t),
            vec![
                vec!["a", "b", "c"],
                vec!["1", "x, y", "say \"hi\""],
                vec!["2", "multi\nline", ""],
            ]
        );
        assert_eq!(t.columns, 3);
        assert!(!t.cut);
    }

    #[test]
    fn tabs_and_last_line_without_newline() {
        let t = parse("h1\th2\nv1\tv2", '\t', false);
        assert_eq!(rows(&t), vec![vec!["h1", "h2"], vec!["v1", "v2"]]);
    }

    #[test]
    fn caps_rows_and_columns() {
        let wide = (0..50).map(|i| i.to_string()).collect::<Vec<_>>().join(",");
        let t = parse(&wide, ',', false);
        assert_eq!(t.columns, MAX_COLUMNS);
        assert!(t.cut);
        let tall = "x\n".repeat(600);
        let t = parse(&tall, ',', false);
        assert_eq!(t.rows.len(), MAX_ROWS);
        assert!(t.cut);
        assert!(parse("a", ',', true).cut);
    }
}
