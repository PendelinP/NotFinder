//! What the bundled Swift helpers say when they fail. They write one line of
//! JSON with an English text and the values in it, and it is translated here,
//! where the interface's language and the translations are
//! (docs/specs/42-languages.md).

use std::collections::BTreeMap;

use serde::Deserialize;

/// `{"text":"“{name}” isn't a folder","values":{"name":"a.txt"}}`
#[derive(Deserialize)]
struct Message {
    text: String,
    #[serde(default)]
    values: BTreeMap<String, String>,
}

/// The failure in the language of the interface. A line that isn't JSON, such
/// as a message of macOS, stays as it is.
pub fn translated(line: &str) -> String {
    let Ok(Message { text, values }) = serde_json::from_str(line) else {
        return line.to_string();
    };
    let values: Vec<_> = values.iter().map(|(k, v)| (&**k, v.clone())).collect();
    nf_i18n::fill(nf_i18n::translation(&text).unwrap_or(&text), &values)
}

#[cfg(test)]
mod tests {
    use super::*;
    use nf_i18n::{with_language, Language};

    #[test]
    fn a_failure_in_the_language_of_the_interface() {
        let line = r#"{"values":{"name":"a{b}.txt"},"text":"“{name}” isn't a folder"}"#;
        assert_eq!(translated(line), "“a{b}.txt” isn't a folder");
        let fixed = r#"{"text":"no foreground subject found","values":{}}"#;
        with_language(Language::GERMAN, || {
            assert_eq!(translated(line), "„a{b}.txt“ ist kein Ordner");
            assert_eq!(
                translated(fixed),
                "Im Vordergrund wurde kein Motiv gefunden"
            );
        });
    }

    #[test]
    fn other_lines_stay() {
        for line in ["The file doesn’t exist.", "{braces}", "12", ""] {
            assert_eq!(translated(line), line);
        }
    }
}
