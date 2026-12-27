//! Translation files in the format of GNU gettext (`.po`), which GitHub and
//! translation editors like Poedit show side by side with the English text.

/// The German texts.
pub const GERMAN: &str = include_str!("../de.po");

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Entry {
    /// Tells equal English texts apart (`msgctxt`).
    pub context: Option<String>,
    pub english: String,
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
    for (index, line) in source.lines().enumerate() {
        let line = line.trim();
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
            if starts && field.is_some() {
                entries.push(std::mem::take(&mut entry));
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
        entries.push(entry);
    }
    entries.retain(|entry| !entry.english.is_empty());
    Ok(entries)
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
    fn errors_name_the_line() {
        assert!(parse("msgid Open").unwrap_err().contains("line 1"));
        assert!(parse("\n\nmsgfoo \"x\"").unwrap_err().contains("line 3"));
    }
}
