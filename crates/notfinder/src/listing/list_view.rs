//! List view: column header and virtualized rows, 24 px at the default
//! text size (spec 12 "List view"). Only visible rows are built, so huge folders scroll smoothly.
//! Rows follow the row model of `rows.rs` (".." row, Group by Kind headers
//! and spacers); the columns are fitted by `columns.rs` and scroll sideways
//! together with the header when they are wider than the pane.

use std::ops::Range;

use gpui::{
    div, img, prelude::*, px, uniform_list, AnyElement, Context, Div, ElementId, FontWeight,
    ListHorizontalSizingBehavior, MouseButton, Pixels, SharedString, Window,
};
use nf_i18n::tr;

use super::columns::{Column, Fitted, NAME_MIN_WIDTH, ROW_PADDING};
use super::rows::Row;
use super::{states, Listing, LoadState};
use crate::theme::{ActiveTheme, Colors, RowShade};

pub(super) const ICON_SLOT: Pixels = px(18.);
const ICON_SIZE: Pixels = px(16.);
pub(super) const NAME_GAP: Pixels = px(8.);
/// Diameter of the cloud badge on 16 px icons.
const BADGE_SIZE: f32 = 11.0;
/// Left padding inside the Kind, Date and Size cells.
const CELL_GAP: Pixels = px(8.);

/// Height of a List or Column view row for the user's text size
/// (Settings › General › Explorer › Text size).
pub fn row_height(cx: &gpui::App) -> Pixels {
    px(crate::prefs::prefs(cx).listing.row_height())
}

/// Font size of the List and Column view rows.
pub(super) fn text_size(cx: &gpui::App) -> f32 {
    crate::prefs::prefs(cx).listing.text_size()
}

pub(super) fn render(
    this: &mut Listing,
    window: &mut Window,
    cx: &mut Context<Listing>,
) -> AnyElement {
    let theme = cx.theme().clone();
    if let LoadState::Failed(error) = &this.state {
        let folder = this.folder_title(cx);
        return states::error_view(error, &folder, this.protected_folder().as_deref(), &theme);
    }

    let fitted = this.fitted_columns(cx);
    let row_count = this.with_rows(cx, |rows| rows.row_count());
    let compared_hint = this.compared_hint();
    let hint = match &this.state {
        LoadState::Ready if compared_hint.is_some() => compared_hint.filter(|h| !h.is_empty()),
        LoadState::Loading { since } if since.elapsed().as_millis() >= 300 => Some(tr("Loading…")),
        LoadState::Ready if this.order.is_empty() => Some(if this.entries.is_empty() {
            this.empty_hint(cx)
        } else {
            tr("No visible items")
        }),
        _ => None,
    };

    let mut rows = uniform_list(
        "listing-rows",
        super::toast_room::row_count(row_count, row_height(cx), window, cx),
        cx.processor(move |this: &mut Listing, range: Range<usize>, window, cx| {
            let height = row_height(cx);
            super::toast_room::rows(range, row_count, height, |range| {
                this.render_rows(range, window, cx)
            })
        }),
    )
    .with_horizontal_sizing_behavior(ListHorizontalSizingBehavior::Unconstrained)
    .track_scroll(this.scroll.clone())
    .size_full();
    // The wheel alone never moves the columns sideways; sideways gestures
    // go to `hscroll.rs` (overflowing columns) or the pane's swipe
    // detector.
    rows.style().restrict_scroll_to_axis = Some(true);

    let overflow = super::hscroll::overflow(this, &fitted);
    let body = div()
        .id("listing-body")
        .relative()
        .flex_1()
        .min_h_0()
        .w_full()
        .overflow_hidden()
        .on_click(cx.listener(Listing::on_background_click))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(Listing::on_marquee_mouse_down),
        )
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(|this, event, window, cx| {
                this.on_secondary_mouse_down(None, event, window, cx)
            }),
        )
        .child(rows)
        .children(hint.map(|text| states::hint(text, &theme)))
        .children(super::marquee::render(this, window, cx))
        .children(super::scrollbar::render(this, window, cx))
        .child(super::hscroll::wheel_router(this, overflow, cx));
    // File drags and drops, the rename pill (drag_drop.rs, rename.rs).
    let body = this.file_drop_body(body, cx).children(this.rename_pill(cx));

    div()
        .relative()
        .size_full()
        .flex()
        .flex_col()
        .bg(theme.background)
        .child(super::list_header::render(
            this, &fitted, &theme, window, cx,
        ))
        .child(body)
        .children(super::hscroll::render_bar(this, overflow, &theme, cx))
        .children(super::header_order::landing_line(this, &fitted, &theme))
        .children(super::header_order::tracker(this, cx))
        .into_any_element()
}

/// A row of the list (or the header) with the columns' widths: Name fills
/// what the others leave.
pub(super) fn row_frame(fitted: &Fitted) -> Div {
    div()
        .w_full()
        .min_w(px(fitted.row_width()))
        .pl(px(ROW_PADDING))
        .pr(px(fitted.end_padding()))
        .flex()
        .flex_row()
        .items_center()
}

/// Left padding inside the Name cell: none at the start of the row, the
/// other cells' after another column.
pub(super) fn name_inset(fitted: &Fitted) -> Pixels {
    if fitted.name_is_first() {
        px(0.)
    } else {
        CELL_GAP
    }
}

/// Right padding inside a right-aligned cell, so its text keeps off the
/// next column. The last column has the row's own padding.
fn right_inset(column: Column, fitted: &Fitted) -> Pixels {
    if column.right_aligned() && fitted.columns().last() != Some(&column) {
        CELL_GAP
    } else {
        px(0.)
    }
}

/// A cell box with the column's fitted width; Name fills the rest.
pub(super) fn cell(column: Column, fitted: &Fitted) -> Div {
    match column {
        Column::Name => div()
            .flex_1()
            .min_w(px(fitted.name.min(NAME_MIN_WIDTH)))
            .pl(name_inset(fitted))
            .overflow_hidden(),
        _ => div()
            .flex_none()
            .w(px(fitted.width(column)))
            .pl(CELL_GAP)
            .overflow_hidden()
            .whitespace_nowrap()
            .pr(right_inset(column, fitted))
            .when(column.right_aligned(), |d| d.text_right()),
    }
}

/// A Kind, Date or Size cell showing `text`, cut with an ellipsis when it
/// doesn't fit.
pub(super) fn text_cell(
    column: Column,
    fitted: &Fitted,
    text: impl Into<SharedString>,
    cx: &gpui::App,
) -> Div {
    let width = fitted.width(column) - f32::from(CELL_GAP + right_inset(column, fitted));
    cell(column, fitted).child(super::views::fit_text(text, width, text_size(cx), cx))
}

/// The Found in cell: the folder shortened in the middle, whole in the
/// tooltip (spec 40 F35).
fn found_in_cell(folder: SharedString, fitted: &Fitted, window: &Window, cx: &gpui::App) -> Div {
    let width = fitted.width(Column::FoundIn) - f32::from(CELL_GAP);
    let text = super::name_fit::path_text("found-in", folder, width, text_size(cx), window);
    cell(Column::FoundIn, fitted).child(text)
}

impl Listing {
    fn render_rows(
        &mut self,
        range: Range<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let theme = cx.theme().clone();
        let fitted = self.fitted_columns(cx);
        let is_local = self.shows_local_items();
        let focused = self.focus_handle.contains_focused(window, cx);
        let runs = self.section_runs();
        let (row_h, text) = (row_height(cx), text_size(cx));
        let (plain, alternate) = self.row_shades(&theme, cx);
        let kinds: Vec<(Row, RowShade)> = self.with_rows(cx, |rows| {
            let shade = |r| {
                if rows.is_alternate(r) {
                    alternate
                } else {
                    plain
                }
            };
            range.clone().map(|r| (rows.row(r), shade(r))).collect()
        });
        range
            .zip(kinds)
            .map(|(row, (kind, shade))| match kind {
                Row::Parent => self.render_parent_row(row, shade, &fitted, &theme, window, cx),
                Row::Item(ix) => self.render_item_row(
                    row, ix, shade, is_local, focused, &fitted, &theme, window, cx,
                ),
                Row::Header(k) => {
                    let run = runs.as_ref().and_then(|r| r.get(k).copied());
                    render_section_header(run, &fitted, row_h, text, &theme)
                }
                Row::Spacer => row_frame(&fitted).h(row_h).into_any_element(),
                Row::Gap(gap) => crate::compare::gap::render(gap, row_h, &theme),
            })
            .collect()
    }

    /// How plain and alternate rows are painted: alike, on the list's own
    /// background, unless "Alternate row colors" is on (spec 40 F39).
    fn row_shades(&self, theme: &Colors, cx: &gpui::App) -> (RowShade, RowShade) {
        if !crate::prefs::prefs(cx).listing.alternate_row_colors {
            let plain = RowShade {
                background: None,
                hover: theme.row_hover,
            };
            return (plain, plain);
        }
        let (mut plain, mut alternate) = crate::theme::row_shades(cx);
        if let Some(tint) = self.body_drop_tint(cx) {
            for shade in [&mut plain, &mut alternate] {
                shade.background = shade.background.map(|color| color.blend(tint));
            }
        }
        (plain, alternate)
    }

    fn row_base(
        &self,
        id: impl Into<ElementId>,
        fitted: &Fitted,
        theme: &Colors,
        cx: &gpui::App,
    ) -> gpui::Stateful<Div> {
        row_frame(fitted)
            .id(id)
            .h(row_height(cx))
            .text_size(px(text_size(cx)))
            .active(|s| s.bg(theme.pressed))
    }

    fn render_parent_row(
        &mut self,
        row: usize,
        shade: RowShade,
        fitted: &Fitted,
        theme: &Colors,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let icon = crate::icons::folder_icon(cx);
        let row_hover = shade.hover;
        let parent_row = self
            .row_base(("listing-parent", row), fitted, theme, cx)
            .hover(move |s| s.bg(row_hover))
            .children(fitted.columns().iter().map(|&column| {
                match column {
                    Column::Name => {
                        let (icon, color) = (icon.clone(), theme.file_name);
                        let cell = name_cell(
                            icon,
                            None,
                            "..".into(),
                            color,
                            None,
                            None,
                            fitted,
                            window,
                            cx,
                        );
                        self.file_drop_parent_cell(cell, cx)
                    }
                    Column::Kind => text_cell(Column::Kind, fitted, tr("Directory"), cx)
                        .text_color(theme.text_muted),
                    _ => cell(column, fitted),
                }
            }))
            .on_click(cx.listener(Listing::on_parent_row_click));
        shaded(parent_row, shade.background, fitted)
    }

    #[allow(clippy::too_many_arguments)]
    fn render_item_row(
        &mut self,
        row: usize,
        ix: usize,
        shade: RowShade,
        is_local: bool,
        listing_focused: bool,
        fitted: &Fitted,
        theme: &Colors,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        // Folder and package totals are computed once their row is drawn.
        let total = match self.entry(ix) {
            Some(e) if e.is_dir && e.size.is_none() => self.folder_total(ix, cx),
            _ => None,
        };
        // So is the metadata of the optional columns (spec 40 F30).
        if fitted.columns().iter().any(|c| c.is_media()) {
            self.request_media(ix, cx);
        }
        let Some(entry) = self.entry(ix) else {
            return div().h(row_height(cx)).into_any_element();
        };
        let selected = self.selection.is_selected(ix);
        let hidden = entry.is_hidden;
        let icon = crate::icons::entry_icon(entry, is_local, cx);
        let badge = super::views::cloud_badge(entry, is_local, BADGE_SIZE, theme, cx);
        let Some(entry) = self.entry(ix) else {
            return div().h(row_height(cx)).into_any_element();
        };
        let edited = self.with_edited_tags(entry);
        let entry = edited.as_ref().unwrap_or(entry);
        let text_override = selected.then_some(theme.row_selected_text).flatten();
        let name_color = super::views::name_color(entry, selected, theme);
        let muted = text_override.unwrap_or(theme.text_muted);
        let name: SharedString = entry.name.clone().into();
        let behind = shade.background.unwrap_or(theme.background);
        let dots = super::tag_dots::render(entry, selected, behind, theme)
            .map(|dots| (dots, super::tag_dots::room(entry)));
        let size_text = match total {
            Some(total) => nf_core::format::format_size(total).into(),
            None => Column::Size.text(entry),
        };
        // Kind, or Found in for search results and Recents; the date is
        // Date Last Opened in Recents; then Size and the optional columns
        // (columns::columns_for).
        let texts: Vec<(Column, SharedString)> = fitted
            .columns()
            .iter()
            .map(|&column| match column {
                Column::Size => (column, size_text.clone()),
                _ => (column, column.text(entry)),
            })
            .collect();
        let row_hover = shade.hover;
        let selected_bg = if listing_focused {
            theme.row_selected
        } else {
            theme.row_selected.opacity(0.7)
        };
        // Inline rename replaces the name; the name cell drags and takes drops.
        let name_cell = match self.rename_field(ix, cx) {
            Some(field) => name_cell_with(icon, badge, field, fitted),
            None => {
                // The folder of an item that is compared (spec 44).
                let subfolders = self.compared.as_ref().is_some_and(|c| c.subfolders);
                let folder = subfolders.then_some(muted);
                let color = name_color;
                name_cell(icon, badge, name, color, folder, dots, fitted, window, cx)
            }
        };
        let mut name_cell = Some(self.file_drag_name_cell(ix, name_cell, cx));
        let menu_target = self.is_menu_target(ix);

        let item_row = self
            .row_base(("listing-row", row), fitted, theme, cx)
            .when(selected, |d| d.bg(selected_bg))
            .when(hidden, |d| d.opacity(0.6))
            .when(!selected, |d| d.hover(move |s| s.bg(row_hover)))
            .when(menu_target && !selected, |d| d.bg(row_hover))
            .children(texts.into_iter().filter_map(|(column, text)| match column {
                Column::Name => name_cell.take(),
                Column::Tags => Some(self.tags_cell(ix, text, muted, fitted, theme, cx)),
                Column::FoundIn => Some(found_in_cell(text, fitted, window, cx).text_color(muted)),
                _ => Some(text_cell(column, fitted, text, cx).text_color(muted)),
            }))
            .group(super::tag_edit::ROW_GROUP)
            .on_click(
                cx.listener(move |this, event, window, cx| {
                    this.on_row_click(ix, event, window, cx)
                }),
            )
            .on_hover(cx.listener(move |this, hovered: &bool, _, _| this.set_hovered(ix, *hovered)))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event, window, cx| {
                    this.on_secondary_mouse_down(Some(ix), event, window, cx)
                }),
            );
        // The selection colour is translucent while the list isn't focused:
        // nothing behind it, so it looks the same on every row.
        let background = shade.background.filter(|_| !selected);
        shaded(item_row, background, fitted)
    }
}

/// A row on its `background` (spec 40 F39). The colour lies behind the row
/// instead of being the row's own, so the rows of hidden files, which are
/// faded as a whole, have the same one as the others.
fn shaded(row: impl IntoElement, background: Option<gpui::Hsla>, fitted: &Fitted) -> AnyElement {
    match background {
        Some(color) => div()
            .w_full()
            .min_w(px(fitted.row_width()))
            .bg(color)
            .child(row)
            .into_any_element(),
        None => row.into_any_element(),
    }
}

/// The Name cell: an 18 px icon slot with a 16 px icon (and its cloud
/// badge), then the name and its tags' `dots`, given with their room.
/// `folder`: the color of the folder in front of the name ("Videos/a.mov").
#[allow(clippy::too_many_arguments)]
pub(super) fn name_cell(
    icon: Option<std::sync::Arc<gpui::RenderImage>>,
    badge: Option<AnyElement>,
    name: SharedString,
    color: gpui::Hsla,
    folder: Option<gpui::Hsla>,
    dots: Option<(AnyElement, f32)>,
    fitted: &Fitted,
    window: &Window,
    cx: &gpui::App,
) -> Div {
    let (dots, dots_room) = dots.unzip();
    let width = fitted.name
        - f32::from(name_inset(fitted) + ICON_SLOT + NAME_GAP)
        - dots_room.unwrap_or(0.0);
    // Long names lose their middle (spec 40 F35).
    let size = text_size(cx);
    let name = match folder {
        None => gpui::StyledText::new(super::name_fit::fit_name(name, width, size, window)),
        Some(color) => {
            let (name, folder) = super::name_fit::fit_path(name, width, size, window);
            let folder = (folder > 0).then(|| (0..folder, gpui::HighlightStyle::color(color)));
            gpui::StyledText::new(name).with_highlights(folder)
        }
    };
    let text = div()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_color(color)
        .font_weight(FontWeight::NORMAL)
        .child(name);
    let content = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(super::tag_dots::GAP))
        .child(text)
        .children(dots);
    name_cell_with(icon, badge, content.into_any_element(), fitted)
}

/// The Name cell with any content after the icon (the rename field).
pub(super) fn name_cell_with(
    icon: Option<std::sync::Arc<gpui::RenderImage>>,
    badge: Option<AnyElement>,
    content: AnyElement,
    fitted: &Fitted,
) -> Div {
    let icon_slot = div()
        .flex_none()
        .w(ICON_SLOT)
        .flex()
        .items_center()
        .justify_center();
    let icon_slot = match icon {
        Some(image) => icon_slot.child(
            div()
                .relative()
                .size(ICON_SIZE)
                .child(img(image).size(ICON_SIZE))
                .children(badge),
        ),
        None => icon_slot,
    };
    cell(Column::Name, fitted)
        .flex()
        .flex_row()
        .items_center()
        .gap(NAME_GAP)
        .child(icon_slot)
        .child(content)
}

/// A Group by Kind header: the section name, then "N items" in muted small
/// text, on a faint band.
fn render_section_header(
    run: Option<nf_core::group::SectionRun>,
    fitted: &Fitted,
    row_h: Pixels,
    text_size: f32,
    theme: &Colors,
) -> AnyElement {
    let Some(run) = run else {
        return row_frame(fitted).h(row_h).into_any_element();
    };
    let count = nf_core::format::format_count(run.len, tr("item"), tr("items"));
    row_frame(fitted)
        .h(row_h)
        .gap(px(8.))
        .bg(theme.border.opacity(nf_theme::contrast::GROUP_BAND))
        .child(
            div()
                .text_size(px(text_size))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.text)
                .child(run.group.label()),
        )
        .child(
            div()
                .text_size(px(11.))
                .text_color(theme.text_muted)
                .child(count),
        )
        .into_any_element()
}
