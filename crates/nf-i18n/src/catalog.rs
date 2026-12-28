//! The translations of a language, read from its `.po` file at first use.

use std::collections::HashMap;
use std::sync::OnceLock;

use crate::{language, po, Language};

pub(crate) struct Catalog {
    /// By context (empty for most texts) and English text.
    texts: HashMap<(&'static str, &'static str), &'static str>,
}

impl Catalog {
    fn new(source: &str) -> Self {
        // The texts live as long as the app, like the English ones in it.
        let keep = |text: String| -> &'static str { Box::leak(text.into_boxed_str()) };
        let texts = po::parse(source)
            .unwrap_or_default()
            .into_iter()
            .filter(|entry| !entry.translation.is_empty())
            .map(|entry| {
                let context = keep(entry.context.unwrap_or_default());
                ((context, keep(entry.english)), keep(entry.translation))
            })
            .collect();
        Catalog { texts }
    }

    pub(crate) fn get(&self, context: Option<&str>, english: &str) -> Option<&'static str> {
        self.texts
            .get(&(context.unwrap_or_default(), english))
            .copied()
    }
}

/// The catalog of the interface's language; `None` for English.
pub(crate) fn current() -> Option<&'static Catalog> {
    static CATALOGS: [OnceLock<Catalog>; Language::TRANSLATIONS] =
        [const { OnceLock::new() }; Language::TRANSLATIONS];
    let language = language();
    let catalog = &CATALOGS[language.translation()?];
    Some(catalog.get_or_init(|| Catalog::new(language.po())))
}

/// Put values into a translated text: `{name}` by name, `{0}` by number and
/// `{}` one after the other. `{{` and `}}` are braces.
pub fn fill(translated: &str, values: &[(&str, String)]) -> String {
    let mut out = String::with_capacity(translated.len() + 16);
    let mut unnamed = values.iter().filter(|(name, _)| name.is_empty());
    let mut rest = translated;
    while let Some(at) = rest.find(['{', '}']) {
        out.push_str(&rest[..at]);
        let brace = &rest[at..at + 1];
        rest = &rest[at + 1..];
        if let Some(after) = rest.strip_prefix(brace) {
            out.push_str(brace);
            rest = after;
            continue;
        }
        let Some(close) = rest.find('}') else { break };
        let name = &rest[..close];
        let value = match name.parse::<usize>() {
            Ok(number) => values.get(number),
            Err(_) if name.is_empty() => unnamed.next(),
            Err(_) => values.iter().find(|(n, _)| *n == name),
        };
        if let Some((_, value)) = value {
            out.push_str(value);
        }
        rest = &rest[close + 1..];
    }
    out.push_str(rest);
    out
}
