//! Checks the files in `languages/` against the texts of the code and the
//! rules of docs/specs/42-languages.md. Texts in tables (shortcuts, settings,
//! …) can't be told from other strings here; the app's own tests look at
//! those.
//!
//! What every language needs is little, so that a new one can start with a
//! part of the texts. The app shows the others in English. Only de.po has to
//! list all texts of the code, but the German of a new text may stay empty
//! until the next release: nobody needs to speak German to change NotFinder.

use std::collections::HashSet;

use nf_i18n::po::{self, Entry};
use nf_i18n::source::{self, placeholders, Placeholder};
use nf_i18n::Language;

fn translations() -> impl Iterator<Item = Language> {
    Language::all().filter(|language| *language != Language::ENGLISH)
}

fn entries(language: Language) -> Vec<Entry> {
    po::parse(language.po()).unwrap_or_else(|error| panic!("{}.po, {error}", language.code()))
}

/// The entries that have a translation.
fn translated(language: Language) -> impl Iterator<Item = Entry> {
    entries(language)
        .into_iter()
        .filter(|entry| !entry.translation.is_empty())
}

/// Fails with all problems at once.
fn assert_none(problems: Vec<String>, what: &str) {
    assert!(problems.is_empty(), "{what}:\n\n{}", problems.join("\n"));
}

// ---- Every language ----

/// The name of the file is the language's code as macOS writes it, or macOS
/// doesn't recognise the language: `fr`, `pt-BR`, `zh-Hans`.
#[test]
fn the_files_are_named_like_the_languages_of_macos() {
    let is_code = |code: &str| {
        let (language, region) = code.split_once('-').unwrap_or((code, "BR"));
        let letters = |text: &str| text.chars().all(|c| c.is_ascii_alphabetic());
        let script = region.len() == 4 && region[1..] == region[1..].to_ascii_lowercase();
        letters(language)
            && letters(region)
            && language == language.to_ascii_lowercase()
            && (2..=3).contains(&language.len())
            && region.starts_with(|c: char| c.is_ascii_uppercase())
            && (script || region.len() == 2 && region == region.to_ascii_uppercase())
    };
    assert!(["fr", "pt-BR", "zh-Hans", "fil"].iter().all(|c| is_code(c)));
    let wrong = ["FR", "pt_BR", "pt-br", "french", "zh-hans", "en-", ""];
    assert!(!wrong.iter().any(|c| is_code(c)));
    let problems = translations()
        .filter(|language| !is_code(language.code()) || language.code() == "en")
        .map(|language| format!("{}.po", language.code()))
        .collect();
    assert_none(
        problems,
        "rename these files, for example to fr.po or pt-BR.po",
    );
}

/// The English name, signs and dates would be wrong in another language.
#[test]
fn every_language_has_its_name_signs_and_dates() {
    let own: Vec<_> = source::texts()
        .into_iter()
        .filter(|text| text.translated && text.file.starts_with("crates/nf-i18n"))
        .collect();
    assert_eq!(own.len(), 6);
    for language in translations() {
        let known: HashSet<_> = translated(language)
            .map(|entry| (entry.context, entry.english))
            .collect();
        let missing = own
            .iter()
            .filter(|text| !known.contains(&(text.context.clone(), text.text.clone())))
            .map(|text| {
                format!(
                    "{:?} ({})",
                    text.text,
                    text.context.as_deref().unwrap_or("quotes")
                )
            })
            .collect();
        let code = language.code();
        assert_none(
            missing,
            &format!("{code}.po needs a translation of these texts"),
        );
    }
}

#[test]
fn no_text_is_translated_twice() {
    for language in translations() {
        let mut seen = HashSet::new();
        let twice = entries(language)
            .into_iter()
            .filter(|entry| !seen.insert((entry.context.clone(), entry.english.clone())))
            .map(|entry| format!("line {}: {:?}", entry.line, entry.english))
            .collect();
        let code = language.code();
        assert_none(
            twice,
            &format!("these texts are in {code}.po more than once"),
        );
    }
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
    for language in translations() {
        let different = translated(language)
            .filter(|entry| values(&entry.english) != values(&entry.translation))
            .map(|entry| format!("line {}: {:?}", entry.line, entry.translation))
            .collect();
        let code = language.code();
        assert_none(
            different,
            &format!("these translations in {code}.po have other values in {{…}}"),
        );
    }
}

/// Somebody copied de.po and hasn't translated these yet.
#[test]
fn no_german_in_other_languages() {
    // Short texts, signs and dates may well be the same.
    let is_word = |word: &str| word.chars().count() > 3;
    let is_sentence =
        |text: &str| text.contains(' ') && text.split(|c: char| !c.is_alphabetic()).any(is_word);
    let german: HashSet<_> = translated(Language::GERMAN)
        .filter(|entry| entry.translation != entry.english && is_sentence(&entry.translation))
        .map(|entry| (entry.context, entry.english, entry.translation))
        .collect();
    for language in translations().filter(|language| *language != Language::GERMAN) {
        let left = translated(language)
            .map(|entry| {
                (
                    entry.line,
                    (entry.context, entry.english, entry.translation),
                )
            })
            .filter(|(_, entry)| german.contains(entry))
            .map(|(line, entry)| format!("line {line}: {:?}", entry.2))
            .collect();
        let code = language.code();
        assert_none(left, &format!("these texts in {code}.po are still German"));
    }
}

// ---- German ----

#[test]
fn every_text_of_the_code_is_listed() {
    let mut known: HashSet<_> = entries(Language::GERMAN)
        .into_iter()
        .map(|entry| (entry.context, entry.english))
        .collect();
    let missing = source::texts()
        .into_iter()
        .filter(|text| text.translated)
        .filter(|text| known.insert((text.context.clone(), text.text.clone())))
        .map(|text| format!("{}:{}: {:?}", text.file.display(), text.line, text.text))
        .collect();
    assert_none(
        missing,
        "these texts are missing in crates/nf-i18n/languages/de.po; \
         `cargo run -p nf-i18n --example untranslated` prints the lines to paste into it \
         (the German may stay empty)",
    );
}

#[test]
fn every_translation_belongs_to_a_text_of_the_code() {
    let code: HashSet<_> = source::texts().into_iter().map(|text| text.text).collect();
    let unused = entries(Language::GERMAN)
        .into_iter()
        .filter(|entry| !code.contains(&entry.english))
        .map(|entry| format!("de.po:{}: {:?}", entry.line, entry.english))
        .collect();
    assert_none(unused, "these texts are no longer in the code");
}

#[test]
fn german_typography() {
    let mut problems = Vec::new();
    // Not the signs, which are entries of their own.
    let has_words = |entry: &Entry| entry.english.contains(char::is_alphabetic);
    for entry in translated(Language::GERMAN).filter(has_words) {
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
    let problems = translated(Language::GERMAN)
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
