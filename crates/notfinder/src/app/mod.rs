//! App startup: globals, keymap, menus, the main window and app-level
//! commands. `main.rs` calls [`run`].

pub mod logging;
pub mod menus;
pub mod quit;
mod smoke;
mod window;

use std::path::PathBuf;

use gpui::{App, Application};

use crate::actions::{app as app_actions, tabs};
use crate::dialogs::welcome;
use crate::pane::TabLocation;

pub fn run() {
    log::info!("NotFinder {} starting", env!("CARGO_PKG_VERSION"));
    window::prevent_key_window_freeze();
    // The UI icons (ui/glyphs.rs) are the app's assets.
    let application = Application::new().with_assets(crate::ui::glyphs::Assets);
    application.on_reopen(|cx| {
        if crate::workspace::windows::front(cx).is_none() {
            window::restore_windows(None, cx);
        }
    });
    // Folders and files from macOS (Dock, Open With, `open`), spec 11.
    let (url_tx, url_rx) = futures::channel::mpsc::unbounded();
    application.on_open_urls(move |urls| {
        let _ = url_tx.unbounded_send(urls);
    });
    application.run(move |cx: &mut App| {
        let first_start = crate::setup::is_first_start(); // before anything is saved
        crate::prefs::init(cx);
        crate::language::init(cx);
        crate::folder_views::init(cx);
        crate::theme::init(cx);
        crate::icons::init(cx);
        crate::keymap::init(cx); // also installs the menus
        crate::updater::init(cx);
        crate::settings::init(cx);
        crate::scripts::init(cx);
        crate::image_tools::init(cx);
        crate::remote::init(cx);
        crate::network::init(cx);
        register_app_actions(cx);
        quit::init(cx);
        crate::palette::init(cx); // the file index starts building now
        crate::search::saved::init(cx);
        crate::tags::init(cx);
        crate::drop_stack::init(cx);
        crate::workspace::windows::init(cx);
        crate::workspace::session_store::init(cx);

        window::restore_windows(start_location(), cx);
        cx.activate(true);
        if smoke::asks_at_first_start(first_start) {
            // Later: once the theme fits the light or dark mode of macOS.
            cx.defer(|cx| welcome::show(true, cx));
        }
        crate::workspace::external::listen(url_rx, |cx| window::restore_windows(None, cx), cx);
        smoke::run_if_requested(cx);
    });
}

/// A folder given on the command line, opened in a tab next to the
/// restored session (spec 11). A relative path is taken from the current
/// directory, so the title strip and the breadcrumb show the full path.
fn start_location() -> Option<TabLocation> {
    std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
        .map(|p| std::path::absolute(&p).unwrap_or(p))
        .map(|p| crate::terminal_bar::normalize_path(&p))
        .map(TabLocation::Local)
}

fn register_app_actions(cx: &mut App) {
    // Asks first while files are copied (`quit.rs`).
    cx.on_action(|_: &app_actions::Quit, cx| cx.quit());
    cx.on_action(|_: &app_actions::Hide, cx| cx.hide());
    cx.on_action(|_: &app_actions::HideOthers, cx| cx.hide_other_apps());
    cx.on_action(|_: &app_actions::ShowAll, cx| cx.unhide_other_apps());
    // Later: it reads the front window, which may be handling the key.
    cx.on_action(|_: &tabs::NewWindow, cx| cx.defer(window::new_window));
    cx.on_action(|action: &tabs::OpenInNewWindow, cx| {
        let location = action.location.clone();
        cx.defer(move |cx| window::open_in_new_window(location, cx));
    });
    // Later: the click may come from the window it is shown in.
    cx.on_action(|_: &app_actions::ChooseSetup, cx| {
        cx.defer(|cx| {
            if crate::workspace::windows::front(cx).is_none() {
                window::restore_windows(None, cx);
            }
            welcome::show(false, cx);
        })
    });
    // Outside a main window (Settings window, or no window at all).
    cx.on_action(|_: &app_actions::About, cx| crate::workspace::about::show(cx));
    cx.on_action(|_: &app_actions::OpenSettings, cx| crate::settings::open(cx));
}
