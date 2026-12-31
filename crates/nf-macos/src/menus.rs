//! The menu bar's special menus. AppKit adds the open windows and the
//! window commands to one menu and a search field to another; which ones it
//! has to be told, because it can't know them by a translated title. The
//! same goes for items that only appear while ⌥ is held.

use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSEventModifierFlags as Modifiers, NSEventType};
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

/// Show each of `items` in the menu-bar menu titled `menu` only while ⌥ is
/// held, in place of the item above it ("Close Window" becomes "Close All").
/// This is AppKit's own way, so it needs matching shortcuts: an item whose
/// shortcut isn't the one above plus ⌥ stays an ordinary item. Call it after
/// the menu bar was set, on the main thread.
pub fn show_with_option(menu: &str, items: &[&str]) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let menu = NSApplication::sharedApplication(mtm)
        .mainMenu()
        .and_then(|bar| bar.itemWithTitle(&NSString::from_str(menu)))
        .and_then(|item| item.submenu());
    let Some(menu) = menu else {
        return;
    };
    for title in items {
        let index = menu.indexOfItemWithTitle(&NSString::from_str(title));
        if index < 1 {
            continue;
        }
        let (Some(above), Some(item)) = (menu.itemAtIndex(index - 1), menu.itemAtIndex(index))
        else {
            continue;
        };
        let modifiers = with_option(
            (
                &above.keyEquivalent().to_string(),
                above.keyEquivalentModifierMask(),
            ),
            (
                &item.keyEquivalent().to_string(),
                item.keyEquivalentModifierMask(),
            ),
        );
        if let Some(modifiers) = modifiers {
            item.setKeyEquivalentModifierMask(modifiers);
            item.setAlternate(true);
        }
    }
}

/// The modifiers with which an item can take the place of the one `above` it
/// while ⌥ is held, given the shortcuts of both. Without shortcuts the
/// modifiers alone tell AppKit when to show it.
fn with_option(above: (&str, Modifiers), item: (&str, Modifiers)) -> Option<Modifiers> {
    if above.0.is_empty() && item.0.is_empty() {
        return Some(above.1 | Modifiers::Option);
    }
    let matches = above.0 == item.0
        && !above.1.contains(Modifiers::Option)
        && item.1 == above.1 | Modifiers::Option;
    matches.then_some(item.1)
}

/// Whether the event being handled is a mouse click with ⌥ held. On the red
/// button of a window that means all windows. Main thread only.
pub fn is_option_click() -> bool {
    let event = MainThreadMarker::new()
        .and_then(|mtm| NSApplication::sharedApplication(mtm).currentEvent());
    event.is_some_and(|event| {
        matches!(
            event.r#type(),
            NSEventType::LeftMouseDown | NSEventType::LeftMouseUp
        ) && event.modifierFlags().contains(Modifiers::Option)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const COMMAND: Modifiers = Modifiers::Command;
    const OPTION: Modifiers = Modifiers::Option;
    const SHIFT: Modifiers = Modifiers::Shift;

    #[test]
    fn the_same_shortcut_with_option_takes_the_place() {
        let close_tab = ("w", COMMAND);
        let close_window = ("w", COMMAND | SHIFT);
        assert_eq!(
            with_option(close_tab, ("w", COMMAND | OPTION)),
            Some(COMMAND | OPTION)
        );
        assert_eq!(
            with_option(close_window, ("w", COMMAND | SHIFT | OPTION)),
            Some(COMMAND | SHIFT | OPTION)
        );
        assert_eq!(
            with_option(("", COMMAND), ("", COMMAND)),
            Some(COMMAND | OPTION)
        );
    }

    /// Whoever gives one of them a shortcut of its own sees both.
    #[test]
    fn other_shortcuts_stay_ordinary_items() {
        let above = ("w", COMMAND);
        for item in [
            ("x", COMMAND | OPTION),
            ("w", COMMAND | SHIFT | OPTION),
            ("w", COMMAND),
            ("", COMMAND),
        ] {
            assert_eq!(with_option(above, item), None, "{item:?}");
        }
        let with_option_itself = ("w", COMMAND | OPTION);
        assert_eq!(with_option(with_option_itself, with_option_itself), None);
        assert_eq!(with_option(("", COMMAND), ("w", COMMAND | OPTION)), None);
    }
}
