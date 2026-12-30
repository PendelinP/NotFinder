//! User preferences, persisted as `prefs.json` (docs/specs/34-settings.md).
//!
//! Each Settings area has its own section struct in its own file. To add a
//! preference, add a field (with a default) to the section it belongs to.
//! To add a section, create `prefs/<area>.rs` and add one field to [`Prefs`].
//! Every struct uses `#[serde(default)]` so old and new files keep loading.

mod connections;
mod developer;
mod explorer;
mod inspector;
mod interface;
mod listing;
mod palette;
mod scripts;
mod sidebar;
mod tags;
mod terminal;

pub use connections::ConnectionsPrefs;
pub use developer::DeveloperPrefs;
pub use explorer::ExplorerPrefs;
pub use inspector::InspectorPrefs;
pub use interface::InterfacePrefs;
pub use listing::ListingPrefs;
pub use palette::PalettePrefs;
pub use scripts::ScriptsPrefs;
pub use sidebar::SidebarPrefs;
pub use tags::TagsPrefs;
pub use terminal::TerminalPrefs;

use gpui::{App, Global};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    /// General › Explorer: the language.
    pub interface: InterfacePrefs,
    /// General › Explorer: how the file list behaves.
    pub explorer: ExplorerPrefs,
    /// Listing display options without a Settings control (hidden files,
    /// folders first, group by kind).
    pub listing: ListingPrefs,
    /// General › Sidebar and the sidebar's own toggles.
    pub sidebar: SidebarPrefs,
    /// General › Command Palette.
    pub palette: PalettePrefs,
    /// General › Terminal mode and Terminal history.
    pub terminal: TerminalPrefs,
    /// General › Connections (SFTP servers).
    pub connections: ConnectionsPrefs,
    /// General › Inspector: preview and information panel.
    pub inspector: InspectorPrefs,
    /// General › Script Actions.
    pub scripts: ScriptsPrefs,
    /// General › Developer: the frame rate meter.
    pub developer: DeveloperPrefs,
    /// The colours of own Finder tags (no Settings control).
    pub tags: TagsPrefs,
}

impl Prefs {
    /// Load `prefs.json`; missing or broken files give the defaults.
    pub fn load() -> Self {
        let mut prefs: Prefs =
            crate::paths::read_json(&crate::paths::prefs_file()).unwrap_or_default();
        prefs.inspector.migrate();
        prefs.clamp();
        prefs
    }

    /// Bring out-of-range values back into range after loading.
    fn clamp(&mut self) {
        self.sidebar.clamp();
        self.palette.clamp();
        self.terminal.clamp();
    }
}

pub struct PrefsGlobal(pub Prefs);

impl Global for PrefsGlobal {}

/// The current preferences.
pub fn prefs(cx: &App) -> &Prefs {
    &cx.global::<PrefsGlobal>().0
}

/// Change preferences: updates the global, saves `prefs.json` in the
/// background and refreshes all windows. Observers of [`PrefsGlobal`]
/// (`cx.observe_global::<PrefsGlobal>`) are notified.
pub fn update(cx: &mut App, change: impl FnOnce(&mut Prefs)) {
    if update_unsaved(cx, change) {
        save(cx);
    }
}

/// [`update`] without saving, for a value that changes many times a second
/// while something is dragged: call [`save`] when it is let go. Returns
/// whether anything changed.
pub fn update_unsaved(cx: &mut App, change: impl FnOnce(&mut Prefs)) -> bool {
    let mut prefs = cx.global::<PrefsGlobal>().0.clone();
    change(&mut prefs);
    if prefs == cx.global::<PrefsGlobal>().0 {
        return false;
    }
    cx.set_global(PrefsGlobal(prefs));
    cx.refresh_windows();
    true
}

/// Save `prefs.json` in the background.
pub fn save(cx: &App) {
    save_in_background(prefs(cx).clone(), cx);
}

fn save_in_background(prefs: Prefs, cx: &App) {
    cx.background_executor()
        .spawn(async move {
            let path = crate::paths::prefs_file();
            let result = serde_json::to_vec_pretty(&prefs)
                .map_err(std::io::Error::other)
                .and_then(|json| crate::paths::write_atomic(&path, &json));
            if let Err(e) = result {
                log::error!("can't save {}: {e}", path.display());
            }
        })
        .detach();
}

pub fn init(cx: &mut App) {
    cx.set_global(PrefsGlobal(Prefs::load()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_spec() {
        let p = Prefs::default();
        assert!(!p.listing.show_hidden_files);
        assert!(!p.listing.folders_first);
        assert!(!p.explorer.return_opens_items);
        assert!(!p.explorer.double_click_opens_folders);
        assert!(p.explorer.show_parent_row);
        assert!(p.explorer.sounds);
        assert!(!p.sidebar.rail);
        assert!(p.connections.use_ssh_config);
        assert!(!p.connections.ssh_choice_made);
        assert!(!p.scripts.enabled);
    }

    #[test]
    fn partial_and_unknown_fields_load() {
        let json = r#"{ "listing": { "show_hidden_files": true }, "future": { "x": 1 } }"#;
        let p: Prefs = serde_json::from_str(json).unwrap();
        assert!(p.listing.show_hidden_files);
        assert!(p.explorer.show_parent_row);
    }

    #[test]
    fn roundtrip() {
        let mut p = Prefs::default();
        p.explorer.return_opens_items = true;
        let back: Prefs = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(back, p);
    }
}
