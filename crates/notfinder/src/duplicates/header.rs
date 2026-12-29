//! The bar above the list (F29 "Header"): what was found or how far the
//! search is, folders that couldn't be read, Select Duplicates, Move to
//! Trash for the selection, and Search Again (Stop while searching).

use gpui::{div, prelude::*, px, ClickEvent, Context, Hsla, IntoElement, SharedString, Window};
use nf_core::duplicates::{totals, Phase};
use nf_core::format::{format_count, format_size};
use nf_i18n::{tf, tr};

use super::store;
use super::view::DuplicatesView;
use crate::disk_usage::header::{ago, seconds};
use crate::theme::ActiveTheme;
use crate::ui::tooltip;

/// The summary keeps at least this width (px) before the buttons wrap.
const SUMMARY_MIN: f32 = 220.0;

/// The Privacy & Security › Full Disk Access pane of System Settings.
const FULL_DISK_ACCESS: &str =
    "x-apple.systempreferences:com.apple.preference.security?Privacy_AllFiles";

pub(super) fn render(
    view: &DuplicatesView,
    _window: &mut Window,
    cx: &mut Context<DuplicatesView>,
) -> impl IntoElement {
    let theme = cx.theme().clone();
    let running = view.search.is_running();
    let progress = view.search.progress();
    let changed = !running && store::is_changed(view.search.root(), cx);
    let has_sets = !view.sets.is_empty();
    let selected = view.selected.len();

    let button = |id: &'static str, label: SharedString, color: Hsla| {
        let hover = theme.hover;
        div()
            .id(id)
            .flex_none()
            .px(px(10.))
            .h(px(22.))
            .flex()
            .items_center()
            .rounded(px(6.))
            .border_1()
            .border_color(theme.border_strong)
            .text_size(px(12.))
            .text_color(color)
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .child(label)
    };

    let select = button(
        "duplicates-select",
        tr("Select Duplicates ▾").into(),
        theme.text,
    )
    .tooltip(tooltip(tr(
        "Keep one copy of each file and select the others",
    )))
    .on_click(cx.listener(|this, event: &ClickEvent, window, cx| {
        this.show_select_menu(event.position(), window, cx)
    }));

    let trash = button(
        "duplicates-trash",
        tf!(
            "Move {} to Trash · {}",
            nf_core::format::group_thousands(selected as u64),
            format_size(view.selected_bytes)
        )
        .into(),
        theme.error,
    )
    .tooltip(tooltip(tr("Move the selected copies to the Trash")))
    .on_click(cx.listener(|this, _, window, cx| this.trash_selection(window, cx)));

    let again = button(
        "duplicates-again",
        if running {
            tr("Stop")
        } else {
            tr("Search Again")
        }
        .into(),
        theme.text,
    )
    .tooltip(tooltip(if running {
        tr("Stop searching")
    } else {
        tr("Search this folder again")
    }))
    .on_click(cx.listener(move |this, _, _, cx| {
        if running {
            this.stop(cx)
        } else {
            this.search_again(cx)
        }
    }));

    // In a narrow pane the buttons wrap under the summary.
    let buttons = div()
        .flex_none()
        .max_w_full()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(10.))
        .when(has_sets, |d| d.child(select))
        .when(selected > 0, |d| d.child(trash))
        .child(again);
    div()
        .flex_none()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(px(10.))
        .gap_y(px(6.))
        .px(px(10.))
        .py(px(6.))
        .border_b_1()
        .border_color(theme.border)
        .text_size(px(12.))
        .child(
            div()
                .flex_1()
                .min_w(px(SUMMARY_MIN))
                .truncate()
                .text_color(theme.text_muted)
                .child(summary(view)),
        )
        .when(progress.unreadable > 0, |d| {
            d.child(
                div()
                    .id("duplicates-unreadable")
                    .flex_none()
                    .cursor_pointer()
                    .text_color(theme.accent)
                    .child(tf!(
                        "{} not readable",
                        format_count(progress.unreadable as usize, tr("folder"), tr("folders"))
                    ))
                    .tooltip(tooltip(tr(
                        "macOS keeps these folders private. Give NotFinder Full Disk Access in \
                         System Settings to search them, then search again.",
                    )))
                    .on_click(|_, _, cx| {
                        cx.background_executor()
                            .spawn(async {
                                std::process::Command::new("/usr/bin/open")
                                    .arg(FULL_DISK_ACCESS)
                                    .status()
                                    .ok();
                            })
                            .detach();
                    }),
            )
        })
        .when(changed, |d| {
            d.child(
                div()
                    .flex_none()
                    .text_color(theme.text_muted)
                    .child(tr("Changed since the search")),
            )
        })
        .child(buttons)
}

/// "63 sets · 142 files · 4.3 GB could be freed · searched 2 min ago in
/// 8.1 s", or the progress.
fn summary(view: &DuplicatesView) -> SharedString {
    let search = &view.search;
    let p = search.progress();
    let found = totals(&view.sets);
    let found_text = tf!(
        "{} · {} · {} could be freed",
        format_count(found.sets, tr("set"), tr("sets")),
        format_count(found.files, tr("file"), tr("files")),
        format_size(found.wasted)
    );
    match search.phase() {
        Phase::Listing => tf!(
            "Looking for files… {}",
            format_count(p.files as usize, tr("file"), tr("files"))
        )
        .into(),
        Phase::Comparing => {
            let mut text = tf!(
                "Comparing… {} of {}",
                format_size(p.compared),
                format_size(p.to_compare)
            );
            if found.sets > 0 {
                text = tf!(
                    "{text} · {} found",
                    format_count(found.sets, tr("set"), tr("sets"))
                );
            }
            text.into()
        }
        Phase::Failed(reason) => tf!("Couldn't search: {reason}").into(),
        Phase::Cancelled if found.sets > 0 => tf!("{found_text} · search stopped").into(),
        Phase::Cancelled => tr("Search stopped").into(),
        Phase::Done => {
            let when = tf!(
                "searched {} in {}",
                ago(search.started().elapsed()),
                seconds(search.duration().unwrap_or_default())
            );
            if found.sets > 0 {
                format!("{found_text} · {when}").into()
            } else if search.removed_count() > 0 {
                tf!("No duplicates left · {when}").into()
            } else {
                tf!(
                    "No duplicates among {} · {when}",
                    format_count(p.files as usize, tr("file"), tr("files"))
                )
                .into()
            }
        }
    }
}
