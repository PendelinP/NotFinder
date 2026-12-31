//! App-level commands with fixed keys (not on the Keybinds page).

use gpui::actions;

actions!(
    app,
    [
        /// Quit NotFinder (⌘Q).
        Quit,
        /// Show the About panel.
        About,
        /// Open Settings (⌘,).
        OpenSettings,
        /// Ask again what the first start asked: Explorer or Finder?
        ChooseSetup,
        /// Hide NotFinder (⌘H).
        Hide,
        /// Hide other apps (⌥⌘H).
        HideOthers,
        /// Show all apps.
        ShowAll,
        /// Minimize the window (⌘M).
        Minimize,
        /// Zoom the window.
        Zoom,
    ]
);
