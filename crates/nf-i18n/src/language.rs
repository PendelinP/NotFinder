//! The languages the interface can have: English and one for every file in
//! `languages/`.

use std::cell::Cell;
use std::sync::atomic::{AtomicU8, Ordering};

use crate::tr_in;

// `CODES` and `FILES`: the names (without `.po`) and the contents of the
// files in `languages/`, from build.rs.
include!(concat!(env!("OUT_DIR"), "/languages.rs"));

/// A language of the interface: 0 is English, the others follow [`CODES`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Language(u8);

impl Language {
    /// The language of the code.
    pub const ENGLISH: Language = Language(0);
    /// The language every text has a translation in.
    pub const GERMAN: Language = Language(1 + position("de"));

    /// How many languages there are besides English.
    pub(crate) const TRANSLATIONS: usize = CODES.len();

    /// English first, then the others.
    pub fn all() -> impl Iterator<Item = Language> {
        (0..=CODES.len() as u8).map(Language)
    }

    /// The position of the language's file; `None` for English.
    pub(crate) fn translation(self) -> Option<usize> {
        usize::from(self.0).checked_sub(1)
    }

    /// The language's name in the language itself, for a menu to pick it from.
    pub fn own_name(self) -> &'static str {
        with_language(self, || {
            tr_in("the name of this language, in this language", "English")
        })
    }

    /// The language's code, for the preferences and for macOS: `en`, `de`,
    /// `pt-BR`.
    pub fn code(self) -> &'static str {
        self.translation().map_or("en", |at| CODES[at])
    }

    /// The language with this [`code`](Language::code).
    pub fn from_code(code: &str) -> Option<Language> {
        Language::all().find(|l| l.code() == code)
    }

    /// The contents of the language's file; empty for English.
    pub fn po(self) -> &'static str {
        self.translation().map_or("", |at| FILES[at])
    }

    /// The first language of the user's list in System Settings (`de-AT`,
    /// `en-GB`, …) that the interface has; English if it has none of them.
    pub fn preferred(languages: &[impl AsRef<str>]) -> Language {
        languages
            .iter()
            .find_map(|tag| {
                let tag = tag.as_ref().replace('_', "-").to_ascii_lowercase();
                // `pt-BR` goes before `pt` for `pt-BR`.
                Language::all()
                    .filter(|l| starts_with_code(&tag, &l.code().to_ascii_lowercase()))
                    .max_by_key(|l| l.code().len())
            })
            .unwrap_or_default()
    }
}

fn starts_with_code(tag: &str, code: &str) -> bool {
    tag.strip_prefix(code)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('-'))
}

/// Where a code of two letters is in [`CODES`]; fails to compile without it.
const fn position(code: &str) -> u8 {
    let code = code.as_bytes();
    let mut at = 0;
    loop {
        let other = CODES[at].as_bytes();
        if other.len() == 2 && other[0] == code[0] && other[1] == code[1] {
            return at as u8;
        }
        at += 1;
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(Language::ENGLISH.0);

thread_local! {
    static OVERRIDE: Cell<Option<Language>> = const { Cell::new(None) };
}

/// The language of the interface. English until [`set_language`] is called,
/// so tests see the texts of the code.
pub fn language() -> Language {
    OVERRIDE
        .get()
        .unwrap_or_else(|| Language(CURRENT.load(Ordering::Relaxed)))
}

/// Set the language of the whole process.
pub fn set_language(language: Language) {
    CURRENT.store(language.0, Ordering::Relaxed);
}

/// Run `f` in another language on this thread only. Mostly for tests, which
/// run side by side.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_language_we_have_wins() {
        assert_eq!(Language::preferred(&["de-AT", "en-AT"]), Language::GERMAN);
        assert_eq!(Language::preferred(&["en-US", "de-DE"]), Language::ENGLISH);
        assert_eq!(Language::preferred(&["tlh", "de-CH"]), Language::GERMAN);
        assert_eq!(Language::preferred(&["DE"]), Language::GERMAN);
        assert_eq!(Language::preferred(&["de_AT"]), Language::GERMAN);
        assert_eq!(Language::preferred(&["den", "tlh"]), Language::ENGLISH);
        assert_eq!(Language::preferred(&[] as &[&str]), Language::ENGLISH);
    }

    #[test]
    fn a_region_or_script_belongs_to_the_language() {
        assert!(starts_with_code("pt-br", "pt"));
        assert!(starts_with_code("pt-br", "pt-br"));
        assert!(starts_with_code("zh-hans-cn", "zh-hans"));
        assert!(!starts_with_code("pt-pt", "pt-br"));
        assert!(!starts_with_code("pt", "pt-br"));
    }

    #[test]
    fn every_language_has_a_code_and_a_name() {
        assert_eq!(Language::ENGLISH.code(), "en");
        assert_eq!(Language::ENGLISH.own_name(), "English");
        assert_eq!(Language::GERMAN.code(), "de");
        assert_eq!(Language::GERMAN.own_name(), "Deutsch");
        for language in Language::all() {
            assert_eq!(Language::from_code(language.code()), Some(language));
        }
        assert_eq!(Language::from_code("tlh"), None);
        assert_eq!(Language::from_code(""), None);
    }
}
