//! The shortcuts in the results of the settings search
//! (docs/specs/34-settings.md §3, "Search"): found by the name of their
//! command, its category or the keys, and changed right there with the rows
//! of the Keybinds page.

use gpui::{prelude::*, AnyElement, Context};
use nf_i18n::tr;

use super::keybinds::{self, Shortcuts};
use super::widgets::card;
use super::{Page, SettingsView};
use crate::keymap::store::KeymapFile;
use crate::keymap::typed::TypedKeys;
use crate::keymap::{self, keystroke, KeyAction};
use crate::theme::ActiveTheme;

/// The actions matching `query`: every word of it occurs (ignoring case) in
/// the label or the category, or it names their keys ("cmd shift n"). A whole
/// shortcut finds only what has these keys. Matches in the label come first;
/// otherwise the order of the registry holds.
///
/// `recorded` stays among them after its shortcut was changed: the row must
/// not vanish while somebody looks at it.
fn search<'a>(
    query: &str,
    registry: &'a [KeyAction],
    file: &KeymapFile,
    recorded: Option<&str>,
) -> Vec<&'a KeyAction> {
    let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
    if words.is_empty() {
        return Vec::new();
    }
    let typed = TypedKeys::parse(query);
    let by_words = !typed.as_ref().is_some_and(TypedKeys::is_whole_shortcut);
    // In the interface's language and in English, as for the settings.
    let has_words = |texts: &[&str]| {
        let text = texts.join(" ").to_lowercase();
        by_words && words.iter().all(|w| text.contains(w.as_str()))
    };
    let mut hits: Vec<(bool, &KeyAction)> = registry
        .iter()
        .filter_map(|action| {
            let label = [action.label, tr(action.label)];
            let category = [action.category.name(), action.category.label()];
            let in_label = has_words(&label);
            let found = in_label
                || has_words(&[label, category].concat())
                || recorded == Some(action.id)
                || typed
                    .as_ref()
                    .is_some_and(|typed| has_keys(action, typed, registry, file));
            found.then_some((in_label, action))
        })
        .collect();
    hits.sort_by_key(|(in_label, _)| !in_label);
    hits.into_iter().map(|(_, action)| action).collect()
}

/// Whether the typed keys are among those in the action's row: its shortcut,
/// its extra key, or a fixed key its hint names ("Also ⌫").
fn has_keys(
    action: &KeyAction,
    typed: &TypedKeys,
    registry: &[KeyAction],
    file: &KeymapFile,
) -> bool {
    let bound = keymap::effective(action, file);
    let active = keymap::active(action, registry, file);
    let hint = action.hint.unwrap_or_default();
    bound
        .iter()
        .chain(&active)
        .any(|key| typed.matches(&keystroke::display(key)))
        || hint
            .split([' ', '(', ')', ','])
            .any(|word| typed.matches(word))
}

/// The card with the shortcuts that match, if there are any.
pub fn render(view: &SettingsView, cx: &mut Context<SettingsView>) -> Option<AnyElement> {
    let theme = cx.theme().clone();
    let shortcuts = Shortcuts::new(view, cx);
    let hits = search(
        &view.query,
        &shortcuts.registry,
        &shortcuts.file,
        view.recorded,
    );
    if hits.is_empty() {
        return None;
    }
    let rows = hits
        .into_iter()
        .map(|action| {
            let place = format!("{} › {}", Page::Keybinds.title(), action.category.label());
            shortcuts.row(action, Some(place), cx)
        })
        .collect();
    let card = card(tr("Keybinds"), Some(keybinds::instructions()), rows, &theme);
    Some(card.into_any_element())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::keymap::Preset;

    fn labels_with(query: &str, file: &KeymapFile, recorded: Option<&str>) -> Vec<&'static str> {
        search(query, &crate::actions::registry(), file, recorded)
            .into_iter()
            .map(|action| action.label)
            .collect()
    }

    fn labels(query: &str) -> Vec<&'static str> {
        labels_with(query, &KeymapFile::default(), None)
    }

    const TERMINAL: [&str; 2] = ["Show / hide terminal bar", "Focus terminal bar"];

    #[test]
    fn finds_shortcuts_without_keys() {
        // As reported in #120.
        assert_eq!(labels("Terminal"), TERMINAL);
        assert_eq!(labels("BAR terminal"), TERMINAL);
        assert_eq!(labels("focus terminal"), ["Focus terminal bar"]);
    }

    #[test]
    fn finds_a_category_after_the_labels() {
        let found = labels("preview");
        assert_eq!(found[0], "Show / hide preview");
        let quick_look = found.iter().position(|l| *l == "Quick Look").unwrap();
        let scroll = found.iter().position(|l| *l == "Scroll preview down");
        assert!(quick_look > scroll.unwrap());
    }

    #[test]
    fn finds_nothing() {
        for query in ["", "  ", "zzz-not-a-command", "cmd ctrl alt shift f12"] {
            assert!(labels(query).is_empty(), "{query:?}");
        }
        // The name of the page would find all of them.
        assert!(labels("keybinds").is_empty());
    }

    #[test]
    fn finds_what_has_the_typed_keys() {
        assert_eq!(labels("cmd shift n"), ["New folder"]);
        assert_eq!(labels("⇧⌘N"), ["New folder"]);
        assert_eq!(labels("cmd n"), ["New window"]);
        // "Command palette" has both words, but isn't on ⌘N.
        assert_eq!(labels("command n"), ["New window"]);
        assert_eq!(labels("f1"), ["Keyboard shortcuts"]);
    }

    #[test]
    fn finds_extra_and_fixed_keys() {
        assert_eq!(labels("space"), ["Quick Look"]);
        assert_eq!(labels("shift space"), ["Show / hide preview"]);
        assert_eq!(labels("cmd shift ]"), ["Next tab"]);
        assert_eq!(labels("⌫"), ["Enclosing folder"]);
        let windows = KeymapFile {
            preset: Preset::WindowsExplorer,
            ..Default::default()
        };
        assert_eq!(
            labels_with("space", &windows, None),
            ["Show / hide preview"]
        );
    }

    #[test]
    fn modifiers_find_all_shortcuts_with_them() {
        let found = labels("cmd shift");
        assert!(found.contains(&"New folder"));
        assert!(!found.contains(&"New window"));
        // A word, too: the command comes before the shortcuts.
        let command = labels("command");
        assert_eq!(command[0], "Command palette");
        assert!(command.contains(&"New window"));
    }

    #[test]
    fn follows_the_users_shortcuts() {
        let mut file = KeymapFile::default();
        file.overrides
            .insert("terminal.toggle".into(), Some("cmd-alt-t".into()));
        file.overrides.insert("tab.new".into(), None);
        assert_eq!(
            labels_with("cmd opt t", &file, None),
            ["Show / hide terminal bar"]
        );
        assert!(labels_with("cmd t", &file, None).is_empty());
        // Two on the same keys are both found.
        file.overrides
            .insert("terminal.toggle".into(), Some("cmd-n".into()));
        assert_eq!(
            labels_with("cmd n", &file, None),
            ["New window", "Show / hide terminal bar"]
        );
    }

    #[test]
    fn a_changed_shortcut_stays_in_its_place() {
        let mut file = KeymapFile::default();
        let before = labels_with("cmd shift", &file, None);
        file.overrides
            .insert("file.new_folder".into(), Some("f7".into()));
        let changed = labels_with("cmd shift", &file, Some("file.new_folder"));
        assert_eq!(changed, before);
        file.overrides.insert("file.new_folder".into(), None);
        assert_eq!(
            labels_with("cmd shift n", &file, Some("file.new_folder")),
            ["New folder"]
        );
        assert!(labels_with("cmd shift n", &file, None).is_empty());
    }

    #[test]
    fn german_finds_shortcuts_by_german_and_english_words() {
        nf_i18n::with_language(nf_i18n::Language::GERMAN, || {
            assert_eq!(labels("Terminalleiste"), TERMINAL);
            assert_eq!(labels("terminal bar"), TERMINAL);
            assert!(labels("darstellung").contains(&TERMINAL[0]));
            assert!(labels("view").contains(&TERMINAL[0]));
            assert_eq!(labels("befehl umschalt n"), ["New folder"]);
            assert_eq!(labels("leertaste"), ["Quick Look"]);
        });
    }
}
