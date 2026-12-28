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
//! The translations are in one file per language, `languages/de.po`. A new
//! file there is a new language. A text that isn't in it appears in English,
//! so a new text never breaks anything. `cargo run -p nf-i18n --example
//! untranslated` lists what is missing.
//!
//! Translate where a text is shown, not where it is stored: the language can
//! change while the app runs. Never compare, store or parse a translated
//! text.

mod catalog;
pub mod format;
pub mod infoplist;
mod language;
#[path = "../../nf-i18n-macros/src/literal.rs"]
mod literal;
pub mod po;
pub mod source;

// `tf!` names this crate by its name, in the crate itself too.
extern crate self as nf_i18n;

pub use catalog::fill;
pub use format::quoted;
pub use language::{language, set_language, with_language, Language};
pub use nf_i18n_macros::tf;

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
    fn english_is_the_text_of_the_code() {
        assert_eq!(tr("New Tab"), "New Tab");
        let name = "a";
        assert_eq!(tf!("“{name}” and {}", 2), "“a” and 2");
    }

    #[test]
    fn german_comes_from_the_catalog() {
        with_language(Language::GERMAN, || {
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
