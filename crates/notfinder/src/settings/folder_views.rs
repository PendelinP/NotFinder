//! The rows of Settings › General › Explorer about how folders open (spec 40
//! F41): remembering every folder's view, the default view and sort order,
//! whether folders stay on top, and the views remembered so far.

use gpui::{div, prelude::*, px, AnyElement, App, ClickEvent, Context, Window};
use nf_core::{format::format_count, SortKey};
use nf_i18n::tr;

use super::general::toggle_row;
use super::widgets::{button, row, segment, segments};
use super::SettingsView;
use crate::dialogs::confirm::ConfirmDialog;
use crate::folder_views::{self, FolderView};
use crate::listing::ViewMode;
use crate::prefs::{self, prefs};
use crate::theme::ActiveTheme;

pub fn rows(cx: &Context<SettingsView>) -> [AnyElement; 5] {
    [
        remember_row(cx),
        default_view_row(cx),
        default_sort_row(cx),
        folders_on_top_row(cx),
        remembered_row(cx),
    ]
}

fn remember_row(cx: &App) -> AnyElement {
    toggle_row(
        "settings-remember-views",
        tr("Remember the view of every folder"),
        tr(
            "A folder opens the way you last left it: view, sort key and direction. Off: only \
             folders you choose with “Remember This Folder's View” do; elsewhere the view stays \
             with the tab.",
        ),
        prefs(cx).listing.remember_views,
        |p, v| p.listing.remember_views = v,
        cx,
    )
}

/// A choice's click handler: make `view` the default.
fn choose(view: FolderView) -> impl Fn(&ClickEvent, &mut Window, &mut App) {
    move |_, _, cx| prefs::update(cx, |p| p.listing.set_default_view(view.clone()))
}

fn default_view_row(cx: &App) -> AnyElement {
    let theme = cx.theme();
    let now = prefs(cx).listing.default_view();
    let choices = ViewMode::ALL.into_iter().enumerate().map(|(i, mode)| {
        let id = ("settings-default-view", i);
        segment(id, mode.label(), mode == now.view, theme).on_click(choose(FolderView {
            view: mode,
            sort: now.sort,
        }))
    });
    row(
        tr("Default view"),
        tr(
            "New tabs open like this, and so do folders without a view of their own when the \
             switch above is on.",
        ),
        // In a narrow window the choices go on in a second line.
        segments(choices, theme).flex_wrap().max_w(px(420.)),
        theme,
    )
    .into_any_element()
}

/// Works like the Sort By menu: the chosen key again reverses the order.
fn default_sort_row(cx: &App) -> AnyElement {
    let theme = cx.theme();
    let now = prefs(cx).listing.default_view();
    let choices = SortKey::ALL.into_iter().enumerate().map(|(i, key)| {
        let id = ("settings-default-sort", i);
        let chosen = key == now.sort.key;
        let label = match chosen && key != SortKey::None {
            true => format!("{} {}", key.label(), now.sort.direction.arrow()),
            false => key.label().to_string(),
        };
        segment(id, label, chosen, theme).on_click(choose(FolderView {
            view: now.view,
            sort: now.sort.clicked(key),
        }))
    });
    row(
        tr("Default sort order"),
        tr("What they are sorted by. Click the chosen order again to reverse it."),
        segments(choices, theme).flex_wrap().max_w(px(300.)),
        theme,
    )
    .into_any_element()
}

fn folders_on_top_row(cx: &App) -> AnyElement {
    toggle_row(
        "settings-folders-on-top",
        tr("Keep folders on top"),
        tr("Folders come before files, whatever the list is sorted by."),
        prefs(cx).listing.folders_first,
        |p, v| p.listing.folders_first = v,
        cx,
    )
}

/// How many folders have their own view, and a way to forget them all.
fn remembered_row(cx: &Context<SettingsView>) -> AnyElement {
    let theme = cx.theme();
    let count = folder_views::count(cx);
    let description = match count {
        0 => tr("No folder has its own view yet.").to_string(),
        _ => in_words(count),
    };
    let forget = (count > 0).then(|| {
        button("settings-forget-views", tr("Forget All…"), theme)
            .on_click(cx.listener(|this, _, window, cx| this.ask_to_forget_views(window, cx)))
    });
    row(
        tr("Remembered views"),
        description,
        div().children(forget),
        theme,
    )
    .into_any_element()
}

fn in_words(count: usize) -> String {
    format_count(
        count,
        tr("folder has its own view."),
        tr("folders have their own view."),
    )
}

impl SettingsView {
    fn ask_to_forget_views(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let message = format!(
            "{} {}",
            in_words(folder_views::count(cx)),
            tr("This can't be undone.")
        );
        let dialog = cx.new(|cx| {
            ConfirmDialog::new(
                tr("Forget the views of all folders?"),
                message,
                tr("Forget All"),
                true,
                |_, cx| folder_views::forget_all(cx),
                cx,
            )
        });
        self.show_modal(dialog, window, cx);
    }
}
