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

use std::collections::BTreeMap;
use std::rc::Rc;

use gpui::{App, DummyKeyboardMapper, Global, KeyBinding, KeyBindingContextPredicate};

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
    keystroke::normalize(action.extra?)
        .filter(|key| !effective(action, file).contains(key))
        .filter(|key| !taken(key, action, registry, file))
}

/// The keystrokes that really run `action`: those bound to it and its extra
/// key, without the ones that gave way to another action (spec 35 §4). Its
/// own shortcut comes first. This is what menus and texts show.
pub fn active(action: &KeyAction, registry: &[KeyAction], file: &KeymapFile) -> Vec<String> {
    let mut keys = effective(action, file);
    if action.gives_way && !file.overrides.contains_key(action.id) {
        keys.retain(|key| !taken(key, action, registry, file));
    }
    keys.extend(extra_key(action, registry, file));
    keys
}

/// The small text under an action's label on the Keybinds page.
pub fn hint(action: &KeyAction, registry: &[KeyAction], file: &KeymapFile) -> Option<String> {
    extra_key(action, registry, file)
        .map(|key| format!("Also {}", keystroke::display(&key)))
        .or(action.hint.map(str::to_string))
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
            label: a.label,
            context: a.context,
            keystrokes: effective(a, file),
            from_preset: a
                .defaults(file.preset)
                .iter()
                .filter_map(|k| keystroke::normalize(k))
                .collect(),
        })
        .collect();
    // Whoever gave an action a shortcut of their own (or none) may put
    // something else on its extra key.
    let released = |key: &str| {
        registry
            .iter()
            .any(|a| a.extra == Some(key) && file.overrides.contains_key(a.id))
    };
    let fixed: Vec<_> = conflicts::FIXED_BROWSER_KEYS
        .iter()
        .copied()
        .filter(|(key, _)| !released(key))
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
        let mut keys = active(action, registry, file);
        // The menu bar shows the binding registered first: the user's own
        // key if there is one, else the last default.
        if !file.overrides.contains_key(action.id) {
            keys.reverse();
        }
        let predicates = std::iter::once(action.context.predicate()).chain(action.also_in);
        for predicate in predicates.map(parse_predicate) {
            for key in &keys {
                match KeyBinding::load(
                    key,
                    (action.build)(),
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

    /// A keymap.json with these overrides ("" is unbound).
    fn keymap_with(overrides: &[(&str, &str)]) -> KeymapFile {
        let overrides = overrides.iter().map(|(id, key)| {
            let key = (!key.is_empty()).then(|| key.to_string());
            (id.to_string(), key)
        });
        KeymapFile {
            overrides: overrides.collect(),
            ..Default::default()
        }
    }

    /// The action GPUI runs for `key` in the focused file list.
    fn pressed(key: &str, file: &KeymapFile) -> Option<&'static str> {
        let keymap = gpui::Keymap::new(bindings(&crate::actions::registry(), file, false));
        let context = ["Workspace", "Listing"].map(|c| gpui::KeyContext::parse(c).unwrap());
        let key = gpui::Keystroke::parse(key).unwrap();
        let (found, _) = keymap.bindings_for_input(&[key], &context);
        found.first().map(|b| b.action().name())
    }

    /// The key the menu bar shows for `action`: GPUI takes the first one.
    fn in_menu(action: impl gpui::Action, file: &KeymapFile) -> Option<String> {
        let keymap = gpui::Keymap::new(bindings(&crate::actions::registry(), file, false));
        let first = keymap.bindings_for_action(&action).next()?;
        Some(keystroke::display(&first.keystrokes()[0].unparse()))
    }

    /// What Settings says about `id`: keys that work, hint, and conflicts.
    fn shown(id: &str, file: &KeymapFile) -> (Vec<String>, Option<String>, usize) {
        let registry = crate::actions::registry();
        let action = registry.iter().find(|a| a.id == id).unwrap();
        let conflicts = find_conflicts(&registry, file);
        (
            active(action, &registry, file),
            hint(action, &registry, file),
            conflicts.get(id).map_or(0, Vec::len),
        )
    }

    const PREVIEW: &str = "preview::TogglePreview";
    const QUICK_LOOK: &str = "preview::QuickLook";

    #[test]
    fn preview_and_quick_look_defaults() {
        use crate::actions::preview::{QuickLook, TogglePreview};
        for preset in Preset::ALL {
            let file = KeymapFile {
                preset,
                ..Default::default()
            };
            assert_eq!(pressed("space", &file), Some(PREVIEW));
            assert_eq!(pressed("shift-space", &file), Some(QUICK_LOOK));
            assert_eq!(pressed("cmd-y", &file), Some(QUICK_LOOK));
            assert_eq!(in_menu(TogglePreview, &file).as_deref(), Some("Space"));
            assert_eq!(in_menu(QuickLook, &file).as_deref(), Some("⇧Space"));
            assert_eq!(
                shown("preview.toggle", &file),
                (vec!["space".into()], None, 0)
            );
            let keys = vec!["cmd-y".into(), "shift-space".into()];
            assert_eq!(
                shown("preview.quicklook", &file),
                (keys, Some("Also ⇧Space".into()), 0)
            );
        }
    }

    #[test]
    fn swapping_preview_and_quick_look_is_no_conflict() {
        use crate::actions::preview::{QuickLook, TogglePreview};
        for preset in Preset::ALL {
            let mut file = keymap_with(&[
                ("preview.quicklook", "space"),
                ("preview.toggle", "shift-space"),
            ]);
            file.preset = preset;
            assert!(find_conflicts(&crate::actions::registry(), &file).is_empty());
            assert_eq!(pressed("space", &file), Some(QUICK_LOOK));
            assert_eq!(pressed("shift-space", &file), Some(PREVIEW));
            assert_eq!(pressed("cmd-y", &file), None);
            assert_eq!(in_menu(QuickLook, &file).as_deref(), Some("Space"));
            assert_eq!(in_menu(TogglePreview, &file).as_deref(), Some("⇧Space"));
            assert_eq!(
                shown("preview.quicklook", &file),
                (vec!["space".into()], None, 0)
            );
        }
    }

    /// The first half of the swap, and every keymap.json from before the
    /// preview's key could be changed: Quick Look has Space, as it had then.
    #[test]
    fn only_quick_look_moved_to_space() {
        use crate::actions::preview::{QuickLook, TogglePreview};
        let file = keymap_with(&[("preview.quicklook", "space")]);
        assert_eq!(pressed("space", &file), Some(QUICK_LOOK));
        assert_eq!(pressed("shift-space", &file), Some(QUICK_LOOK));
        assert_eq!(in_menu(QuickLook, &file).as_deref(), Some("Space"));
        assert_eq!(in_menu(TogglePreview, &file), None);
        // Both are on Space, so both rows say so; the preview has no key.
        assert_eq!(shown("preview.toggle", &file), (vec![], None, 1));
        assert_eq!(shown("preview.quicklook", &file).2, 1);
        // Clearing the preview's key settles it.
        let file = keymap_with(&[("preview.quicklook", "space"), ("preview.toggle", "")]);
        assert!(find_conflicts(&crate::actions::registry(), &file).is_empty());
    }

    #[test]
    fn only_the_preview_moved_to_shift_space() {
        let file = keymap_with(&[("preview.toggle", "shift-space")]);
        assert_eq!(pressed("shift-space", &file), Some(PREVIEW));
        assert_eq!(pressed("space", &file), None);
        assert_eq!(pressed("cmd-y", &file), Some(QUICK_LOOK));
        // It took Quick Look's extra key, which is no longer promised there.
        assert_eq!(shown("preview.toggle", &file).2, 1);
        assert_eq!(
            shown("preview.quicklook", &file),
            (vec!["cmd-y".into()], None, 0)
        );
    }

    #[test]
    fn keys_elsewhere_leave_the_other_one_alone() {
        let file = keymap_with(&[("preview.toggle", "cmd-shift-p")]);
        assert_eq!(pressed("cmd-shift-p", &file), Some(PREVIEW));
        assert_eq!(pressed("space", &file), None);
        assert_eq!(pressed("shift-space", &file), Some(QUICK_LOOK));
        assert!(find_conflicts(&crate::actions::registry(), &file).is_empty());

        // ⇧Space stays with Quick Look whatever its own shortcut is.
        for own in ["cmd-shift-y", "shift-space", ""] {
            let file = keymap_with(&[("preview.quicklook", own)]);
            assert_eq!(pressed("space", &file), Some(PREVIEW));
            assert_eq!(pressed("shift-space", &file), Some(QUICK_LOOK));
            assert_eq!(pressed("cmd-y", &file), None);
            assert!(find_conflicts(&crate::actions::registry(), &file).is_empty());
        }
    }

    /// Any action put on Space or ⇧Space runs, as when these were fixed
    /// keys, and is reported as a conflict.
    #[test]
    fn space_keys_give_way_to_every_action_and_warn() {
        for action in crate::actions::registry() {
            let own = ["preview.toggle", "preview.quicklook"].contains(&action.id);
            if own || action.context != registry::KeyContext::Browser {
                continue;
            }
            for key in ["space", "shift-space"] {
                let file = keymap_with(&[(action.id, key)]);
                assert_eq!(pressed(key, &file), Some((action.build)().name()));
                assert_eq!(shown(action.id, &file).2, 1, "{} on {key}", action.id);
            }
        }
    }

    #[test]
    fn a_double_binding_still_conflicts_after_the_swap() {
        let file = keymap_with(&[
            ("preview.quicklook", "space"),
            ("preview.toggle", "shift-space"),
            ("file.info", "shift-space"),
        ]);
        let conflicts = find_conflicts(&crate::actions::registry(), &file);
        let ids: Vec<_> = conflicts.keys().map(String::as_str).collect();
        assert_eq!(ids, ["file.info", "preview.toggle"]);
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
}
