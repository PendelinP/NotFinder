//! NotFinder entry point. See docs/ARCHITECTURE.md for the module map.

mod actions;
mod app;
mod cloud;
mod compare;
mod dialogs;
mod disk_usage;
mod drop_stack;
mod duplicates;
mod find;
mod folder_views;
mod icons;
mod image_tools;
mod inspector;
mod keymap;
mod language;
mod listing;
mod network;
mod notices;
mod ops;
mod palette;
mod pane;
mod paths;
mod prefs;
mod preview;
mod remote;
mod scripts;
mod search;
mod settings;
mod setup;
mod sidebar;
mod smart_folders;
mod status_bar;
mod tags;
mod terminal_bar;
mod theme;
mod title_strip;
mod toasts;
mod ui;
mod updater;
mod workspace;

fn main() {
    // ssh starts NotFinder as its password helper (spec 24); answer and quit.
    if let Some(code) = nf_remote::askpass::run_if_requested() {
        std::process::exit(code);
    }
    app::logging::init();
    app::run();
}
