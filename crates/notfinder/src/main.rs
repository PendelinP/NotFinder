//! NotFinder entry point. See docs/ARCHITECTURE.md for the module map.

mod actions;
mod app;
mod dialogs;
mod icons;
mod keymap;
mod listing;
mod notices;
mod ops;
mod pane;
mod paths;
mod prefs;
mod sidebar;
mod status_bar;
mod theme;
mod title_strip;
mod ui;
mod workspace;

fn main() {
    app::logging::init();
    app::run();
}
