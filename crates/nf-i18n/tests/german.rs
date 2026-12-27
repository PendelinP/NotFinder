//! Keeps `de.po` in step with the texts of the code, and its texts in step
//! with the rules of docs/specs/42-languages.md. Texts in tables (shortcuts,
//! settings, …) can't be told from other strings here; the app's own tests
//! look at those.
//!
//! A new text has to be in `de.po`, but its German may stay empty: nobody
//! needs to speak German to change NotFinder. The app shows it in English
//! until someone fills it in, at the latest before the next release.

use std::collections::HashSet;

use nf_i18n::po::{self, Entry};
use nf_i18n::source::{self, placeholders, Placeholder};

fn entries() -> Vec<Entry> {
    po::parse(po::GERMAN).expect("de.po can be read")
}

/// The entries that have their German text.
fn translated() -> impl Iterator<Item = Entry> {
    entries()
        .into_iter()
        .filter(|entry| !entry.translation.is_empty())
}

/// Fails with all problems at once.
fn assert_none(problems: Vec<String>, what: &str) {
    assert!(problems.is_empty(), "{what}:\n\n{}", problems.join("\n"));
}

#[test]
fn every_text_of_the_code_is_listed() {
    let known: HashSet<_> = entries()
        .into_iter()
        .map(|entry| (entry.context, entry.english))
        .collect();
    let mut seen = HashSet::new();
    let missing = source::texts()
        .into_iter()
        .filter(|text| text.translated)
        .filter(|text| !known.contains(&(text.context.clone(), text.text.clone())))
        .filter(|text| seen.insert((text.context.clone(), text.text.clone())))
        .map(|text| format!("{}:{}: {:?}", text.file.display(), text.line, text.text))
        .collect();
    assert_none(
        missing,
        "these texts are missing in crates/nf-i18n/de.po; \
         `cargo run -p nf-i18n --example untranslated` prints the lines to paste into it \
         (the German may stay empty)",
    );
}

#[test]
fn every_translation_belongs_to_a_text_of_the_code() {
    let code: HashSet<_> = source::texts().into_iter().map(|text| text.text).collect();
    let unused = entries()
        .into_iter()
        .filter(|entry| !code.contains(&entry.english))
        .map(|entry| format!("de.po:{}: {:?}", entry.line, entry.english))
        .collect();
    assert_none(unused, "these texts are no longer in the code");
}

#[test]
fn no_text_is_translated_twice() {
    let mut seen = HashSet::new();
    let twice = entries()
        .into_iter()
        .filter(|entry| !seen.insert((entry.context.clone(), entry.english.clone())))
        .map(|entry| format!("de.po:{}: {:?}", entry.line, entry.english))
        .collect();
    assert_none(twice, "these texts are in de.po more than once");
}

/// The value a placeholder stands for: its name, or its number among the
/// values.
fn value(placeholder: &Placeholder, unnamed: &mut usize) -> String {
    if !placeholder.name.is_empty() {
        return placeholder.name.clone();
    }
    *unnamed += 1;
    (*unnamed - 1).to_string()
}

#[test]
fn translations_show_the_same_values() {
    let values = |text: &str| -> Vec<String> {
        let mut unnamed = 0;
        let mut values: Vec<_> = placeholders(text)
            .iter()
            .map(|p| value(p, &mut unnamed))
            .collect();
        values.sort();
        values
    };
    let different = translated()
        .filter(|entry| values(&entry.english) != values(&entry.translation))
        .map(|entry| format!("de.po:{}: {:?}", entry.line, entry.translation))
        .collect();
    assert_none(different, "these translations have other values in {…}");
}

#[test]
fn german_typography() {
    let mut problems = Vec::new();
    for entry in translated() {
        let text = &entry.translation;
        let mut problem = |what: &str| {
            problems.push(format!("de.po:{}: {what}: {text:?}", entry.line));
        };
        if text.matches('„').count() != text.matches('“').count() || text.contains('”') {
            problem("quotation marks are „…“");
        }
        if text.contains('"') && !entry.english.contains('"') {
            problem("quotation marks are „…“");
        }
        if text.contains("...") {
            problem("the ellipsis is one character");
        }
        if entry.english.ends_with('…') && !text.ends_with(" …") {
            problem("a space goes before the ellipsis");
        }
        if text.contains(" – ") || text.contains('—') {
            problem("no dash between parts of a sentence");
        }
        if text.trim() != text.as_str() && entry.english.trim() == entry.english {
            problem("space at the start or end");
        }
        let abbreviation = text.ends_with(" Min.") || text.ends_with(" Std.");
        if text.ends_with('.') != entry.english.ends_with('.') && !abbreviation {
            problem("full stop only where the English text has one");
        }
    }
    assert_none(problems, "typography");
}

#[test]
fn german_says_du() {
    let formal = ["Ihnen", "Ihr", "Ihre", "Ihrem", "Ihren", "Ihrer", "Ihres"];
    let problems = translated()
        .filter(|entry| {
            let mut words = entry
                .translation
                .split(|c: char| !c.is_alphabetic())
                .filter(|word| !word.is_empty());
            // "Sie" may start a sentence about something else.
            words.any(|word| formal.contains(&word)) || entry.translation.contains(" Sie ")
        })
        .map(|entry| format!("de.po:{}: {:?}", entry.line, entry.translation))
        .collect();
    assert_none(problems, "the app says „du“");
}

#[test]
fn the_questions_of_macos_are_translated() {
    let plist = include_str!("../../../packaging/Info.plist.in");
    let german = include_str!("../../../packaging/de.lproj/InfoPlist.strings");
    let missing = plist
        .split("<key>")
        .filter_map(|part| part.split_once("</key>"))
        .map(|(key, _)| key)
        .filter(|key| key.ends_with("UsageDescription"))
        .filter(|key| !german.contains(&format!("\"{key}\" = \"")))
        .map(str::to_string)
        .collect();
    assert_none(missing, "packaging/de.lproj/InfoPlist.strings lacks");
}
