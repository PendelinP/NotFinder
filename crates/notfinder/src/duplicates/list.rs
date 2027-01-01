//! The list of sets (F29 "The list"): per set a header row ("3 copies ·
//! 12.4 MB each · 24.8 MB to free") and a row per copy with its icon, name,
//! folder and date. Rows are drawn only while visible, so tens of
//! thousands of copies scroll smoothly. Narrow lists drop Date Modified,
//! then Where.

use std::ops::Range;

use gpui::{
    canvas, div, img, prelude::*, px, uniform_list, AnyElement, Context, FontWeight, IntoElement,
    MouseButton, MouseDownEvent, SharedString, Window,
};
use nf_core::format::format_date;
use nf_i18n::{tf, tr};

use super::rows::{
    columns_for, place, set_summary, where_width, Line, DATE_W, GAP, INDENT, PADDING,
};
use super::view::{entry_for, time, DuplicatesView};
use crate::listing::path_text;
use crate::theme::ActiveTheme;

pub(super) fn render(
    view: &DuplicatesView,
    _window: &mut Window,
    cx: &mut Context<DuplicatesView>,
) -> impl IntoElement {
    let theme = cx.theme().clone();
    let (show_where, show_modified) = columns_for(view.list_width.get());
    let columns = div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(GAP))
        .px(px(PADDING))
        .h(px(22.))
        .border_b_1()
        .border_color(theme.border)
        .text_size(px(11.))
        .text_color(theme.header_text)
        .whitespace_nowrap()
        .child(
            div()
                .flex_1()
                .min_w_0()
                .pl(px(INDENT))
                .truncate()
                .child(tr("Name")),
        )
        .when(show_where, |d| {
            d.child(div().flex_1().min_w_0().truncate().child(tr("Where")))
        })
        .when(show_modified, |d| {
            d.child(div().w(px(DATE_W)).flex_none().child(tr("Date Modified")))
        });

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

    let body = if view.lines.is_empty() {
        div()
            .px(px(10.))
            .py(px(10.))
            .text_size(px(12.))
            .text_color(theme.text_muted)
            .child(empty_text(view, cx))
            .into_any_element()
    } else {
        let base = view.list_scroll.0.borrow().base_handle.clone();
        div()
            .relative()
            .size_full()
            .child(
                uniform_list(
                    "duplicates-rows",
                    view.lines.len(),
                    cx.processor(|this, range: Range<usize>, window, cx| {
                        range
                            .map(|ix| render_line(this, ix, window, cx))
                            .collect::<Vec<_>>()
                    }),
                )
                .size_full()
                .track_scroll(view.list_scroll.clone()),
            )
            .children(crate::disk_usage::list::scrollbar(&base, &theme))
            .into_any_element()
    };

    div()
        .relative()
        .size_full()
        .flex()
        .flex_col()
        .child(measure)
        .child(columns)
        .child(div().relative().flex_1().min_h_0().child(body))
}

/// What the list says while it has no rows.
fn empty_text(view: &DuplicatesView, cx: &Context<DuplicatesView>) -> SharedString {
    use nf_core::duplicates::Phase;
    match view.search.phase() {
        Phase::Listing | Phase::Comparing => tr("Duplicates appear here as they are found.").into(),
        Phase::Failed(_) => SharedString::default(),
        Phase::Cancelled => tr("The search was stopped before it found duplicates.").into(),
        Phase::Done => {
            let boot = crate::sidebar::boot_volume_name(cx);
            let name = crate::pane::location::folder_name(&view.root, &boot);
            tf!("No duplicates in “{name}”.").into()
        }
    }
}

fn render_line(
    view: &DuplicatesView,
    ix: usize,
    window: &Window,
    cx: &mut Context<DuplicatesView>,
) -> AnyElement {
    let theme = cx.theme().clone();
    let prefs = &crate::prefs::prefs(cx).listing;
    let (row_h, text_size) = (prefs.row_height(), prefs.text_size());
    let list_width = view.list_width.get();
    let (show_where, show_modified) = columns_for(list_width);
    let row = div()
        .id(("duplicates-row", ix))
        .w_full()
        .flex()
        .items_center()
        .gap(px(GAP))
        .px(px(PADDING))
        .h(px(row_h))
        .text_size(px(text_size))
        .whitespace_nowrap();
    let Some(&line) = view.lines.get(ix) else {
        return row.into_any_element();
    };
    match line {
        Line::Set(set) => {
            let set = &view.sets[set];
            row.bg(theme.surface)
                .when(ix > 0, |d| d.border_t_1().border_color(theme.border))
                .child(
                    div()
                        .flex_none()
                        .max_w(px(360.))
                        .truncate()
                        .font_weight(FontWeight::MEDIUM)
                        .child(set.name()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .text_color(theme.text_muted)
                        .child(set_summary(set)),
                )
                .into_any_element()
        }
        Line::Copy { set, file } => {
            let len = view.sets[set].len;
            let copy = &view.sets[set].files[file];
            let path = copy.path.clone();
            let selected = view.selected.contains(&path);
            let entry = entry_for(&path, len, copy.modified);
            let icon = crate::icons::entry_icon(&entry, true, cx);
            let boot = crate::sidebar::boot_volume_name(cx);
            let root_name = crate::pane::location::folder_name(&view.root, &boot);
            let place: SharedString = place(&path, &view.root, &root_name).into();
            let modified: SharedString = time(copy.modified)
                .map(format_date)
                .unwrap_or_else(|| "—".to_string())
                .into();
            let (bg, fg, dim) = if selected {
                (
                    Some(theme.row_selected),
                    theme.row_selected_text.unwrap_or(theme.text),
                    theme.row_selected_text.unwrap_or(theme.text_muted),
                )
            } else {
                (None, theme.text, theme.text_muted)
            };
            let hover = theme.row_hover;
            let (click_path, menu_path) = (path.clone(), path);
            row.text_color(fg)
                .when_some(bg, |d, bg| d.bg(bg))
                .when(!selected, |d| d.hover(move |s| s.bg(hover)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .pl(px(INDENT))
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(match icon {
                            Some(image) => img(image).flex_none().size(px(16.)).into_any_element(),
                            None => div().flex_none().size(px(16.)).into_any_element(),
                        })
                        .child(div().min_w_0().truncate().child(entry.name)),
                )
                .when(show_where, |d| {
                    let width = where_width(list_width);
                    d.child(
                        path_text("where", place, width, text_size, window)
                            .flex_1()
                            .min_w_0()
                            .text_color(dim),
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
                        if event.click_count >= 2 {
                            this.open(click_path.clone(), window, cx);
                        } else {
                            this.click(click_path.clone(), event.modifiers, cx);
                        }
                    }),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                        window.focus(&gpui::Focusable::focus_handle(this, cx));
                        cx.stop_propagation();
                        this.show_menu(menu_path.clone(), event.position, cx);
                    }),
                )
                .into_any_element()
        }
    }
}
