//! "What are you used to?" (spec 40 F42): what the question of the first
//! start (`dialogs/welcome.rs`) sets, and when it is asked by itself.
//!
//! [`Settings`] holds the settings it changes and works out new ones without
//! a window, so the rules are tested here. Nothing is saved before Start.

use std::path::Path;

use gpui::App;
use nf_theme::{Customization, MatchAppearance};

use crate::keymap::{self, Preset};
use crate::{paths, prefs, theme};

const FINDER_LIGHT: &str = "Finder Light";
const FINDER_DARK: &str = "Finder Dark";

/// The file manager someone is used to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Habit {
    Explorer,
    Finder,
}

/// The four switches of the question.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Switches {
    pub folder_tree: bool,
    pub windows_shortcuts: bool,
    pub double_click: bool,
    pub finder_colors: bool,
}

impl Switches {
    pub fn for_habit(habit: Habit) -> Self {
        let explorer = habit == Habit::Explorer;
        Switches {
            folder_tree: explorer,
            windows_shortcuts: explorer,
            // Both open folders with a double-click.
            double_click: true,
            finder_colors: !explorer,
        }
    }
}

/// The settings the question changes.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    folder_tree: bool,
    preset: Preset,
    double_click: bool,
    look: Customization,
}

impl Settings {
    pub fn now(cx: &App) -> Self {
        let prefs = prefs::prefs(cx);
        Settings {
            folder_tree: prefs.sidebar.explorer_tree,
            preset: keymap::preset(cx),
            double_click: prefs.explorer.double_click_opens_folders,
            look: theme::customization(cx).clone(),
        }
    }

    /// These settings with `switches`, while macOS is in dark mode or not.
    fn with(&self, switches: Switches, dark: bool) -> Self {
        Settings {
            folder_tree: switches.folder_tree,
            preset: match switches.windows_shortcuts {
                true => Preset::WindowsExplorer,
                false => Preset::Macos,
            },
            double_click: switches.double_click,
            look: look(&self.look, switches.finder_colors, dark),
        }
    }

    /// Use these settings in every window, without saving them.
    fn show(self, cx: &mut App) {
        prefs::update_unsaved(cx, |p| {
            p.sidebar.explorer_tree = self.folder_tree;
            p.explorer.double_click_opens_folders = self.double_click;
        });
        keymap::set_preset_unsaved(self.preset, cx);
        theme::update_unsaved(cx, |c| *c = self.look);
    }
}

/// `before` with Finder's colours, or without them: then the colours stay as
/// they were, and only if those were Finder's, the default ones come.
fn look(before: &Customization, finder: bool, dark: bool) -> Customization {
    let is_finder = [FINDER_LIGHT, FINDER_DARK].contains(&before.theme.name.as_str());
    let mut look = before.clone();
    look.match_appearance = match (finder, is_finder) {
        (true, _) => MatchAppearance {
            enabled: true,
            light: FINDER_LIGHT.to_string(),
            dark: FINDER_DARK.to_string(),
        },
        (false, true) => MatchAppearance::default(),
        (false, false) => return look,
    };
    if let Some(theme) = look.match_appearance.preset_for(dark) {
        look.set_theme(theme);
    }
    look
}

/// Show what `switches` make of the settings `before` the question.
pub fn try_out(before: &Settings, switches: Switches, cx: &mut App) {
    let dark = theme::system_is_dark(cx);
    before.with(switches, dark).show(cx);
}

/// Keep what is shown.
pub fn save(cx: &App) {
    prefs::save(cx);
    keymap::save(cx);
    theme::save(cx);
}

/// Go back to the settings `before` the question.
pub fn undo(before: &Settings, cx: &mut App) {
    before.clone().show(cx);
    // macOS may have changed between light and dark in the meantime, which
    // also saved the colours that were shown.
    theme::apply_system_appearance(theme::system_is_dark(cx), cx);
    theme::save(cx);
}

/// Whether NotFinder has never run here before. Ask before anything is
/// saved. Everyone who used an earlier version has at least a session, so an
/// update never brings up the question.
pub fn is_first_start() -> bool {
    nothing_saved_in(&paths::support_dir())
}

fn nothing_saved_in(support_dir: &Path) -> bool {
    [
        paths::session_file(),
        paths::prefs_file(),
        paths::theme_file(),
        paths::keymap_file(),
    ]
    .iter()
    .filter_map(|file| file.file_name())
    .all(|name| matches!(support_dir.join(name).try_exists(), Ok(false)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scripts::testdir::TestDir;
    use nf_theme::presets;

    fn settings(theme: &str, match_appearance: MatchAppearance) -> Settings {
        let mut look = Customization {
            match_appearance,
            ..Default::default()
        };
        look.set_theme(presets::by_name(theme).unwrap());
        Settings {
            folder_tree: false,
            preset: Preset::Macos,
            double_click: false,
            look,
        }
    }

    /// As NotFinder starts for the first time, on a Mac in dark mode.
    fn defaults() -> Settings {
        settings(presets::DEFAULT_DARK, MatchAppearance::default())
    }

    #[test]
    fn explorer_brings_the_tree_and_its_shortcuts() {
        let chosen = defaults().with(Switches::for_habit(Habit::Explorer), true);
        assert!(chosen.folder_tree && chosen.double_click);
        assert_eq!(chosen.preset, Preset::WindowsExplorer);
        assert_eq!(chosen.look, defaults().look);
    }

    #[test]
    fn finder_brings_its_colors_in_light_and_dark_mode() {
        let switches = Switches::for_habit(Habit::Finder);
        for (dark, name) in [(true, FINDER_DARK), (false, FINDER_LIGHT)] {
            let chosen = defaults().with(switches, dark);
            assert!(!chosen.folder_tree && chosen.double_click);
            assert_eq!(chosen.preset, Preset::Macos);
            assert_eq!(chosen.look.theme.name, name);
            let matching = &chosen.look.match_appearance;
            assert!(matching.enabled);
            // The other one is there once macOS changes.
            assert_eq!(matching.preset_for(true).unwrap().name, FINDER_DARK);
            assert_eq!(matching.preset_for(false).unwrap().name, FINDER_LIGHT);
        }
    }

    #[test]
    fn each_switch_works_on_its_own() {
        let none = Switches {
            folder_tree: false,
            windows_shortcuts: false,
            double_click: false,
            finder_colors: false,
        };
        assert_eq!(defaults().with(none, true), defaults());
        let tree = Switches {
            folder_tree: true,
            ..none
        };
        let expected = Settings {
            folder_tree: true,
            ..defaults()
        };
        assert_eq!(defaults().with(tree, true), expected);
    }

    /// The question can be asked again from Settings.
    #[test]
    fn own_colors_stay_unless_finders_are_wanted() {
        let fixed = MatchAppearance {
            enabled: false,
            ..Default::default()
        };
        let own = settings("Dracula", fixed.clone());
        let explorer = Switches::for_habit(Habit::Explorer);
        assert_eq!(own.with(explorer, true).look, own.look);
        let finder = Switches::for_habit(Habit::Finder);
        assert_eq!(own.with(finder, true).look.theme.name, FINDER_DARK);

        // From Finder's colours, whether they follow macOS or not.
        let following = defaults().with(finder, false);
        for before in [following, settings(FINDER_LIGHT, fixed)] {
            let look = before.with(explorer, false).look;
            assert_eq!(look.theme.name, presets::DEFAULT_LIGHT);
            assert_eq!(look.match_appearance, MatchAppearance::default());
        }
    }

    #[test]
    fn only_a_mac_without_any_settings_is_new() {
        let dir = TestDir::new("first-start");
        let missing = dir.path().join("not there yet");
        assert!(nothing_saved_in(&missing));
        assert!(nothing_saved_in(dir.path()));
        // Not written by using NotFinder.
        std::fs::create_dir(dir.path().join("actions")).unwrap();
        assert!(nothing_saved_in(dir.path()));
        for name in ["session.json", "prefs.json", "theme.json", "keymap.json"] {
            let file = dir.path().join(name);
            std::fs::write(&file, "{}").unwrap();
            assert!(!nothing_saved_in(dir.path()), "{name}");
            std::fs::remove_file(&file).unwrap();
        }
    }
}
