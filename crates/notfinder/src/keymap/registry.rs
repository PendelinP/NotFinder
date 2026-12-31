//! The rebindable-action model (docs/specs/35-keybindings.md §1–3,
//! 00-decisions.md #13).
//!
//! Each area declares its actions in `actions/<area>.rs` and lists them as
//! [`KeyAction`]s in that file's `key_actions()`. `actions::registry()`
//! concatenates the areas in canonical order.

use gpui::Action;
use nf_i18n::tr;
use serde::{Deserialize, Serialize};

pub type BuildAction = fn() -> Box<dyn Action>;

/// Keymap presets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Preset {
    #[default]
    #[serde(alias = "mac_os")]
    Macos,
    WindowsExplorer,
}

#[allow(dead_code)] // Settings › Keybinds lists the presets
impl Preset {
    pub const ALL: [Preset; 2] = [Preset::Macos, Preset::WindowsExplorer];

    pub fn label(self) -> &'static str {
        match self {
            Preset::Macos => "macOS",
            Preset::WindowsExplorer => "Windows Explorer",
        }
    }
}

/// Where an action's binding applies.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum KeyContext {
    /// Ordinary actions, dispatched from the main window whenever no text
    /// field has the keyboard.
    Browser,
    /// Text editing inside the command palette.
    PaletteEditing,
}

impl KeyContext {
    /// The GPUI key-context predicate the binding is registered with.
    pub fn predicate(self) -> &'static str {
        match self {
            KeyContext::Browser => "!TextInput",
            KeyContext::PaletteEditing => "Palette",
        }
    }
}

/// Groups on the Keybinds page, in display order. Palette, Preview and
/// Help actions are added by their areas.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Category {
    PaletteAndSearch,
    TabsAndPanes,
    Navigation,
    SelectionAndClipboard,
    FileOperations,
    View,
    Preview,
    Help,
    PaletteEditing,
}

#[allow(dead_code)] // Settings › Keybinds shows the group titles
impl Category {
    pub fn label(self) -> &'static str {
        tr(self.name())
    }

    /// The label in English.
    pub fn name(self) -> &'static str {
        match self {
            Category::PaletteAndSearch => "Palette & search",
            Category::TabsAndPanes => "Tabs & panes",
            Category::Navigation => "Navigation",
            Category::SelectionAndClipboard => "Selection & clipboard",
            Category::FileOperations => "File operations",
            Category::View => "View",
            Category::Preview => "Preview",
            Category::Help => "Help",
            Category::PaletteEditing => "Palette text editing",
        }
    }
}

/// One rebindable command.
#[derive(Clone)]
pub struct KeyAction {
    /// Stable id used in `keymap.json`, e.g. `nav.back`.
    pub id: &'static str,
    pub label: &'static str,
    #[allow(dead_code)] // Settings › Keybinds groups rows by category
    pub category: Category,
    pub context: KeyContext,
    /// A fixed extra key shown under the label, e.g. "Also ⌫".
    pub hint: Option<&'static str>,
    /// A built-in extra key of the macOS preset. It stays when the action
    /// gets another shortcut, but gives way to any action bound to it
    /// (spec 35 §4).
    pub mac_extra: Option<&'static str>,
    /// The same for the Windows Explorer preset, which doesn't take over
    /// the macOS one.
    pub windows_extra: Option<&'static str>,
    /// The default keys give way to any other action bound to them.
    pub gives_way: bool,
    /// Creates the GPUI action.
    pub build: BuildAction,
    /// macOS preset defaults; the first one is the primary binding.
    pub mac: &'static [&'static str],
    /// Windows Explorer preset defaults; `None` keeps the macOS defaults.
    pub windows: Option<&'static [&'static str]>,
    /// A key context where the action's keys also work although a text
    /// field has the keyboard (⌘P / ⌘F in the terminal bar).
    pub also_in: Option<&'static str>,
    /// A key context in which the action has nothing to do, and the action
    /// its keys run there instead (⌥⌘W in a window with a single tab).
    pub instead_in: Option<(&'static str, BuildAction)>,
}

fn build_default<A: Action + Default>() -> Box<dyn Action> {
    Box::new(A::default())
}

impl KeyAction {
    /// An action that can be built with `Default`.
    pub fn new<A: Action + Default>(
        id: &'static str,
        label: &'static str,
        category: Category,
    ) -> Self {
        Self::with_builder(id, label, category, build_default::<A>)
    }

    /// An action that carries data, built by `build`.
    pub fn with_builder(
        id: &'static str,
        label: &'static str,
        category: Category,
        build: BuildAction,
    ) -> Self {
        KeyAction {
            id,
            label,
            category,
            context: if category == Category::PaletteEditing {
                KeyContext::PaletteEditing
            } else {
                KeyContext::Browser
            },
            hint: None,
            mac_extra: None,
            windows_extra: None,
            gives_way: false,
            build,
            mac: &[],
            windows: None,
            also_in: None,
            instead_in: None,
        }
    }

    /// macOS defaults (also used by Windows Explorer unless overridden).
    pub fn mac(mut self, keys: &'static [&'static str]) -> Self {
        self.mac = keys;
        self
    }

    /// Windows Explorer defaults; `&[]` leaves the action unbound there.
    pub fn windows(mut self, keys: &'static [&'static str]) -> Self {
        self.windows = Some(keys);
        self
    }

    /// Also bind the action's keys in key context `context`.
    pub fn also_in(mut self, context: &'static str) -> Self {
        self.also_in = Some(context);
        self
    }

    /// Let the action's keys run `A` in key context `context`.
    pub fn instead_in<A: Action + Default>(mut self, context: &'static str) -> Self {
        self.instead_in = Some((context, build_default::<A>));
        self
    }

    pub fn hint(mut self, hint: &'static str) -> Self {
        self.hint = Some(hint);
        self
    }

    /// A built-in extra key of the macOS preset; the Keybinds page shows it
    /// as "Also …".
    pub fn mac_extra(mut self, key: &'static str) -> Self {
        self.mac_extra = Some(key);
        self
    }

    /// The built-in extra key of the Windows Explorer preset.
    pub fn windows_extra(mut self, key: &'static str) -> Self {
        self.windows_extra = Some(key);
        self
    }

    /// Let any other action bound to one of the default keys have it.
    pub fn gives_way(mut self) -> Self {
        self.gives_way = true;
        self
    }

    /// The preset's built-in extra key.
    pub fn extra(&self, preset: Preset) -> Option<&'static str> {
        match preset {
            Preset::Macos => self.mac_extra,
            Preset::WindowsExplorer => self.windows_extra,
        }
    }

    /// The preset's default keystrokes.
    pub fn defaults(&self, preset: Preset) -> &'static [&'static str] {
        match preset {
            Preset::Macos => self.mac,
            Preset::WindowsExplorer => self.windows.unwrap_or(self.mac),
        }
    }
}
