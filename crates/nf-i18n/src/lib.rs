//! The language of the interface (docs/specs/42-languages.md).
//!
//! The code says every text in English, and the English text is also the key
//! of its translation:
//!
//! * [`tr`]`("New Tab")` for a fixed text,
//! * [`tr_in`]`("view", "Icons")` where one English word needs different
//!   translations; the first argument is a hint, never shown,
//! * [`tf!`]`("Renamed “{old}” to “{new}”")` for a text with values. It is
//!   written like `format!`.
//!
//! The translations are in one file per language, `de.po`. A text that isn't
//! in it appears in English, so a new text never breaks anything.
//! `cargo run -p nf-i18n --example untranslated` lists what is missing.
//!
//! Translate where a text is shown, not where it is stored: the language can
//! change while the app runs. Never compare, store or parse a translated
//! text.

mod catalog;
pub mod format;
#[path = "../../nf-i18n-macros/src/literal.rs"]
mod literal;
pub mod po;
pub mod source;

// `tf!` names this crate by its name, in its own tests too.
#[cfg(test)]
extern crate self as nf_i18n;

use std::cell::Cell;
use std::sync::atomic::{AtomicU8, Ordering};

pub use catalog::fill;
pub use format::quoted;
pub use nf_i18n_macros::tf;

/// A language the interface can have.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Language {
    #[default]
    English = 0,
    German = 1,
}

impl Language {
    pub const ALL: [Language; 2] = [Language::English, Language::German];

    /// The language's name in the language itself, for a menu to pick it from.
    pub fn own_name(self) -> &'static str {
        match self {
            Language::English => "English",
            Language::German => "Deutsch",
        }
    }

    /// The language's ISO 639 code, for the preferences and the helpers.
    pub fn code(self) -> &'static str {
        match self {
            Language::English => "en",
            Language::German => "de",
        }
    }

    /// The language with this [`code`](Language::code).
    pub fn from_code(code: &str) -> Option<Language> {
        Language::ALL.into_iter().find(|l| l.code() == code)
    }

    /// The first language of the user's list in System Settings (`de-AT`,
    /// `en-GB`, …) that the interface has; English if it has none of them.
    pub fn preferred(languages: &[impl AsRef<str>]) -> Language {
        languages
            .iter()
            .find_map(|tag| {
                let tag = tag.as_ref();
                let code = tag.split(['-', '_']).next()?.to_ascii_lowercase();
                Language::from_code(&code)
            })
            .unwrap_or_default()
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(Language::English as u8);

thread_local! {
    static OVERRIDE: Cell<Option<Language>> = const { Cell::new(None) };
}

/// The language of the interface. English until [`set_language`] is called,
/// so tests see the texts of the code.
pub fn language() -> Language {
    if let Some(language) = OVERRIDE.get() {
        return language;
    }
    match CURRENT.load(Ordering::Relaxed) {
        1 => Language::German,
        _ => Language::English,
    }
}

/// Set the language of the whole process.
pub fn set_language(language: Language) {
    CURRENT.store(language as u8, Ordering::Relaxed);
}

/// Run `f` in another language on this thread only (for tests, which run
/// side by side).
pub fn with_language<T>(language: Language, f: impl FnOnce() -> T) -> T {
    struct Restore(Option<Language>);
    impl Drop for Restore {
        fn drop(&mut self) {
            OVERRIDE.set(self.0);
        }
    }
    let _restore = Restore(OVERRIDE.replace(Some(language)));
    f()
}

/// The text in the language of the interface; the English text itself if
/// it has no translation.
pub fn tr(english: &'static str) -> &'static str {
    translation(english).unwrap_or(english)
}

/// [`tr`] for an English text that means different things in different
/// places. Without a translation for `context` it is the plain one.
pub fn tr_in(context: &'static str, english: &'static str) -> &'static str {
    match catalog::current() {
        Some(catalog) => catalog
            .get(Some(context), english)
            .or_else(|| catalog.get(None, english))
            .unwrap_or(english),
        None => english,
    }
}

/// The translation of a text, or `None` in English and for a text without
/// one. [`tf!`] uses it.
pub fn translation(english: &str) -> Option<&'static str> {
    catalog::current()?.get(None, english)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_language_we_have_wins() {
        assert_eq!(Language::preferred(&["de-AT", "en-AT"]), Language::German);
        assert_eq!(Language::preferred(&["en-US", "de-DE"]), Language::English);
        assert_eq!(Language::preferred(&["fr-CH", "de-CH"]), Language::German);
        assert_eq!(Language::preferred(&["DE"]), Language::German);
        assert_eq!(Language::preferred(&["den", "ja"]), Language::English);
        assert_eq!(Language::preferred(&[] as &[&str]), Language::English);
    }

    #[test]
    fn english_is_the_text_of_the_code() {
        assert_eq!(tr("New Tab"), "New Tab");
        let name = "a";
        assert_eq!(tf!("“{name}” and {}", 2), "“a” and 2");
    }

    #[test]
    fn german_comes_from_the_catalog() {
        with_language(Language::German, || {
            assert_eq!(tr("New Tab"), "Neuer Tab");
            assert_eq!(tr("no such text"), "no such text");
            assert_eq!(tr_in("nowhere", "New Tab"), "Neuer Tab");
            let n = 3;
            assert_eq!(
                tf!("{n} of no such text, {:.1}", 0.25),
                "3 of no such text, 0.2"
            );
        });
        assert_eq!(tr("New Tab"), "New Tab");
    }

    #[test]
    fn values_fill_the_translated_text() {
        let values = [("name", "a{b}".to_string()), ("", "2".to_string())];
        assert_eq!(fill("{1} × „{name}“", &values), "2 × „a{b}“");
        assert_eq!(fill("{name}: {}", &values), "a{b}: 2");
        assert_eq!(fill("{{{name}}}", &values), "{a{b}}");
    }
}
