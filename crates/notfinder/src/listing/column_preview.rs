//! Column view's preview column (spec 12 "Column view", spec 32 §9): with
//! "Preview in Column view" on and a local file focused, a last column fills
//! the remaining width (at least 320 px) with the same header, preview and
//! Information stack as the inspector, on the sidebar background with 16 px
//! padding. The side inspector stays hidden then (`inspector::visible_parts`).
//! The Filter pill lies over the column's corner: Information ends above it,
//! or the pill would cover the button of the Tags row.
//!
//! The listing creates the preview and Information views the first time
//! the column shows and keeps them while it stays in Column view.

use gpui::{div, prelude::*, px, AnyElement, AppContext, Context, Entity};
use nf_core::Entry;

use super::{Listing, ViewMode};
use crate::pane::TabLocation;
use crate::preview::info::{InfoPanel, InfoSubject};
use crate::preview::pane::{PreviewPane, PreviewSubject};
use crate::theme::ActiveTheme;

pub const MIN_WIDTH: f32 = 320.0;
const PADDING: f32 = 16.0;
/// Between Information and the Filter pill.
const PILL_GAP: f32 = 8.0;

pub(super) struct ColumnPreview {
    preview: Entity<PreviewPane>,
    info: Entity<InfoPanel>,
    /// Syntax highlighting data was asked for.
    warmed_up: bool,
    /// It was there in the last frame.
    shown: bool,
}

/// Whether the row of columns scrolls to a preview column that appears: not
/// in a pane so narrow that the column with the file (`last` wide) would
/// have to make room for it.
fn scrolls_into_view(pane: f32, last: f32) -> bool {
    last + MIN_WIDTH <= pane
}

impl Listing {
    /// The file the preview column shows, if it shows.
    fn column_preview_subject(&self, cx: &gpui::App) -> Option<Entry> {
        let local = matches!(self.location, TabLocation::Local(_));
        let on = crate::prefs::prefs(cx).inspector.preview_in_columns;
        if !(on && local && self.view_mode == ViewMode::Columns) {
            return None;
        }
        let entry = self.focused_entry().filter(|e| !e.is_navigable_dir())?;
        // With the ticks of an open tag picker.
        Some(self.with_edited_tags(entry).unwrap_or(entry.clone()))
    }

    /// Hide the preview column's media player (left Column view, or the
    /// column isn't shown).
    pub(super) fn hide_column_preview(&mut self, cx: &mut Context<Self>) {
        if let Some(column) = &mut self.views.column_preview {
            column.shown = false;
            column.preview.read(cx).hide_player();
            column.preview.update(cx, |p, cx| p.set_subject(None, cx));
        }
    }

    /// Column view was left: the preview column goes (and its media player
    /// with it).
    pub(super) fn close_column_preview(&mut self, cx: &mut Context<Self>) {
        self.hide_column_preview(cx);
        self.views.column_preview = None;
    }

    /// The preview column, when it shows.
    pub(super) fn render_column_preview(&mut self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Some(entry) = self.column_preview_subject(cx) else {
            self.hide_column_preview(cx);
            return None;
        };
        let information = crate::prefs::prefs(cx).inspector.information;
        let columns: f32 = self.views.columns.on_screen.iter().sum();
        let pane = f32::from(self.measured_width());
        let width = (pane - columns).max(MIN_WIDTH) - 2.0 * PADDING;
        let column = self
            .views
            .column_preview
            .get_or_insert_with(|| ColumnPreview {
                preview: cx.new(PreviewPane::new),
                info: cx.new(InfoPanel::new),
                warmed_up: false,
                shown: false,
            });
        if !std::mem::replace(&mut column.shown, true) {
            let last = self.views.columns.on_screen.last().copied();
            if scrolls_into_view(pane, last.unwrap_or_default()) {
                // It comes after the columns.
                let ix = self.views.columns.on_screen.len();
                self.views.columns.hscroll.scroll_to_item(ix);
            }
        }
        if !column.warmed_up {
            column.warmed_up = true;
            crate::preview::warm_up(cx);
        }
        let (preview, info) = (column.preview.clone(), column.info.clone());
        preview.update(cx, |p, cx| {
            p.set_layout(width, true, cx);
            p.set_subject(
                Some(PreviewSubject {
                    entry: entry.clone(),
                    remote: None,
                    only_icon: false,
                }),
                cx,
            );
        });
        let info_subject = information.then(|| InfoSubject::new(&entry, Some(entry.tags.clone())));
        info.update(cx, |i, cx| {
            i.set_width(width);
            i.set_subject(info_subject, cx)
        });
        let bottom = match super::filter_bar::covered(self, cx) {
            covered if information && covered > 0.0 => covered + PILL_GAP,
            _ => PADDING,
        };
        let theme = cx.theme().clone();
        let header = crate::inspector::header(&entry, true, cx);
        Some(
            div()
                .flex_1()
                .min_w(px(MIN_WIDTH))
                .h_full()
                .p(px(PADDING))
                .pb(px(bottom))
                .bg(theme.sidebar)
                .flex()
                .flex_col()
                .gap(px(12.))
                .text_size(px(13.))
                .child(header)
                .child(div().flex_1().min_h(px(160.)).w_full().child(preview))
                .when(information, |d| {
                    d.child(div().flex_none().w_full().child(info))
                })
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scrolls_only_where_the_file_stays_in_view() {
        assert!(scrolls_into_view(1000.0, 230.0));
        assert!(scrolls_into_view(230.0 + MIN_WIDTH, 230.0));
        assert!(!scrolls_into_view(500.0, 230.0));
    }
}
