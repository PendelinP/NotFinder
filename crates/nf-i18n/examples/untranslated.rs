//! Lists the texts of the app that have no German translation yet, ready to
//! paste into `crates/nf-i18n/languages/de.po`, and those that are in it with
//! an empty `msgstr`. Fails if there are any, so a release can check it:
//!
//! ```sh
//! cargo run -p nf-i18n --example untranslated
//! ```

use std::collections::{HashMap, HashSet};
use std::process::ExitCode;

use nf_i18n::{po, source, Language};

fn main() -> ExitCode {
    let entries = po::parse(Language::GERMAN.po()).expect("de.po can be read");
    let known: HashMap<_, _> = entries
        .iter()
        .map(|entry| ((entry.context.clone(), entry.english.clone()), entry))
        .collect();
    let mut listed = HashSet::new();
    for text in source::texts().into_iter().filter(|text| text.translated) {
        let key = (text.context.clone(), text.text.clone());
        if known.contains_key(&key) || !listed.insert(key) {
            continue;
        }
        println!("#: {}:{}", text.file.display(), text.line);
        if let Some(context) = &text.context {
            println!("msgctxt {}", po::quote(context));
        }
        println!("msgid {}\nmsgstr \"\"\n", po::quote(&text.text));
    }
    let empty: Vec<_> = entries
        .iter()
        .filter(|entry| entry.translation.is_empty())
        .collect();
    for entry in &empty {
        println!("de.po:{}: {:?}", entry.line, entry.english);
    }
    eprintln!(
        "{} texts missing in de.po, {} without their German text",
        listed.len(),
        empty.len()
    );
    ExitCode::from(u8::from(!listed.is_empty() || !empty.is_empty()))
}
