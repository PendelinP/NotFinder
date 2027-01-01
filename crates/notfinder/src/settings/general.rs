//! Settings › General (docs/specs/34-settings.md §4). Cards whose
//! preferences belong to another area delegate to that area's module
//! (connections, script actions).

use gpui::{div, prelude::*, px, AnyElement, App, Context, Global, SharedString, Window};
use nf_i18n::{tf, tr};
use nf_macos::default_handler as handler;

use super::widgets::{self, card, row, row_with_note, switch};
use super::SettingsView;
use crate::prefs::{self, Prefs};
use crate::theme::ActiveTheme;
use crate::updater::{self, version, Status};

pub const SECTIONS: &[&str] = &[
    "Explorer",
    "Inspector",
    "Command Palette",
    "Sidebar",
    "Connections",
    "Script Actions",
    "Software Update",
    "Developer",
];

const BUNDLE_ID: &str = "io.github.pendelinp.notfinder";

/// "Open folders in NotFinder": the real LaunchServices state, read once
/// and re-read after each change (spec 22; F04). Not a stored preference.
#[derive(Default)]
pub struct FolderApp {
    is_default: Option<bool>,
    busy: bool,
    warning: Option<SharedString>,
}

impl Global for FolderApp {}

impl FolderApp {
    pub fn ensure_loaded(cx: &mut App) {
        if cx.has_global::<FolderApp>() {
            return;
        }
        cx.set_global(FolderApp {
            busy: true,
            ..Default::default()
        });
        Self::reread(None, cx);
    }

    fn reread(warning: Option<SharedString>, cx: &mut App) {
        let read = cx
            .background_executor()
            .spawn(async { handler::is_default_folder_handler(BUNDLE_ID) });
        cx.spawn(async move |cx| {
            let is_default = read.await;
            cx.update(|cx| {
                cx.set_global(FolderApp {
                    is_default: Some(is_default),
                    busy: false,
                    warning,
                });
                cx.refresh_windows();
            })
            .ok();
        })
        .detach();
    }

    fn toggle(cx: &mut App) {
        let state = cx.global::<FolderApp>();
        if state.busy {
            return;
        }
        let enable = !state.is_default.unwrap_or(false);
        cx.global_mut::<FolderApp>().busy = true;
        let change = cx.background_executor().spawn(async move {
            let bundle = if enable {
                BUNDLE_ID
            } else {
                handler::FINDER_BUNDLE_ID
            };
            handler::set_default_handler(handler::FOLDER_CONTENT_TYPE, bundle)
        });
        cx.spawn(async move |cx| {
            let result = change.await;
            cx.update(|cx| {
                let warning = result.err().map(|status| {
                    log::warn!("LaunchServices refused the folder handler change ({status})");
                    SharedString::from(handler::refusal_message(status))
                });
                // The switch always shows the real state (F04).
                Self::reread(warning, cx);
            })
            .ok();
        })
        .detach();
    }
}

pub(super) fn toggle_row(
    id: &'static str,
    title: &'static str,
    description: impl Into<SharedString>,
    value: bool,
    set: fn(&mut Prefs, bool),
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    row(
        title,
        description,
        switch(id, value, theme).on_click(move |_, _, cx| prefs::update(cx, |p| set(p, !value))),
        theme,
    )
    .into_any_element()
}

/// "Text size" of the List and Column view rows: − / value / +.
fn text_size_row(cx: &App) -> AnyElement {
    let theme = cx.theme();
    let size = prefs::prefs(cx).listing.text_size();
    let step = |steps: i32| {
        move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut App| {
            prefs::update(cx, |p| p.listing.step_text_size(steps))
        }
    };
    let stepper = div()
        .flex()
        .flex_row()
        .items_center()
        .child(widgets::step_button(("settings-text-size", 0usize), "−", theme).on_click(step(-1)))
        .child(widgets::step_value(format!("{size} px"), theme))
        .child(widgets::step_button(("settings-text-size", 1usize), "+", theme).on_click(step(1)));
    row(
        tr("Text size"),
        tr(
            "The size of file and folder names in List and Column view, the sidebar and the \
         tabs, 11–20 px.",
        ),
        stepper,
        theme,
    )
    .into_any_element()
}

fn explorer_card(cx: &Context<SettingsView>) -> AnyElement {
    let p = &prefs::prefs(cx).explorer;
    let folder = cx.try_global::<FolderApp>();
    let theme = cx.theme();
    let folder_on = folder.and_then(|f| f.is_default).unwrap_or(false);
    let folder_busy = folder.is_none_or(|f| f.busy);
    let folder_row = row_with_note(
        tr("Open folders in NotFinder"),
        tr(
            "Makes NotFinder the default app for folders, so `open .` in Terminal and folders \
         opened from other apps show up here. Finder keeps working; turning it off hands \
         folders back to Finder.",
        ),
        folder.and_then(|f| f.warning.clone()),
        switch("settings-folder-app", folder_on, theme)
            .when(folder_busy, |d| d.opacity(0.5))
            .on_click(|_, _, cx| FolderApp::toggle(cx)),
        theme,
    )
    .into_any_element();
    let [remember_views, default_view, default_sort, folders_on_top, remembered_views] =
        super::folder_views::rows(cx);
    let rows =
        vec![
        row(
            tr("Set up like Explorer or Finder"),
            tr("The question from the first start: folder tree, shortcuts, double-click and \
             colors in one go."),
            widgets::button("settings-setup", tr("Choose…"), theme)
                .on_click(|_, _, cx| cx.dispatch_action(&crate::actions::app::ChooseSetup)),
            theme,
        )
        .into_any_element(),
        super::language::row_element(cx),
        toggle_row(
            "settings-open-in-tab",
            tr("Open Settings in a tab"),
            tr("Settings opens as a tab in the main window instead of its own window."),
            p.open_settings_in_tab,
            |p, v| p.explorer.open_settings_in_tab = v,
            cx,
        ),
        toggle_row(
            "settings-parent-row",
            tr("Show \"..\" (up one level)"),
            tr("List view starts with a \"..\" row that goes to the enclosing folder."),
            p.show_parent_row,
            |p, v| p.explorer.show_parent_row = v,
            cx,
        ),
        remember_views,
        default_view,
        default_sort,
        folders_on_top,
        remembered_views,
        text_size_row(cx),
        toggle_row(
            "settings-alternate-rows",
            tr("Alternate row colors"),
            tr("List view shades every second row, as in Finder. The colors follow the theme; \
             pick your own in Customization › List Rows."),
            prefs::prefs(cx).listing.alternate_row_colors,
            |p, v| p.listing.alternate_row_colors = v,
            cx,
        ),
        toggle_row(
            "settings-fit-columns",
            tr("Resize columns to fit filenames"),
            tr("In Column view, each column gets as wide as its longest name (140–460 px). \
             Dragging a column's edge still works."),
            prefs::prefs(cx).listing.fit_column_widths,
            |p, v| p.listing.fit_column_widths = v,
            cx,
        ),
        toggle_row(
            "settings-double-click",
            tr("Double-click to open folders"),
            tr("A single click only selects a folder; a double-click opens it, as in Finder. \
             Off: a single click opens folders."),
            p.double_click_opens_folders,
            |p, v| p.explorer.double_click_opens_folders = v,
            cx,
        ),
        toggle_row(
            "settings-return-opens",
            tr("Return opens items"),
            tr("Return opens the selected folder or file. Off: Return renames, as in Finder \
             (F2 always renames)."),
            p.return_opens_items,
            |p, v| p.explorer.return_opens_items = v,
            cx,
        ),
        folder_row,
        toggle_row(
            "settings-filter-button",
            tr("Filter button"),
            tr("Shows the \"Filter\" pill in each pane's bottom-right corner. \"/\" opens the \
             filter either way."),
            p.filter_button,
            |p, v| p.explorer.filter_button = v,
            cx,
        ),
        toggle_row(
            "settings-confirm-trash",
            tr("Ask before moving to Trash"),
            tr("Move to Trash asks first, from the keyboard, the menus and the context menu. \
             Off: items go to the Trash at once (⌘Z puts them back)."),
            p.confirm_trash,
            |p, v| p.explorer.confirm_trash = v,
            cx,
        ),
        toggle_row(
            "settings-sounds",
            tr("Sounds"),
            tr("Plays Finder's sounds when items go to the Trash, are deleted, or are done \
             copying or moving. macOS can turn off all interface sounds in System Settings › \
             Sound."),
            p.sounds,
            |p, v| p.explorer.sounds = v,
            cx,
        ),
        toggle_row(
            "settings-terminal-mode",
            tr("Terminal mode"),
            tr("Shows the command bar at the bottom of the window."),
            prefs::prefs(cx).terminal.enabled,
            |p, v| p.terminal.enabled = v,
            cx,
        ),
        toggle_row(
            "settings-terminal-history",
            tr("Terminal history"),
            tr("Shows typed commands and their output above the terminal input."),
            prefs::prefs(cx).terminal.history,
            |p, v| p.terminal.history = v,
            cx,
        ),
    ];
    card(
        tr("Explorer"),
        Some(tr("Navigation and the file list.")),
        rows,
        theme,
    )
    .into_any_element()
}

fn inspector_card(cx: &App) -> AnyElement {
    let p = &prefs::prefs(cx).inspector;
    let preview = match crate::keymap::display_binding("preview.toggle", cx) {
        Some(key) => {
            tf!("Shows the inspector with a preview of what you select. {key} toggles it too.")
        }
        None => tr("Shows the inspector with a preview of what you select.").to_string(),
    };
    let in_columns = match crate::keymap::display_binding("preview.toggle", cx) {
        Some(key) => {
            tf!("Clicking a file shows its preview as the last column. {key} toggles it in that view.")
        }
        None => tr("Clicking a file shows its preview as the last column.").to_string(),
    };
    let rows = vec![
        toggle_row(
            "settings-inspector-preview",
            tr("Preview"),
            preview,
            p.preview,
            |p, v| p.inspector.preview = v,
            cx,
        ),
        toggle_row(
            "settings-inspector-keep-open",
            tr("Keep open without a selection"),
            tr("With nothing selected, it shows the current folder; off: it closes."),
            p.keep_open,
            |p, v| p.inspector.keep_open = v,
            cx,
        ),
        toggle_row(
            "settings-inspector-preview-folders",
            tr("Preview folders"),
            tr("Selecting a folder lists what's in it; off: only its icon."),
            p.preview_folders,
            |p, v| p.inspector.preview_folders = v,
            cx,
        ),
        toggle_row(
            "settings-inspector-preview-in-columns",
            tr("Preview in Column view"),
            in_columns,
            p.preview_in_columns,
            |p, v| p.inspector.preview_in_columns = v,
            cx,
        ),
        toggle_row(
            "settings-inspector-page-controls",
            tr("Preview page controls"),
            tr("PDFs scroll through every page and can be zoomed; off: the first page only."),
            p.page_controls,
            |p, v| p.inspector.page_controls = v,
            cx,
        ),
        toggle_row(
            "settings-inspector-information",
            tr("Information"),
            tr("Shows the item's details below the preview (kind, size, dates, dimensions, signature, tags)."),
            p.information,
            |p, v| p.inspector.information = v,
            cx,
        ),
    ];
    card(
        tr("Inspector"),
        Some(tr("The side panel that shows what you select.")),
        rows,
        cx.theme(),
    )
    .into_any_element()
}

fn palette_card(cx: &App) -> AnyElement {
    let theme = cx.theme();
    let p = &prefs::prefs(cx).palette;
    // The stepper and its typable field (palette/opacity_field.rs).
    let opacity_row = row(
        tr("Search window opacity"),
        tr("Opacity of the command palette panel, 20–100 %."),
        crate::palette::opacity_field::control(cx),
        theme,
    )
    .into_any_element();
    let preview = div()
        .px(px(16.))
        .py(px(12.))
        .child(palette_preview(p.opacity, cx))
        .into_any_element();
    let rows = vec![
        toggle_row(
            "settings-palette-history",
            tr("Command palette history"),
            tr("⌘P keeps its own query history; ↑ and ↓ cycle through previous searches."),
            p.history,
            |p, on| p.palette.history = on,
            cx,
        ),
        opacity_row,
        preview,
    ];
    card(
        tr("Command Palette"),
        Some(tr("The ⌘P search and actions.")),
        rows,
        theme,
    )
    .into_any_element()
}

/// A mock explorer with a miniature palette over it (spec 34 §4.3).
fn palette_preview(opacity: u8, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let bar = |w: f32, color| div().w(px(w)).h(px(6.)).rounded(px(3.)).bg(color);
    let chip = |color| div().size(px(10.)).rounded(px(3.)).bg(color);
    let file_row = |w: f32| {
        div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(8.))
            .child(chip(theme.accent.opacity(0.6)))
            .child(bar(w, theme.text_muted.opacity(0.5)))
    };
    let palette_row = |selected: bool, name: &'static str| {
        div()
            .px(px(8.))
            .py(px(3.))
            .rounded(px(4.))
            .when(selected, |d| d.bg(theme.pressed))
            .flex()
            .flex_row()
            .items_center()
            .gap(px(6.))
            .child(chip(theme.accent))
            .child(div().text_size(px(10.)).text_color(theme.text).child(name))
            .child(
                div()
                    .text_size(px(9.))
                    .text_color(theme.text_muted)
                    .child(format!("~/{name}")),
            )
    };
    div()
        .relative()
        .w_full()
        .h(px(178.))
        .rounded(px(8.))
        .overflow_hidden()
        .bg(theme.background)
        .border_1()
        .border_color(theme.border)
        .child(
            div()
                .p(px(12.))
                .flex()
                .flex_col()
                .gap(px(10.))
                .children([120., 90., 140., 70., 110., 100., 80., 130.].map(file_row)),
        )
        .child(
            div()
                .absolute()
                .top(px(18.))
                .left(px(60.))
                .right(px(60.))
                .rounded(px(8.))
                .bg(theme
                    .surface
                    .opacity(crate::theme::panel_opacity(opacity, cx)))
                .border_1()
                .border_color(theme.border_strong)
                .shadow_lg()
                .flex()
                .flex_col()
                .child(
                    div()
                        .px(px(10.))
                        .py(px(6.))
                        .border_b_1()
                        .border_color(theme.border_strong)
                        .text_size(px(11.))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .gap(px(6.))
                                .child(div().text_color(theme.accent).child("›"))
                                .child(div().text_color(theme.text).child("Documents")),
                        ),
                )
                .child(
                    div()
                        .p(px(4.))
                        .flex()
                        .flex_col()
                        .child(palette_row(true, "Documents"))
                        .child(palette_row(false, "Downloads")),
                )
                .child(
                    div()
                        .px(px(10.))
                        .py(px(4.))
                        .border_t_1()
                        .border_color(theme.border_strong)
                        .flex()
                        .flex_row()
                        .gap(px(12.))
                        .text_size(px(9.))
                        .text_color(theme.text_muted)
                        .child(tr("↩ Open"))
                        .child(tr("esc Close")),
                ),
        )
}

fn sidebar_card(cx: &App) -> AnyElement {
    let theme = cx.theme();
    let recent = prefs::prefs(cx).sidebar.recent_folders;
    let label = if recent == 0 {
        tr("Off").to_string()
    } else {
        recent.to_string()
    };
    let stepper = div()
        .flex()
        .flex_row()
        .items_center()
        .child(
            widgets::step_button("settings-recent-minus", "−", theme).on_click(|_, _, cx| {
                prefs::update(cx, |p| {
                    p.sidebar.recent_folders = p.sidebar.recent_folders.saturating_sub(1)
                })
            }),
        )
        .child(widgets::step_value(label, theme))
        .child(
            widgets::step_button("settings-recent-plus", "+", theme).on_click(|_, _, cx| {
                prefs::update(cx, |p| {
                    p.sidebar.recent_folders = (p.sidebar.recent_folders + 1).min(12)
                })
            }),
        );
    let sidebar = &prefs::prefs(cx).sidebar;
    let mut rows =
        vec![
        toggle_row(
            "settings-explorer-tree",
            tr("Explorer folder tree"),
            tr("Turns the sidebar into a navigation tree like Windows Explorer: folders get \
             disclosure triangles, a This Mac section appears, and the open folder is \
             revealed."),
            sidebar.explorer_tree,
            |p, v| p.sidebar.explorer_tree = v,
            cx,
        ),
        toggle_row(
            "settings-sidebar-groups",
            tr("Sidebar groups"),
            tr("Custom groups of files and folders in the sidebar (create them from the \
             sidebar's right-click menu)."),
            sidebar.groups_enabled,
            |p, v| p.sidebar.groups_enabled = v,
            cx,
        ),
        toggle_row(
            "settings-network",
            tr("Show computers on the network"),
            tr("A Network section lists the Macs, file servers, NAS drives and Windows PCs on \
             your local network. Click one to open its shared folders."),
            sidebar.network,
            |p, v| p.sidebar.network = v,
            cx,
        ),
        toggle_row(
            "settings-waterfall-tree",
            tr("Waterfall folder tree"),
            tr("An expandable tree of the current folder's subfolders at the bottom of the \
             sidebar."),
            sidebar.waterfall_tree,
            |p, v| p.sidebar.waterfall_tree = v,
            cx,
        ),
        row(
            tr("Recent folders"),
            tr("How many recently visited folders the sidebar lists, 0–12. 0 hides the \
             section."),
            stepper,
            theme,
        )
        .into_any_element(),
    ];
    rows.extend(favorite_rows(cx));
    card(tr("Sidebar"), None, rows, theme).into_any_element()
}

/// "Show <Name> in Favorites", one switch per default Favorite (spec 40
/// F25), described by the folder's friendly path; Disk Usage (F28),
/// Recents (F27) and the Trash (F33) first.
fn favorite_rows(cx: &App) -> Vec<AnyElement> {
    let theme = cx.theme();
    let sidebar = &prefs::prefs(cx).sidebar;
    let usage_id = crate::sidebar::DISK_USAGE_ID;
    let usage_shown = !sidebar.is_favorite_hidden(usage_id);
    let control =
        switch("settings-favorite-disk-usage", usage_shown, theme).on_click(move |_, _, cx| {
            prefs::update(cx, |p| p.sidebar.set_favorite_hidden(usage_id, usage_shown))
        });
    let disk_usage = row(
        tr("Show Disk Usage in Favorites"),
        tr("What takes up the space on this Mac, as a map of rectangles."),
        control,
        theme,
    )
    .into_any_element();
    let id = crate::sidebar::RECENTS_ID;
    let shown = !sidebar.is_favorite_hidden(id);
    let control = switch("settings-favorite-recents", shown, theme)
        .on_click(move |_, _, cx| prefs::update(cx, |p| p.sidebar.set_favorite_hidden(id, shown)));
    let recents = row(
        tr("Show Recents in Favorites"),
        tr("The files you opened lately, as Spotlight knows them."),
        control,
        theme,
    )
    .into_any_element();
    let trash_id = crate::sidebar::TRASH_ID;
    let trash_shown = !sidebar.is_favorite_hidden(trash_id);
    let control =
        switch("settings-favorite-trash", trash_shown, theme).on_click(move |_, _, cx| {
            prefs::update(cx, |p| p.sidebar.set_favorite_hidden(trash_id, trash_shown))
        });
    let trash = row(
        tr("Show Trash in Favorites"),
        tr("Deleted files of every drive. Drop files on it to move them there."),
        control,
        theme,
    )
    .into_any_element();
    let folders = crate::sidebar::default_favorites()
        .into_iter()
        .map(|(id, label, path)| {
            let shown = !sidebar.is_favorite_hidden(id);
            let control = switch(
                SharedString::from(format!("settings-favorite-{id}")),
                shown,
                theme,
            )
            .on_click(move |_, _, cx| {
                prefs::update(cx, |p| p.sidebar.set_favorite_hidden(id, shown))
            });
            row(
                tf!("Show {label} in Favorites"),
                crate::palette::engine::friendly(&path),
                control,
                theme,
            )
            .into_any_element()
        });
    [disk_usage, recents, trash]
        .into_iter()
        .chain(folders)
        .collect()
}

fn connections_card(cx: &App) -> AnyElement {
    crate::remote::settings::card_element(cx)
}

fn scripts_card(cx: &App) -> AnyElement {
    let theme = cx.theme();
    let enabled = crate::scripts::enabled(cx);
    let buttons = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.))
        .child(
            widgets::button("settings-scripts-reload", tr("Reload"), theme)
                .on_click(|_, _, cx| crate::scripts::reload(cx)),
        )
        .child(
            widgets::button("settings-scripts-open", tr("Open Scripts Folder"), theme)
                .on_click(|_, _, cx| crate::scripts::open_folder(cx)),
        );
    let rows = vec![
        row(
            tr("Run script actions"),
            tr(
                "Shows your own scripts from the Scripts folder in the right-click menu of \
             matching items and runs them with the selected paths. Only scripts you put \
             there run — treat it like your ~/bin.",
            ),
            switch("settings-scripts-enabled", enabled, theme)
                .on_click(move |_, _, cx| crate::scripts::set_enabled(!enabled, cx)),
            theme,
        )
        .into_any_element(),
        row(
            tr("Scripts folder"),
            crate::scripts::folder_status(cx),
            buttons,
            theme,
        )
        .into_any_element(),
    ];
    card(
        tr("Script Actions"),
        Some(tr("Run your own shell scripts from the right-click menu.")),
        rows,
        theme,
    )
    .into_any_element()
}

fn update_card(cx: &App) -> AnyElement {
    let theme = cx.theme();
    let status = updater::status(cx).clone();
    let self_update = updater::can_self_update(cx);
    let text = |s: String| {
        div()
            .text_size(px(12.))
            .text_color(theme.text_muted)
            .child(s)
    };
    let check = |id: &'static str, label: &'static str| {
        widgets::button(id, label, theme).on_click(|_, _, cx| updater::check(true, cx))
    };
    let control = div().flex().flex_row().items_center().gap(px(10.));
    let control = match status {
        Status::Idle => control.child(check("settings-update-check", tr("Check for Updates"))),
        Status::Checking => control.child(text(tr("Checking…").into())),
        Status::UpToDate => control
            .child(text(tr("You're up to date.").into()))
            .child(check("settings-update-again", tr("Check Again"))),
        Status::Failed => control
            .child(text(tr("Couldn't reach GitHub — try again.").into()))
            .child(check("settings-update-retry", tr("Try Again"))),
        Status::Available(release) => {
            let label = if self_update {
                tr("Install & Relaunch")
            } else {
                tr("Download manually")
            };
            control
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme.accent)
                        .child(tf!("{} is available.", release.tag)),
                )
                .child(
                    widgets::accent_button("settings-update-install", label, theme)
                        .on_click(|_, _, cx| updater::install(cx)),
                )
        }
        Status::Installing(release) => control.child(text(tf!(
            "Installing {}… the app will relaunch.",
            release.tag
        ))),
    };
    let rows = vec![row(
        version::version_line(),
        tr(
            "Checks GitHub for a newer release and installs it in place: the app replaces \
         itself and relaunches.",
        ),
        control,
        theme,
    )
    .into_any_element()];
    card(tr("Software Update"), None, rows, theme).into_any_element()
}

fn developer_card(cx: &App) -> AnyElement {
    // The meter itself: workspace/fps.rs.
    let rows = vec![toggle_row(
        "settings-fps-meter",
        tr("Frame rate meter"),
        tr("Shows a live FPS readout in the top-right of the window (costs some CPU)."),
        prefs::prefs(cx).developer.fps_meter,
        |p, v| p.developer.fps_meter = v,
        cx,
    )];
    card(
        tr("Developer"),
        Some(tr("Diagnostics for checking performance.")),
        rows,
        cx.theme(),
    )
    .into_any_element()
}

pub fn render(
    _view: &mut SettingsView,
    _window: &mut Window,
    cx: &mut Context<SettingsView>,
) -> Vec<AnyElement> {
    let theme = cx.theme().clone();
    vec![
        widgets::page_header(
            tr("General"),
            tr("How the explorer behaves and what the side panels show."),
            &theme,
        )
        .into_any_element(),
        explorer_card(cx),
        inspector_card(cx),
        palette_card(cx),
        sidebar_card(cx),
        connections_card(cx),
        scripts_card(cx),
        update_card(cx),
        developer_card(cx),
        div()
            .flex()
            .child(
                widgets::destructive_button(
                    "settings-reset-general",
                    tr("Reset General to Default"),
                    &theme,
                )
                // Everything in prefs.json; the folder app, servers, scripts,
                // keybindings and the theme are kept (spec 34 §4.9).
                .on_click(|_, _, cx| prefs::update(cx, |p| *p = Prefs::default())),
            )
            .into_any_element(),
    ]
}
