//! The language of the interface (docs/specs/42-languages.md): the one
//! chosen in Settings › General, otherwise the first language in System
//! Settings that NotFinder has.
//!
//! Almost every text is looked up while it is drawn, so a change only needs
//! a redraw. What keeps translated text (listings hold the kind of each
//! file, the inspector its rows) observes [`LanguageGlobal`].

use gpui::{App, Global};
use nf_i18n::Language;

use crate::prefs::PrefsGlobal;

/// Set again whenever the language changes.
pub struct LanguageGlobal;

impl Global for LanguageGlobal {}

/// Set the language and follow the preference. Runs before the menus are
/// built and before anything reads a text.
pub fn init(cx: &mut App) {
    nf_i18n::set_language(wanted(cx));
    cx.set_global(LanguageGlobal);
    cx.observe_global::<PrefsGlobal>(|cx| {
        let language = wanted(cx);
        if language != nf_i18n::language() {
            nf_i18n::set_language(language);
            crate::keymap::apply(cx); // the menu bar
            cx.set_global(LanguageGlobal);
            cx.refresh_windows();
        }
    })
    .detach();
}

fn wanted(cx: &App) -> Language {
    crate::prefs::prefs(cx)
        .interface
        .language()
        .unwrap_or_else(system)
}

/// The language NotFinder has when it follows macOS.
pub fn system() -> Language {
    Language::preferred(&nf_macos::finder::preferred_languages())
}

#[cfg(test)]
pub(crate) mod tests {
    use std::collections::HashSet;

    use nf_i18n::{po, Language};

    /// A table keeps its texts in English and translates them where they are
    /// shown, so the tests of `nf-i18n` can't tell that they need an entry.
    pub(crate) fn assert_listed<'a>(texts: impl IntoIterator<Item = &'a str>) {
        let listed: HashSet<String> = po::parse(Language::GERMAN.po())
            .unwrap()
            .into_iter()
            .map(|entry| entry.english)
            .collect();
        let missing: Vec<_> = texts
            .into_iter()
            .filter(|text| !text.is_empty() && !listed.contains(*text))
            .map(|text| format!("msgid {text:?}\nmsgstr \"\"\n"))
            .collect();
        assert!(
            missing.is_empty(),
            "add these texts to crates/nf-i18n/languages/de.po (the German may stay empty):\n\n{}",
            missing.join("\n")
        );
    }

    #[test]
    fn the_shortcuts_can_be_translated() {
        let actions = crate::actions::registry();
        assert_listed(actions.iter().map(|action| action.label));
        assert_listed(actions.iter().filter_map(|action| action.hint));
        assert_listed(actions.iter().map(|action| action.category.name()));
        let fixed = crate::keymap::conflicts::FIXED_BROWSER_KEYS;
        assert_listed(fixed.iter().map(|(_, text)| *text));
    }

    #[test]
    fn the_places_can_be_translated() {
        assert_listed(nf_core::places::StandardPlace::ALL.map(|place| place.label()));
        assert_listed([nf_core::trash::TRASH_LABEL]);
    }
}
