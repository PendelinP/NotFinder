//! The menu bar's special menus. AppKit adds the open windows and the
//! window commands to one menu and a search field to another; which ones it
//! has to be told, because it can't know them by a translated title.

use objc2::MainThreadMarker;
use objc2_app_kit::NSApplication;
use objc2_foundation::NSString;

/// Make the menu-bar menus titled `window` and `help` the Window and the
/// Help menu. Call it after the menu bar was set, on the main thread.
pub fn mark_window_and_help_menu(window: &str, help: &str) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let app = NSApplication::sharedApplication(mtm);
    let Some(bar) = app.mainMenu() else {
        return;
    };
    let submenu = |title: &str| bar.itemWithTitle(&NSString::from_str(title))?.submenu();
    if let Some(menu) = submenu(window) {
        app.setWindowsMenu(Some(&menu));
    }
    if let Some(menu) = submenu(help) {
        app.setHelpMenu(Some(&menu));
    }
}
