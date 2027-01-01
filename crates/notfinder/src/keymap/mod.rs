//! Keybindings: the registry of rebindable actions, presets, user overrides,
//! conflict detection and GPUI key binding registration
//! (docs/specs/35-keybindings.md).
//!
//! * New rebindable action: declare it in `actions/<area>.rs` and add a
//!   [`KeyAction`] line to that file's `key_actions()`.
//! * New fixed key: one line in [`fixed::fixed_bindings`].
//! * Changing bindings at runtime: [`set_preset`], [`set_override`],
//!   [`reset_overrides`]; all persist and re-register immediately.

pub mod conflicts;
pub mod fixed;
pub mod keystroke;
pub mod registry;
pub mod store;
pub mod typed;

use std::collections::BTreeMap;
use std::rc::Rc;

use gpui::{App, DummyKeyboardMapper, Global, KeyBinding, KeyBindingContextPredicate};
use nf_i18n::{tf, tr};

pub use registry::{Category, KeyAction, Preset};
use store::KeymapFile;

pub struct KeymapGlobal {
    pub file: KeymapFile,
    pub registry: Vec<KeyAction>,
    return_opens_items: bool,
}

impl Global for KeymapGlobal {}

/// The keystrokes currently bound to `action` (canonical form).
pub fn effective(action: &KeyAction, file: &KeymapFile) -> Vec<String> {
    match file.overrides.get(action.id) {
        Some(Some(key)) => keystroke::normalize(key).into_iter().collect(),
        Some(None) => Vec::new(),
        None => action
            .defaults(file.preset)
            .iter()
            .filter_map(|k| keystroke::normalize(k))
            .collect(),
    }
}

/// Whether another action in the same context is bound to `key`.
fn taken(key: &str, action: &KeyAction, registry: &[KeyAction], file: &KeymapFile) -> bool {
    registry.iter().any(|other| {
        other.id != action.id
            && other.context == action.context
            && effective(other, file).iter().any(|k| k == key)
    })
}

/// The action's extra key (canonical form) unless another action has it.
fn extra_key(action: &KeyAction, registry: &[KeyAction], file: &KeymapFile) -> Option<String> {
    keystroke::normalize(action.extra(file.preset)?)
        .filter(|key| !effective(action, file).contains(key))
        .filter(|key| !taken(key, action, registry, file))
}

/// The keystrokes bound to `action` without the defaults that gave way to
/// another action (spec 35 §4).
fn own_keys(action: &KeyAction, registry: &[KeyAction], file: &KeymapFile) -> Vec<String> {
    let mut keys = effective(action, file);
    if action.gives_way && !file.overrides.contains_key(action.id) {
        keys.retain(|key| !taken(key, action, registry, file));
    }
    keys
}

/// The keystrokes that really run `action`: its own ones, then its extra
/// key. This is what the shortcut reference and texts show.
pub fn active(action: &KeyAction, registry: &[KeyAction], file: &KeymapFile) -> Vec<String> {
    let mut keys = own_keys(action, registry, file);
    keys.extend(extra_key(action, registry, file));
    keys
}

/// The small text under an action's label on the Keybinds page.
pub fn hint(action: &KeyAction, registry: &[KeyAction], file: &KeymapFile) -> Option<String> {
    extra_key(action, registry, file)
        .map(|key| tf!("Also {key}", key = keystroke::display(&key)))
        .or(action.hint.map(|hint| tr(hint).to_string()))
}

/// Conflicts for the current bindings (spec 35 §7).
#[allow(dead_code)] // shown by Settings › Keybinds
pub fn current_conflicts(cx: &App) -> BTreeMap<String, Vec<conflicts::ConflictWith>> {
    let global = cx.global::<KeymapGlobal>();
    find_conflicts(&global.registry, &global.file)
}

fn find_conflicts(
    registry: &[KeyAction],
    file: &KeymapFile,
) -> BTreeMap<String, Vec<conflicts::ConflictWith>> {
    let bound: Vec<_> = registry
        .iter()
        .map(|a| conflicts::Bound {
            id: a.id,
            label: tr(a.label),
            context: a.context,
            keystrokes: effective(a, file),
            from_preset: a
                .defaults(file.preset)
                .iter()
                .filter_map(|k| keystroke::normalize(k))
                .collect(),
        })
        .collect();
    // Extra keys count as fixed ones, until the user gives their action a
    // shortcut of its own (or none): then something else may go there.
    let extras: Vec<_> = registry
        .iter()
        .filter(|a| !file.overrides.contains_key(a.id))
        .filter_map(|a| {
            let key = keystroke::normalize(a.extra(file.preset)?)?;
            let description = format!("{} ({})", keystroke::display(&key), tr(a.label));
            Some((key, description))
        })
        .collect();
    let extras = extras.iter().map(|(k, d)| (k.as_str(), d.as_str()));
    let built_in = conflicts::FIXED_BROWSER_KEYS;
    let fixed: Vec<_> = extras
        .chain(built_in.iter().map(|(k, d)| (*k, tr(d))))
        .collect();
    conflicts::find_conflicts(&bound, &fixed)
}

pub fn init(cx: &mut App) {
    let file = KeymapFile::load();
    let registry = crate::actions::registry();
    let return_opens_items = crate::prefs::prefs(cx).explorer.return_opens_items;
    cx.set_global(KeymapGlobal {
        file,
        registry,
        return_opens_items,
    });
    apply(cx);

    // "Return opens items" changes what the fixed ↩ key does.
    cx.observe_global::<crate::prefs::PrefsGlobal>(|cx| {
        let now = crate::prefs::prefs(cx).explorer.return_opens_items;
        if now != cx.global::<KeymapGlobal>().return_opens_items {
            cx.global_mut::<KeymapGlobal>().return_opens_items = now;
            apply(cx);
        }
    })
    .detach();
}

/// Whether ↩ opens the selection (instead of renaming it): the "Return
/// opens items" preference, which the Windows Explorer preset always turns
/// on (docs/specs/00-decisions.md #13).
pub fn return_opens_items(cx: &App) -> bool {
    crate::prefs::prefs(cx).explorer.return_opens_items
        || cx
            .try_global::<KeymapGlobal>()
            .is_some_and(|g| g.file.preset == Preset::WindowsExplorer)
}

/// Re-register every key binding and refresh the menu bar's shortcuts.
pub fn apply(cx: &mut App) {
    let return_opens = return_opens_items(cx);
    let global = cx.global::<KeymapGlobal>();
    let bindings = bindings(&global.registry, &global.file, return_opens);
    cx.clear_key_bindings();
    cx.bind_keys(bindings);
    crate::app::menus::install(cx);
}

/// Every key binding, in the order GPUI needs: later ones win.
fn bindings(registry: &[KeyAction], file: &KeymapFile, return_opens: bool) -> Vec<KeyBinding> {
    let mut bindings = Vec::new();

    for fixed in fixed::fixed_bindings(return_opens) {
        let predicate = fixed.context.and_then(parse_predicate);
        match KeyBinding::load(
            fixed.keystroke,
            fixed.action,
            predicate,
            false,
            None,
            &DummyKeyboardMapper,
        ) {
            Ok(binding) => bindings.push(binding),
            Err(e) => log::error!("bad fixed key {:?}: {e}", fixed.keystroke),
        }
    }

    // Later bindings win in GPUI. Register in reverse canonical order so the
    // first action in canonical order wins a shared keystroke (spec 35 §6).
    for action in registry.iter().rev() {
        // The menu bar shows the binding registered first: the last default
        // (or the user's own key), and the extra key only without one.
        let mut keys = own_keys(action, registry, file);
        keys.reverse();
        keys.extend(extra_key(action, registry, file));
        let own = action.context.predicate();
        let instead = action
            .instead_in
            .map(|(context, build)| (format!("{context} && {own}"), build));
        let uses = std::iter::once(own)
            .chain(action.also_in)
            .map(|context| (context.to_string(), action.build))
            .chain(instead);
        for (predicate, build) in uses {
            let predicate = parse_predicate(&predicate);
            for key in &keys {
                match KeyBinding::load(
                    key,
                    build(),
                    predicate.clone(),
                    false,
                    None,
                    &DummyKeyboardMapper,
                ) {
                    Ok(binding) => bindings.push(binding),
                    Err(e) => log::warn!("ignoring binding {key:?} for {}: {e}", action.id),
                }
            }
        }
    }
    bindings
}

fn parse_predicate(source: &str) -> Option<Rc<KeyBindingContextPredicate>> {
    match KeyBindingContextPredicate::parse(source) {
        Ok(p) => Some(Rc::new(p)),
        Err(e) => {
            log::error!("bad key context {source:?}: {e}");
            None
        }
    }
}

fn update_file(cx: &mut App, change: impl FnOnce(&mut KeymapFile)) {
    change(&mut cx.global_mut::<KeymapGlobal>().file);
    cx.global::<KeymapGlobal>().file.save(cx);
    apply(cx);
}

/// Switch preset; the user's overrides are kept.
#[allow(dead_code)] // Settings › Keybinds
pub fn set_preset(preset: Preset, cx: &mut App) {
    update_file(cx, |f| f.preset = preset);
}

/// [`set_preset`] without saving, to try one out: [`save`] keeps it.
pub fn set_preset_unsaved(preset: Preset, cx: &mut App) {
    if preset != self::preset(cx) {
        cx.global_mut::<KeymapGlobal>().file.preset = preset;
        apply(cx);
    }
}

/// The preset in use.
pub fn preset(cx: &App) -> Preset {
    cx.global::<KeymapGlobal>().file.preset
}

/// Save `keymap.json` in the background.
pub fn save(cx: &App) {
    cx.global::<KeymapGlobal>().file.save(cx);
}

/// Bind `id` to `keystroke`, or unbind it with `None`.
#[allow(dead_code)] // Settings › Keybinds
pub fn set_override(id: &str, keystroke: Option<String>, cx: &mut App) {
    update_file(cx, |f| {
        f.overrides.insert(
            id.to_string(),
            keystroke.and_then(|k| keystroke::normalize(&k)),
        );
    });
}

/// Remove all overrides: every action returns to the preset's default.
#[allow(dead_code)] // Settings › Keybinds
pub fn reset_overrides(cx: &mut App) {
    update_file(cx, |f| f.overrides.clear());
}

/// The primary binding of an action for display, e.g. "⌘T".
#[allow(dead_code)] // tooltips and the shortcut reference
pub fn display_binding(id: &str, cx: &App) -> Option<String> {
    let global = cx.try_global::<KeymapGlobal>()?;
    let action = global.registry.iter().find(|a| a.id == id)?;
    active(action, &global.registry, &global.file)
        .first()
        .map(|k| keystroke::display(k))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn ids_are_unique_and_dotted() {
        let registry = crate::actions::registry();
        let mut seen = HashSet::new();
        for action in &registry {
            assert!(seen.insert(action.id), "duplicate id {}", action.id);
            assert!(action.id.contains('.'), "id {} should be dotted", action.id);
        }
    }

    #[test]
    fn every_default_keystroke_is_valid() {
        for action in crate::actions::registry() {
            for preset in Preset::ALL {
                for key in action.defaults(preset) {
                    assert!(
                        keystroke::normalize(key).is_some(),
                        "{} has invalid key {key:?}",
                        action.id
                    );
                    assert!(
                        gpui::Keystroke::parse(key).is_ok(),
                        "{} has unparsable key {key:?}",
                        action.id
                    );
                }
            }
        }
    }

    #[test]
    fn presets_are_conflict_free() {
        let registry = crate::actions::registry();
        for preset in Preset::ALL {
            let file = KeymapFile {
                preset,
                ..Default::default()
            };
            let conflicts = find_conflicts(&registry, &file);
            assert!(
                conflicts.is_empty(),
                "{preset:?} preset has conflicts: {conflicts:?}"
            );
        }
    }

    const CLOSE_OTHERS: &str = "tab::CloseOtherTabs";
    const CLOSE_ALL: &str = "window::CloseAll";

    /// Finder's keys (issue #99): ⌥⌘W closes the other tabs, or all windows
    /// when there are no other tabs; ⌥⇧⌘W always closes all windows.
    #[test]
    fn option_closes_the_others_or_everything() {
        use crate::actions::tabs::{CloseAll, CloseOtherTabs, ONLY_TAB};
        for preset in Preset::ALL {
            let file = keymap_with(preset, &[]);
            let run = |window, key| pressed_in(&[window, "Listing"], key, &file);
            assert_eq!(run("Workspace", "alt-cmd-w"), [CLOSE_OTHERS]);
            assert_eq!(run("Workspace", "alt-shift-cmd-w"), [CLOSE_ALL]);
            // Nothing handles Close Other Tabs there, so the next one runs.
            let only_tab = format!("Workspace {ONLY_TAB}");
            assert_eq!(run(&only_tab, "alt-cmd-w"), [CLOSE_OTHERS, CLOSE_ALL]);
            assert_eq!(run(&only_tab, "alt-shift-cmd-w"), [CLOSE_ALL]);
            // The plain ones stay as they are.
            assert_eq!(run(&only_tab, "cmd-w"), ["tab::CloseTab"]);
            assert_eq!(run(&only_tab, "shift-cmd-w"), ["window::CloseWindow"]);
            // A text field keeps its keys.
            let typing = [only_tab.as_str(), "TextInput"];
            assert!(pressed_in(&typing, "alt-cmd-w", &file).is_empty());

            assert_eq!(in_menu(CloseOtherTabs, &file).as_deref(), Some("⌘⌥W"));
            assert_eq!(in_menu(CloseAll, &file).as_deref(), Some("⌘⌥⇧W"));
        }
    }

    #[test]
    fn the_option_shortcuts_can_be_changed() {
        use crate::actions::tabs::ONLY_TAB;
        let only_tab = format!("Workspace {ONLY_TAB}");
        let run = |key, file| pressed_in(&[&only_tab, "Listing"], key, file);
        let file = keymap_with(Preset::Macos, &[("tab.close_others", "ctrl-alt-w")]);
        assert!(run("alt-cmd-w", &file).is_empty());
        assert_eq!(run("ctrl-alt-w", &file), [CLOSE_OTHERS, CLOSE_ALL]);
        let file = keymap_with(
            Preset::Macos,
            &[("tab.close_others", ""), ("window.close_all", "")],
        );
        assert!(run("alt-cmd-w", &file).is_empty());
        assert!(run("alt-shift-cmd-w", &file).is_empty());
    }

    #[test]
    fn overrides_replace_and_unbind() {
        let registry = crate::actions::registry();
        let new_tab = registry.iter().find(|a| a.id == "tab.new").unwrap();
        let mut file = KeymapFile::default();
        assert_eq!(effective(new_tab, &file), vec!["cmd-t"]);
        file.overrides
            .insert("tab.new".into(), Some("cmd-shift-t".into()));
        assert_eq!(effective(new_tab, &file), vec!["cmd-shift-t"]);
        file.overrides.insert("tab.new".into(), None);
        assert!(effective(new_tab, &file).is_empty());
    }

    /// Finder's own shortcuts for its View menu (issue #72).
    #[test]
    fn macos_preset_matches_finders_view_menu() {
        let registry = crate::actions::registry();
        let file = KeymapFile::default();
        let get = |id: &str| effective(registry.iter().find(|a| a.id == id).unwrap(), &file);
        assert_eq!(get("view.icons"), vec!["cmd-1"]);
        assert_eq!(get("view.list"), vec!["cmd-2"]);
        assert_eq!(get("view.columns"), vec!["cmd-3"]);
        assert_eq!(get("view.gallery"), vec!["cmd-4"]);
        assert_eq!(get("view.sidebar"), vec!["cmd-ctrl-s"]);
    }

    /// Finder's own shortcut for Open (issue #148), and ⌘↓, which Finder
    /// knows as well.
    #[test]
    fn command_o_opens_as_in_finder() {
        use crate::actions::navigation::Open;
        const OPEN: &str = "nav::Open";
        for preset in Preset::ALL {
            let file = keymap_with(preset, &[]);
            assert_eq!(pressed("cmd-o", &file), Some(OPEN), "{preset:?}");
            assert_eq!(pressed("cmd-down", &file), Some(OPEN), "{preset:?}");
            // ⇧⌘O stays Documents, as in Finder.
            assert_eq!(pressed("shift-cmd-o", &file), Some("nav::GoDocuments"));
        }
        let file = keymap_with(Preset::Macos, &[]);
        assert_eq!(in_menu(Open, &file).as_deref(), Some("⌘O"));
        let open = (
            vec!["cmd-o".into(), "cmd-down".into()],
            Some("Also ⌘↓".into()),
        );
        assert_eq!(shown("nav.open", &file), open);
    }

    /// ⌘O was free until now: whoever put something else there keeps it.
    #[test]
    fn command_o_gives_way_to_what_the_user_put_there() {
        for preset in Preset::ALL {
            let file = keymap_with(preset, &[("file.reveal", "cmd-o")]);
            assert_eq!(pressed("cmd-o", &file), Some("file::RevealInFinder"));
            assert_eq!(pressed("cmd-down", &file), Some("nav::Open"));
        }
        // An own shortcut for Open replaces ⌘O, and ⌘↓ stays.
        let file = keymap_with(Preset::Macos, &[("nav.open", "ctrl-o")]);
        assert_eq!(pressed("ctrl-o", &file), Some("nav::Open"));
        assert_eq!(pressed("cmd-down", &file), Some("nav::Open"));
        assert_eq!(pressed("cmd-o", &file), None);
    }

    #[test]
    fn windows_preset_keys() {
        let registry = crate::actions::registry();
        let file = KeymapFile {
            preset: Preset::WindowsExplorer,
            ..Default::default()
        };
        let get = |id: &str| effective(registry.iter().find(|a| a.id == id).unwrap(), &file);
        assert_eq!(get("nav.open")[0], "enter");
        assert_eq!(get("nav.back"), vec!["backspace", "alt-left"]);
        assert_eq!(get("nav.parent"), vec!["alt-up"]);
        assert_eq!(get("nav.refresh"), vec!["f5"]);
        assert_eq!(get("tab.new"), vec!["cmd-t"]);
    }

    /// A keymap.json with these overrides ("" is unbound).
    fn keymap_with(preset: Preset, overrides: &[(&str, &str)]) -> KeymapFile {
        let overrides = overrides.iter().map(|(id, key)| {
            let key = (!key.is_empty()).then(|| key.to_string());
            (id.to_string(), key)
        });
        KeymapFile {
            preset,
            overrides: overrides.collect(),
        }
    }

    /// The action GPUI runs for `key` in the focused file list.
    fn pressed(key: &str, file: &KeymapFile) -> Option<&'static str> {
        pressed_in(&["Workspace", "Listing"], key, file)
            .first()
            .copied()
    }

    /// The actions GPUI tries for `key` in these key contexts, outermost
    /// first: the next one if nothing handles the one before.
    fn pressed_in(contexts: &[&str], key: &str, file: &KeymapFile) -> Vec<&'static str> {
        let keymap = gpui::Keymap::new(bindings(&crate::actions::registry(), file, false));
        let parse = |context: &&str| gpui::KeyContext::parse(context).unwrap();
        let contexts: Vec<_> = contexts.iter().map(parse).collect();
        let key = gpui::Keystroke::parse(key).unwrap();
        let (found, _) = keymap.bindings_for_input(&[key], &contexts);
        found.iter().map(|b| b.action().name()).collect()
    }

    /// The key the menu bar shows for `action`: GPUI takes the first one
    /// for a window in general.
    fn in_menu(action: impl gpui::Action, file: &KeymapFile) -> Option<String> {
        let keymap = gpui::Keymap::new(bindings(&crate::actions::registry(), file, false));
        let window = [gpui::KeyContext::parse("Workspace Pane Editor").unwrap()];
        let applies = |b: &&KeyBinding| {
            b.predicate()
                .is_none_or(|context| context.depth_of(&window).is_some())
        };
        let shown = keymap
            .bindings_for_action(&action)
            .find(applies)
            .or_else(|| keymap.bindings_for_action(&action).next())?;
        Some(keystroke::display(&shown.keystrokes()[0].unparse()))
    }

    /// The keys that run `id` and the hint under its label.
    fn shown(id: &str, file: &KeymapFile) -> (Vec<String>, Option<String>) {
        let registry = crate::actions::registry();
        let action = registry.iter().find(|a| a.id == id).unwrap();
        let hint = hint(action, &registry, file);
        (active(action, &registry, file), hint)
    }

    const PREVIEW: &str = "preview::TogglePreview";
    const QUICK_LOOK: &str = "preview::QuickLook";

    /// The labels and keys Settings names as conflicts of `id`.
    fn conflicts_of(id: &str, file: &KeymapFile) -> Vec<String> {
        let found = find_conflicts(&crate::actions::registry(), file).remove(id);
        let text = |c| match c {
            conflicts::ConflictWith::Action { label, .. } => label,
            conflicts::ConflictWith::Fixed { description, .. } => description,
        };
        found.unwrap_or_default().into_iter().map(text).collect()
    }

    #[test]
    fn macos_preset_has_finders_quick_look_and_preview_keys() {
        use crate::actions::preview::{QuickLook, TogglePreview};
        let file = keymap_with(Preset::Macos, &[]);
        assert_eq!(pressed("space", &file), Some(QUICK_LOOK));
        assert_eq!(pressed("cmd-y", &file), Some(QUICK_LOOK));
        assert_eq!(pressed("cmd-shift-p", &file), Some(PREVIEW));
        assert_eq!(pressed("shift-space", &file), Some(PREVIEW));
        // The menu bar shows the same ones as Finder's.
        assert_eq!(in_menu(QuickLook, &file).as_deref(), Some("⌘Y"));
        assert_eq!(in_menu(TogglePreview, &file).as_deref(), Some("⌘⇧P"));
        let keys = vec!["cmd-y".into(), "space".into()];
        let quick_look = (keys, Some("Also Space".into()));
        assert_eq!(shown("preview.quicklook", &file), quick_look);
        let keys = vec!["cmd-shift-p".into(), "shift-space".into()];
        let preview = (keys, Some("Also ⇧Space".into()));
        assert_eq!(shown("preview.toggle", &file), preview);
    }

    #[test]
    fn windows_preset_keeps_space_for_the_preview() {
        use crate::actions::preview::{QuickLook, TogglePreview};
        let file = keymap_with(Preset::WindowsExplorer, &[]);
        assert_eq!(pressed("space", &file), Some(PREVIEW));
        assert_eq!(pressed("cmd-shift-p", &file), None);
        assert_eq!(pressed("shift-space", &file), Some(QUICK_LOOK));
        assert_eq!(pressed("cmd-y", &file), Some(QUICK_LOOK));
        assert_eq!(in_menu(TogglePreview, &file).as_deref(), Some("Space"));
        assert_eq!(in_menu(QuickLook, &file).as_deref(), Some("⌘Y"));
        assert_eq!(shown("preview.toggle", &file), (vec!["space".into()], None));
        let keys = vec!["cmd-y".into(), "shift-space".into()];
        let quick_look = (keys, Some("Also ⇧Space".into()));
        assert_eq!(shown("preview.quicklook", &file), quick_look);
    }

    /// Whoever moved Quick Look to Space before it was the default there
    /// (its key was the only one of the two that could be changed).
    #[test]
    fn an_older_keymap_with_quick_look_on_space_has_no_conflict() {
        use crate::actions::preview::QuickLook;
        let file = keymap_with(Preset::Macos, &[("preview.quicklook", "space")]);
        assert!(find_conflicts(&crate::actions::registry(), &file).is_empty());
        assert_eq!(pressed("space", &file), Some(QUICK_LOOK));
        assert_eq!(pressed("shift-space", &file), Some(PREVIEW));
        assert_eq!(pressed("cmd-shift-p", &file), Some(PREVIEW));
        assert_eq!(pressed("cmd-y", &file), None);
        assert_eq!(in_menu(QuickLook, &file).as_deref(), Some("Space"));
        let quick_look = (vec!["space".into()], None);
        assert_eq!(shown("preview.quicklook", &file), quick_look);
    }

    #[test]
    fn swapping_space_and_shift_space_is_no_conflict() {
        use crate::actions::preview::{QuickLook, TogglePreview};
        let finder = [
            ("preview.quicklook", "space"),
            ("preview.toggle", "shift-space"),
        ];
        let before = [
            ("preview.quicklook", "shift-space"),
            ("preview.toggle", "space"),
        ];
        for preset in Preset::ALL {
            let file = keymap_with(preset, &finder);
            assert!(find_conflicts(&crate::actions::registry(), &file).is_empty());
            assert_eq!(pressed("space", &file), Some(QUICK_LOOK));
            assert_eq!(pressed("shift-space", &file), Some(PREVIEW));
            assert_eq!(in_menu(QuickLook, &file).as_deref(), Some("Space"));
            assert_eq!(in_menu(TogglePreview, &file).as_deref(), Some("⇧Space"));

            let file = keymap_with(preset, &before);
            assert!(find_conflicts(&crate::actions::registry(), &file).is_empty());
            assert_eq!(pressed("space", &file), Some(PREVIEW));
            assert_eq!(pressed("shift-space", &file), Some(QUICK_LOOK));
            for own in ["cmd-y", "cmd-shift-p"] {
                assert_eq!(pressed(own, &file), None);
            }
        }
    }

    #[test]
    fn half_a_swap_says_which_key_was_taken() {
        let half = |preset, id, key| keymap_with(preset, &[(id, key)]);

        let file = half(Preset::Macos, "preview.toggle", "space");
        assert_eq!(pressed("space", &file), Some(PREVIEW));
        assert_eq!(pressed("shift-space", &file), Some(PREVIEW));
        assert_eq!(pressed("cmd-y", &file), Some(QUICK_LOOK));
        assert_eq!(
            conflicts_of("preview.toggle", &file),
            ["Space (Quick Look)"]
        );
        // Space is no longer promised for Quick Look.
        let quick_look = (vec!["cmd-y".into()], None);
        assert_eq!(shown("preview.quicklook", &file), quick_look);

        let file = half(Preset::Macos, "preview.quicklook", "shift-space");
        assert_eq!(pressed("space", &file), Some(QUICK_LOOK));
        assert_eq!(pressed("shift-space", &file), Some(QUICK_LOOK));
        assert_eq!(pressed("cmd-shift-p", &file), Some(PREVIEW));
        assert_eq!(
            conflicts_of("preview.quicklook", &file),
            ["⇧Space (Show / hide preview)"]
        );

        // Both are bound to Space in the Windows Explorer preset, so both
        // rows say so; the preview has no key until it gets another one.
        let file = half(Preset::WindowsExplorer, "preview.quicklook", "space");
        assert_eq!(pressed("space", &file), Some(QUICK_LOOK));
        assert_eq!(shown("preview.toggle", &file), (vec![], None));
        assert_eq!(conflicts_of("preview.toggle", &file), ["Quick Look"]);
        assert_eq!(
            conflicts_of("preview.quicklook", &file),
            ["Show / hide preview"]
        );
        let file = half(Preset::WindowsExplorer, "preview.toggle", "shift-space");
        assert_eq!(pressed("space", &file), None);
        assert_eq!(pressed("cmd-y", &file), Some(QUICK_LOOK));
        assert_eq!(
            conflicts_of("preview.toggle", &file),
            ["⇧Space (Quick Look)"]
        );
    }

    #[test]
    fn keys_and_notes_are_translated() {
        nf_i18n::with_language(nf_i18n::Language::GERMAN, || {
            let file = keymap_with(Preset::Macos, &[("preview.toggle", "space")]);
            assert_eq!(
                shown("preview.toggle", &file).1.as_deref(),
                Some("Auch ⇧Leertaste")
            );
            assert_eq!(
                conflicts_of("preview.toggle", &file),
                ["Leertaste (Quick Look)"]
            );
        });
    }

    #[test]
    fn extra_keys_stay_when_the_shortcut_changes() {
        for own in ["ctrl-alt-y", ""] {
            let file = keymap_with(
                Preset::Macos,
                &[("preview.quicklook", own), ("preview.toggle", own)],
            );
            assert_eq!(pressed("space", &file), Some(QUICK_LOOK));
            assert_eq!(pressed("shift-space", &file), Some(PREVIEW));
            assert_eq!(pressed("cmd-y", &file), None);
            assert_eq!(pressed("cmd-shift-p", &file), None);

            let file = keymap_with(Preset::WindowsExplorer, &[("preview.quicklook", own)]);
            assert_eq!(pressed("space", &file), Some(PREVIEW));
            assert_eq!(pressed("shift-space", &file), Some(QUICK_LOOK));
            assert!(find_conflicts(&crate::actions::registry(), &file).is_empty());
        }
    }

    /// Whatever the user put on one of these keys runs, as it did before
    /// they were defaults, and is reported as a conflict.
    #[test]
    fn default_preview_keys_give_way_to_every_action_and_warn() {
        for action in crate::actions::registry() {
            let own = ["preview.toggle", "preview.quicklook"].contains(&action.id);
            if own || action.context != registry::KeyContext::Browser {
                continue;
            }
            let expected = Some((action.build)().name());
            for preset in Preset::ALL {
                for key in ["space", "shift-space"] {
                    let file = keymap_with(preset, &[(action.id, key)]);
                    assert_eq!(pressed(key, &file), expected);
                    let conflicts = conflicts_of(action.id, &file);
                    assert_eq!(conflicts.len(), 1, "{} on {key}", action.id);
                }
            }
            let file = keymap_with(Preset::Macos, &[(action.id, "cmd-shift-p")]);
            assert_eq!(pressed("cmd-shift-p", &file), expected);
            assert_eq!(conflicts_of(action.id, &file), ["Show / hide preview"]);
            assert_eq!(shown("preview.toggle", &file).0, ["shift-space"]);
        }
    }

    #[test]
    fn a_double_binding_still_conflicts_after_a_swap() {
        let swapped = [
            ("preview.quicklook", "space"),
            ("preview.toggle", "shift-space"),
            ("file.info", "shift-space"),
        ];
        for preset in Preset::ALL {
            let file = keymap_with(preset, &swapped);
            let conflicts = find_conflicts(&crate::actions::registry(), &file);
            let ids: Vec<_> = conflicts.keys().map(String::as_str).collect();
            assert_eq!(ids, ["file.info", "preview.toggle"]);
        }
    }
}
