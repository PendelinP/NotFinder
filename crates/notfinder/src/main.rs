//! NotFinder entry point. See docs/ARCHITECTURE.md for the module map.

mod actions;
mod app;
mod cloud;
mod dialogs;
mod icons;
mod image_tools;
mod inspector;
mod keymap;
mod listing;
mod notices;
mod ops;
mod palette;
mod pane;
mod paths;
mod prefs;
mod preview;
mod scripts;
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
