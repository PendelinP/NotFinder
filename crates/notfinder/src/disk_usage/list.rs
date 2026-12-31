//! The list under the map (F28 "The list"): the largest files (or
//! folders) anywhere below the shown folder, largest first, with where
//! they are, when they were last opened (their access time, as in Get
//! Info) and modified. Narrow lists drop Date Modified, then Last Opened,
//! then Where. A divider above it sets its height.

use gpui::{
    canvas, div, img, prelude::*, px, AnyElement, Context, CursorStyle, IntoElement, MouseButton,
    MouseDownEvent, ScrollHandle, SharedString, Window,
};
use nf_core::format::{format_date, format_size};
use nf_i18n::{tf, tr};

use super::colors;
use super::view::{DiskUsageView, EmptyDragView, ListMode, SplitDrag};
use crate::listing::path_text;
use crate::theme::{ActiveTheme, Colors};

const SIZE_W: f32 = 84.0;
const DATE_W: f32 = 140.0;
/// Padding at each end of a row.
const PADDING: f32 = 10.0;
/// Between two columns.
const GAP: f32 = 10.0;

/// Which columns a list `width` px wide shows (0 = not measured: all):
/// `(where, last opened, modified)`.
fn columns_for(width: f32) -> (bool, bool, bool) {
    if width <= 0.0 {
        return (true, true, true);
    }
    (width >= 420.0, width >= 600.0, width >= 760.0)
}

/// How wide Where is in a list `width` px wide, which shares with Name what
/// the size and the dates leave; 0 while the list isn't measured.
fn where_width(width: f32) -> f32 {
    if width <= 0.0 {
        return 0.0;
    }
    let (_, opened, modified) = columns_for(width);
    let dates = [opened, modified].into_iter().filter(|shown| *shown);
    let fixed = SIZE_W + GAP + dates.count() as f32 * (DATE_W + GAP);
    (width - 2.0 * PADDING - GAP - fixed) / 2.0
}

/// The bar between the map and the list; drag it to resize the list.
pub(super) fn divider(cx: &mut Context<DiskUsageView>) -> impl IntoElement {
    let theme = cx.theme();
    div()
        .id("disk-usage-divider")
        .flex_none()
        .h(px(5.))
        .w_full()
        .cursor(CursorStyle::ResizeUpDown)
        .border_t_1()
        .border_color(theme.border_strong)
        .on_drag(SplitDrag, |_, _, _, cx| cx.new(|_| EmptyDragView))
}

pub(super) fn render(
    view: &DiskUsageView,
    window: &mut Window,
    cx: &mut Context<DiskUsageView>,
) -> impl IntoElement {
    let theme = cx.theme().clone();
    let prefs = &crate::prefs::prefs(cx).listing;
    let (row_h, text_size) = (prefs.row_height(), prefs.text_size());
    let folder_name = crate::sidebar::boot_volume_name(cx);
    let shown = super::super::pane::UsagePlace::name(&view.place, &folder_name);
    let title = match view.list_mode {
        ListMode::Files => tf!("Largest files in “{shown}”"),
        ListMode::Folders => tf!("Largest folders in “{shown}”"),
    };

    let mode_button = |mode: ListMode, label: &'static str, cx: &mut Context<DiskUsageView>| {
        let current = view.list_mode == mode;
        let theme = cx.theme();
        let hover = theme.hover;
        div()
            .id(label)
            .px(px(8.))
            .h(px(20.))
            .flex()
            .items_center()
            .rounded(px(5.))
            .when(current, |d| {
                d.bg(theme.accent_tint).text_color(theme.accent)
            })
            .when(!current, |d| {
                d.cursor_pointer()
                    .text_color(theme.text_muted)
                    .hover(move |s| s.bg(hover))
            })
            .child(label)
            .on_click(cx.listener(move |this, _, _, cx| this.set_list_mode(mode, cx)))
    };

    let heading = div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(8.))
        .px(px(10.))
        .pt(px(4.))
        .pb(px(2.))
        .text_size(px(12.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .font_weight(gpui::FontWeight::MEDIUM)
                .child(title),
        )
        .child(mode_button(ListMode::Files, tr("Files"), cx))
        .child(mode_button(ListMode::Folders, tr("Folders"), cx));

    let list_width = view.list_width.get();
    let (show_where, show_opened, show_modified) = columns_for(list_width);
    let columns = div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(GAP))
        .px(px(PADDING))
        .h(px(20.))
        .text_size(px(11.))
        .text_color(theme.header_text)
        .whitespace_nowrap()
        .child(div().flex_1().min_w_0().truncate().child(tr("Name")))
        .when(show_where, |d| {
            d.child(div().flex_1().min_w_0().truncate().child(tr("Where")))
        })
        .child(div().w(px(SIZE_W)).text_right().child(tr("Size")))
        .when(show_opened, |d| {
            d.child(div().w(px(DATE_W)).child(tr("Last Opened")))
        })
        .when(show_modified, |d| {
            d.child(div().w(px(DATE_W)).child(tr("Date Modified")))
        });

    let selected = view.selected.clone();
    let is_local = true;
    let rows = view.rows.iter().enumerate().map(|(i, row)| {
        let current = selected.as_ref() == Some(&row.path);
        let icon = crate::icons::entry_icon(&row.entry, is_local, cx);
        let last_opened: SharedString = row
            .last_opened
            .map(format_date)
            .unwrap_or_else(|| "—".to_string())
            .into();
        let modified: SharedString = row
            .entry
            .modified
            .map(format_date)
            .unwrap_or_else(|| "—".to_string())
            .into();
        let (bg, fg, dim) = if current {
            (
                Some(theme.row_selected),
                theme.row_selected_text.unwrap_or(theme.text),
                theme.row_selected_text.unwrap_or(theme.text_muted),
            )
        } else {
            (None, theme.text, theme.text_muted)
        };
        let hover = theme.row_hover;
        let (path, folder) = (row.path.clone(), row.folder);
        let (menu_path, menu_folder) = (row.path.clone(), row.folder);
        div()
            .id(("disk-usage-row", i))
            .flex()
            .items_center()
            .gap(px(GAP))
            .px(px(PADDING))
            .h(px(row_h))
            .text_size(px(text_size))
            .text_color(fg)
            .when_some(bg, |d, bg| d.bg(bg))
            .when(!current, |d| d.hover(move |s| s.bg(hover)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(
                        div()
                            .flex_none()
                            .size(px(3.))
                            .h(px(12.))
                            .rounded(px(1.))
                            .bg(colors::fill(row.category, theme.is_dark)),
                    )
                    .child(match icon {
                        Some(image) => img(image).flex_none().size(px(16.)).into_any_element(),
                        None => div().flex_none().size(px(16.)).into_any_element(),
                    })
                    .child(div().min_w_0().truncate().child(row.name.clone())),
            )
            .when(show_where, |d| {
                let width = where_width(list_width);
                d.child(
                    path_text("where", row.place.clone(), width, text_size, window)
                        .flex_1()
                        .min_w_0()
                        .text_color(dim),
                )
            })
            .child(
                div()
                    .flex_none()
                    .w(px(SIZE_W))
                    .text_right()
                    .child(format_size(row.bytes)),
            )
            .when(show_opened, |d| {
                d.child(
                    div()
                        .flex_none()
                        .w(px(DATE_W))
                        .truncate()
                        .text_color(dim)
                        .child(last_opened),
                )
            })
            .when(show_modified, |d| {
                d.child(
                    div()
                        .flex_none()
                        .w(px(DATE_W))
                        .truncate()
                        .text_color(dim)
                        .child(modified),
                )
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    window.focus(&gpui::Focusable::focus_handle(this, cx));
                    this.select(Some(path.clone()), cx);
                    if event.click_count >= 2 {
                        this.activate(path.clone(), folder, window, cx);
                    }
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    window.focus(&gpui::Focusable::focus_handle(this, cx));
                    cx.stop_propagation();
                    this.show_menu(menu_path.clone(), menu_folder, event.position, cx);
                }),
            )
    });
    let rows: Vec<_> = rows.collect();
    let empty = rows.is_empty();

    let width = view.list_width.clone();
    let measure = canvas(
        move |bounds, window, _| {
            let w = f32::from(bounds.size.width);
            if (width.get() - w).abs() >= 1.0 {
                width.set(w);
                window.request_animation_frame();
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .size_full();

    div()
        .relative()
        .size_full()
        .flex()
        .flex_col()
        .child(measure)
        .child(heading)
        .child(columns)
        .child(
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .child(
                    div()
                        .id("disk-usage-rows")
                        .size_full()
                        .overflow_y_scroll()
                        .track_scroll(&view.list_scroll)
                        .children(rows)
                        .when(empty, |d| {
                            d.child(
                                div()
                                    .px(px(10.))
                                    .py(px(8.))
                                    .text_size(px(12.))
                                    .text_color(theme.text_muted)
                                    .child(if view.scan.is_running() {
                                        tr("The list fills in when the scan is done.")
                                    } else {
                                        tr("Nothing here.")
                                    }),
                            )
                        }),
                )
                .children(scrollbar(&view.list_scroll, &theme)),
        )
}

/// A thin thumb showing where the list is scrolled (drawn over the rows),
/// as in Settings. The duplicates list uses it too.
pub(crate) fn scrollbar(scroll: &ScrollHandle, theme: &Colors) -> Option<AnyElement> {
    let viewport = scroll.bounds().size.height;
    let max = scroll.max_offset().height;
    if max <= px(1.) || viewport <= px(0.) {
        return None;
    }
    let content = viewport + max;
    let thumb = (viewport * (viewport / content)).max(px(28.));
    let progress = (-scroll.offset().y / max).clamp(0., 1.);
    let top = (viewport - thumb) * progress;
    Some(
        div()
            .absolute()
            .top(top)
            .right(px(3.))
            .w(px(6.))
            .h(thumb)
            .rounded_full()
            .bg(theme.scrollbar_thumb)
            .into_any_element(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn narrow_lists_drop_columns() {
        assert_eq!(columns_for(0.0), (true, true, true));
        assert_eq!(columns_for(900.0), (true, true, true));
        assert_eq!(columns_for(700.0), (true, true, false));
        assert_eq!(columns_for(500.0), (true, false, false));
        assert_eq!(columns_for(380.0), (false, false, false));
    }

    #[test]
    fn where_shares_the_room_with_name() {
        assert_eq!(where_width(0.0), 0.0);
        // Name, Where and Size, then the dates with them.
        assert_eq!(where_width(500.0), (500.0 - 124.0) / 2.0);
        assert_eq!(where_width(700.0), (700.0 - 124.0 - 150.0) / 2.0);
        assert_eq!(where_width(900.0), (900.0 - 124.0 - 300.0) / 2.0);
    }
}
