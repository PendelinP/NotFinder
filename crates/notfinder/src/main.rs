//! NotFinder entry point. See docs/ARCHITECTURE.md for the module map.

mod actions;
mod app;
mod cloud;
mod icons;
mod keymap;
mod listing;
mod notices;
mod palette;
mod pane;
mod paths;
mod prefs;
mod search;
mod settings;
mod sidebar;
mod status_bar;
mod terminal_bar;
mod theme;
mod title_strip;
mod ui;
mod updater;
mod workspace;

fn main() {
    app::logging::init();
    app::run();
}
