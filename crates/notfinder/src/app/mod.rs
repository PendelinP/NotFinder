//! App startup: globals, keymap, menus, the main window and app-level
//! commands. `main.rs` calls [`run`].

pub mod logging;
pub mod menus;
mod smoke;
mod window;

use std::path::PathBuf;

use gpui::{App, Application};

use crate::actions::app as app_actions;
use crate::pane::TabLocation;

pub fn run() {
    log::info!("NotFinder {} starting", env!("CARGO_PKG_VERSION"));
    let application = Application::new();
    application.on_reopen(|cx| {
        if cx.windows().is_empty() {
            window::open_main_window(None, cx);
        }
    });
    // Folders and files from macOS (Dock, Open With, `open`), spec 11.
    let (url_tx, url_rx) = futures::channel::mpsc::unbounded();
    application.on_open_urls(move |urls| {
        let _ = url_tx.unbounded_send(urls);
    });
    application.run(move |cx: &mut App| {
        crate::prefs::init(cx);
        crate::theme::init(cx);
        crate::icons::init(cx);
        crate::keymap::init(cx); // also installs the menus
        register_app_actions(cx);

        window::open_main_window(start_location(), cx);
        cx.activate(true);
        crate::workspace::external::listen(url_rx, |cx| window::open_main_window(None, cx), cx);
        smoke::run_if_requested(cx);
    });
}

/// A folder given on the command line, opened in a tab next to the
/// restored session (spec 11).
fn start_location() -> Option<TabLocation> {
    std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
        .map(TabLocation::Local)
}

fn register_app_actions(cx: &mut App) {
    cx.on_action(|_: &app_actions::Quit, cx| cx.quit());
    cx.on_action(|_: &app_actions::Hide, cx| cx.hide());
    cx.on_action(|_: &app_actions::HideOthers, cx| cx.hide_other_apps());
    cx.on_action(|_: &app_actions::ShowAll, cx| cx.unhide_other_apps());
    // Without a window (all closed), reopen one for window-level commands.
    cx.on_action(|_: &app_actions::About, cx| {
        if cx.windows().is_empty() {
            window::open_main_window(start_location(), cx);
        }
    });
    cx.on_action(|_: &app_actions::OpenSettings, cx| {
        if cx.windows().is_empty() {
            window::open_main_window(start_location(), cx);
        }
    });
}
