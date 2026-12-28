//! General › Explorer: the language (docs/specs/42-languages.md).

use nf_i18n::Language;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct InterfacePrefs {
    /// `en`, `de`, …; empty follows macOS. Text rather than a [`Language`],
    /// so that an older version can read the file of a newer one that has
    /// more languages.
    language: String,
}

impl InterfacePrefs {
    /// The chosen language, `None` to follow macOS.
    pub fn language(&self) -> Option<Language> {
        Language::from_code(&self.language)
    }

    pub fn set_language(&mut self, language: Option<Language>) {
        self.language = language.map_or(String::new(), |l| l.code().to_string());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_language_is_kept_and_an_unknown_one_follows_macos() {
        let mut prefs = InterfacePrefs::default();
        assert_eq!(prefs.language(), None);
        prefs.set_language(Some(Language::GERMAN));
        let json = serde_json::to_string(&prefs).unwrap();
        assert_eq!(json, r#"{"language":"de"}"#);
        let read: InterfacePrefs = serde_json::from_str(&json).unwrap();
        assert_eq!(read.language(), Some(Language::GERMAN));
        let newer: InterfacePrefs = serde_json::from_str(r#"{"language":"tlh"}"#).unwrap();
        assert_eq!(newer.language(), None);
        prefs.set_language(None);
        assert_eq!(prefs, InterfacePrefs::default());
    }
}
