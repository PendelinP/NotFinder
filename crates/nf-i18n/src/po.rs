//! Translation files in the format of GNU gettext (`.po`), which GitHub and
//! translation editors like Poedit show side by side with the English text.

use std::collections::HashMap;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    /// Tells equal English texts apart (`msgctxt`).
    pub context: Option<String>,
    pub english: String,
    /// Empty without one, and for a guess of an editor that nobody has
    /// looked at (`#, fuzzy`).
    pub translation: String,
    /// The line of the English text in the file, from 1.
    pub line: usize,
}

#[derive(Clone, Copy)]
enum Field {
    Context,
    English,
    Translation,
}

/// All entries of a file but its header (the one without English text).
/// The error says which line isn't understood.
pub fn parse(source: &str) -> Result<Vec<Entry>, String> {
    let mut entries: Vec<Entry> = Vec::new();
    let mut entry = Entry::default();
    let mut field: Option<Field> = None;
    // The flag stands before the entry it is about.
    let mut fuzzy = false;
    let mut finish = |mut entry: Entry, fuzzy: bool| {
        if fuzzy {
            entry.translation.clear();
        }
        entries.push(entry);
    };
    let mut next_is_fuzzy = false;
    for (index, line) in source.lines().enumerate() {
        let line = line.trim();
        if let Some(flags) = line.strip_prefix("#,") {
            next_is_fuzzy |= flags.split(',').any(|flag| flag.trim() == "fuzzy");
        }
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let quoted = if line.starts_with('"') {
            line
        } else {
            let (keyword, quoted) = line.split_once(' ').unwrap_or((line, ""));
            let next = match keyword {
                "msgctxt" => Field::Context,
                "msgid" => Field::English,
                "msgstr" => Field::Translation,
                _ => return Err(format!("line {}: unknown keyword", index + 1)),
            };
            let starts = match next {
                Field::Context => true,
                Field::English => !matches!(field, Some(Field::Context)),
                Field::Translation => false,
            };
            if starts {
                if field.is_some() {
                    finish(std::mem::take(&mut entry), fuzzy);
                }
                fuzzy = std::mem::take(&mut next_is_fuzzy);
            }
            match next {
                Field::Context => entry.context = Some(String::new()),
                Field::English => entry.line = index + 1,
                Field::Translation => {}
            }
            field = Some(next);
            quoted.trim()
        };
        let text = crate::literal::unescape(quoted)
            .ok_or_else(|| format!("line {}: the text isn't in quotes", index + 1))?;
        match field {
            Some(Field::Context) => entry.context.get_or_insert_default().push_str(&text),
            Some(Field::English) => entry.english.push_str(&text),
            Some(Field::Translation) => entry.translation.push_str(&text),
            None => return Err(format!("line {}: a text without a keyword", index + 1)),
        }
    }
    if field.is_some() {
        finish(entry, fuzzy);
    }
    entries.retain(|entry| !entry.english.is_empty());
    Ok(entries)
}

/// A file for the language `code` with all texts of `template` in the same
/// order and with the same comments. The translations of `old`, the
/// language's file so far, stay; texts without one are empty.
pub fn updated(old: Option<&str>, template: &str, code: &str) -> Result<String, String> {
    let translations: HashMap<_, _> = parse(old.unwrap_or_default())?
        .into_iter()
        .map(|entry| ((entry.context, entry.english), entry.translation))
        .collect();
    let mut entries = parse(template)?.into_iter();
    let (own_header, texts) = template.split_at(header_end(template));
    let mut out = match old {
        Some(old) => old[..header_end(old)].to_string(),
        None => {
            let title = own_header.replace("Language: de", &format!("Language: {code}"));
            let from_msgid = title.find("msgid").unwrap_or_default();
            format!("# NotFinder in {code}.\n{}", &title[from_msgid..])
        }
    };
    // Between a `msgstr` and the next comment or entry.
    let mut in_translation = false;
    for line in texts.lines() {
        if line.starts_with("msgstr") {
            in_translation = true;
            let entry = entries.next().ok_or("a msgstr without a msgid")?;
            let translation = translations.get(&(entry.context, entry.english));
            let translation = translation.map(String::as_str).unwrap_or_default();
            out.push_str(&format!("msgstr {}\n", quote(translation)));
            continue;
        }
        in_translation &= line.starts_with('"');
        if !in_translation {
            out.push_str(line);
            out.push('\n');
        }
    }
    Ok(out)
}

/// Where the first text starts: after the empty line behind the header.
fn header_end(source: &str) -> usize {
    source.find("\n\n").map_or(source.len(), |at| at + 2)
}

/// The text in quotes, as a `.po` file has it.
pub fn quote(text: &str) -> String {
    let text = text
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\t', "\\t");
    format!("\"{text}\"")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn entries_with_contexts_and_long_texts() {
        let source = r#"
msgid ""
msgstr "Language: de\n"

# a comment
msgid "Open"
msgstr "Öffnen"

msgctxt "state"
msgid "Open"
msgstr "Offen"

msgid ""
"One “{name}” "
"or \"two\""
msgstr "Eins „{name}“ oder zwei"
"#;
        let entries = parse(source).unwrap();
        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].english, "Open");
        assert_eq!(entries[0].context, None);
        assert_eq!(entries[0].line, 6);
        assert_eq!(entries[1].context.as_deref(), Some("state"));
        assert_eq!(entries[1].translation, "Offen");
        assert_eq!(entries[2].english, "One “{name}” or \"two\"");
        assert_eq!(entries[2].translation, "Eins „{name}“ oder zwei");
    }

    #[test]
    fn what_editors_add() {
        let source = r##"
#, fuzzy
msgid ""
msgstr "Language: fr\n"

#. a note
#, fuzzy, c-format
#| msgid "Open it"
msgctxt "state"
msgid "Open"
msgstr "Ouvrir"

#: app/menus.rs:12
msgid "Close"
msgstr "Fermer"

#~ msgid "Gone"
#~ msgstr "Parti"
"##;
        let entries = parse(source).unwrap();
        let texts: Vec<_> = entries
            .iter()
            .map(|e| (e.english.as_str(), e.translation.as_str()))
            .collect();
        assert_eq!(texts, [("Open", ""), ("Close", "Fermer")]);
    }

    const TEMPLATE: &str = r#"# The German texts.
msgid ""
msgstr ""
"Language: de\n"

# ---- a file ----

#. a note
msgctxt "state"
msgid "Open"
msgstr "Offen"

msgid "a \"b\""
msgstr "ein "
"\"b\""

msgid "Close"
msgstr "Schließen"
"#;

    #[test]
    fn a_new_language_starts_empty() {
        let new = updated(None, TEMPLATE, "fr").unwrap();
        assert_eq!(
            new,
            r#"# NotFinder in fr.
msgid ""
msgstr ""
"Language: fr\n"

# ---- a file ----

#. a note
msgctxt "state"
msgid "Open"
msgstr ""

msgid "a \"b\""
msgstr ""

msgid "Close"
msgstr ""
"#
        );
    }

    #[test]
    fn an_update_keeps_the_translations() {
        let old = r#"# By me.
msgid ""
msgstr "Language: fr\n"

msgid "Gone"
msgstr "Parti"

msgid "a \"b\""
msgstr "un \"b\"\n"

msgctxt "state"
msgid "Open"
msgstr "Ouvert"
"#;
        let new = updated(Some(old), TEMPLATE, "fr").unwrap();
        assert!(new.starts_with("# By me.\nmsgid \"\"\nmsgstr \"Language: fr\\n\"\n\n# ----"));
        let texts: Vec<_> = parse(&new)
            .unwrap()
            .into_iter()
            .map(|e| (e.english, e.translation))
            .collect();
        let text = |english: &str, french: &str| (english.to_string(), french.to_string());
        assert_eq!(
            texts,
            [
                text("Open", "Ouvert"),
                text("a \"b\"", "un \"b\"\n"),
                text("Close", ""),
            ]
        );
        assert_eq!(updated(Some(&new), TEMPLATE, "fr").unwrap(), new);
    }

    #[test]
    fn errors_name_the_line() {
        assert!(parse("msgid Open").unwrap_err().contains("line 1"));
        assert!(parse("\n\nmsgfoo \"x\"").unwrap_err().contains("line 3"));
    }
}
