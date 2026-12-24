//! `tag:` — Finder tags by name (spec 31 §3 "`tag:`").
//!
//! The filter compares with the tags of its entries. The palette asks
//! Spotlight first ([`TagPattern::spotlight_condition`]), which is less
//! strict ("Grun" finds "Grün"), then compares its answer the same way.

use nf_core::tags::{ColorNames, Tag, COLORS};

use super::NameGlob;
use crate::fold::fold;

/// One `tag:` value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TagPattern {
    /// The value as a pattern for the whole name. For a colour tag also
    /// its other names, so "red" finds the "Rot" of a German Mac.
    names: Vec<NameGlob>,
    /// The colours whose tags match, for items that have only a label.
    colors: Vec<u8>,
}

impl TagPattern {
    /// The pattern of a `tag:` value (quotes removed); `None` when empty.
    pub fn parse(value: &str, colors: &ColorNames) -> Option<TagPattern> {
        let value = value.trim_matches('"').trim();
        let mut names = vec![NameGlob::parse(value)?];
        for name in colors.also_called(value) {
            let glob = NameGlob::parse(name)?;
            if !names.contains(&glob) {
                names.push(glob);
            }
        }
        let mut pattern = TagPattern {
            names,
            colors: Vec::new(),
        };
        pattern.colors = (1..=COLORS as u8)
            .filter(|&c| colors.tag(c).is_some_and(|tag| pattern.matches(&[tag])))
            .collect();
        Some(pattern)
    }

    /// Whether one of an item's tags matches. Only their names count.
    pub fn matches(&self, tags: &[Tag]) -> bool {
        tags.iter().any(|tag| {
            let name = fold(&tag.name);
            self.names.iter().any(|glob| glob.matches(&name))
        })
    }

    /// The Spotlight condition for the items that may match.
    pub fn spotlight_condition(&self) -> String {
        let names = self
            .names
            .iter()
            .map(|glob| format!("kMDItemUserTags == \"{}\"cd", glob.spotlight_pattern()));
        // Tagged by an older macOS, or by NotFinder up to 0.1.19. Spotlight
        // finds nothing for a range of labels.
        let labels = self
            .colors
            .iter()
            .map(|c| format!("(kMDItemFSLabel == {c} && kMDItemUserTags != \"*\")"));
        let any: Vec<String> = names.chain(labels).collect();
        format!("({})", any.join(" || "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::query::{Facts, ParsedQuery};
    use chrono::Local;

    fn german() -> ColorNames {
        ColorNames::detect(&[], &["de-AT".to_string()])
    }

    fn matches(value: &str, colors: &ColorNames, tags: &[&str]) -> bool {
        let tags: Vec<Tag> = tags.iter().map(|t| Tag::new(*t, 0)).collect();
        TagPattern::parse(value, colors).unwrap().matches(&tags)
    }

    #[test]
    fn whole_names_without_case_and_however_accents_are_stored() {
        let en = ColorNames::default();
        assert!(matches("client", &en, &["Later", "Client"]));
        assert!(!matches("cli", &en, &["Client"]));
        assert!(matches("\"client a\"", &en, &["Client A"]));
        // The quote isn't closed yet while typing.
        assert!(matches("\"Client ", &en, &["Client"]));
        assert!(matches("gr\u{f6}\u{df}e", &en, &["Gro\u{308}\u{df}e"]));
        assert!(!matches("grosse", &en, &["Gr\u{f6}\u{df}e"]));
        assert!(!matches("client", &en, &[]));
        assert_eq!(TagPattern::parse("\" \"", &en), None);
    }

    #[test]
    fn wildcards() {
        let en = ColorNames::default();
        assert!(matches("cli*", &en, &["Client A"]));
        assert!(matches("*", &en, &["Client A"]));
        assert!(!matches("*", &en, &[]));
        // A tag that has them in its name is found by it.
        assert!(matches("later?", &en, &["Later?"]));
    }

    #[test]
    fn colour_tags_by_their_english_name_and_this_macs() {
        let de = german();
        assert!(matches("red", &de, &["Rot"]));
        assert!(matches("rot", &de, &["Rot"]));
        // From an English Mac.
        assert!(matches("rot", &de, &["Red"]));
        assert!(matches("red", &de, &["Red"]));
        assert!(!matches("red", &de, &["Blau"]));
        assert!(matches("grey", &ColorNames::default(), &["Gray"]));
        // "Viola" is Italian for purple, but here it's someone's name.
        assert!(!matches("purple", &de, &["Viola"]));
        assert!(!matches("viola", &de, &["Lila"]));
        // Patterns take names as they are.
        assert!(!matches("re*", &de, &["Rot"]));
    }

    #[test]
    fn spotlight_conditions() {
        let condition = |value: &str, colors: &ColorNames| {
            TagPattern::parse(value, colors)
                .unwrap()
                .spotlight_condition()
        };
        assert_eq!(
            condition("\"Client A\"", &german()),
            "(kMDItemUserTags == \"client a\"cd)"
        );
        assert_eq!(
            condition("red", &german()),
            "(kMDItemUserTags == \"red\"cd || kMDItemUserTags == \"rot\"cd \
             || (kMDItemFSLabel == 6 && kMDItemUserTags != \"*\"))"
        );
        // Quotes, backslashes and `?` mean something else to Spotlight.
        assert_eq!(
            condition(r#"a?b\"c"#, &german()),
            "(kMDItemUserTags == \"a*b*c\"cd)"
        );
        // Every colour's label counts.
        assert_eq!(condition("*", &german()).matches("FSLabel").count(), 7);
    }

    #[test]
    fn tags_combine_and_exclude() {
        let run = |query: &str, tags: &[&str]| {
            let tags: Vec<Tag> = tags.iter().map(|t| Tag::new(*t, 0)).collect();
            let facts = Facts {
                name: "invoice.pdf",
                is_dir: false,
                is_package: false,
                size: None,
                modified: None,
                media: None,
                path: None,
                tags: &tags,
            };
            let parsed = ParsedQuery::parse(query, Local::now().date_naive());
            assert!(parsed.has_operator(), "{query}");
            parsed.matcher(&Local).score(&facts).is_some()
        };
        assert!(run("tag:red", &["Red"]));
        assert!(run("TAGS:\"client a\" ext:pdf inv", &["Red", "Client A"]));
        assert!(!run("tag:red ext:txt", &["Red"]));
        // An item can have many tags: it needs all of them.
        assert!(run("tag:red tag:work", &["Work", "Red"]));
        assert!(!run("tag:red tag:work", &["Red"]));
        // An exclusion drops an item with any of them.
        assert!(!run("!tag:red !tag:work", &["Red"]));
        assert!(run("!tag:red !tag:work", &["Home"]));
        // Tagged at all, and not.
        assert!(run("tag:*", &["Home"]) && !run("tag:*", &[]));
        assert!(run("!tag:*", &[]) && !run("!tag:*", &["Home"]));
        let empty = ParsedQuery::parse("tag: tag:\"\" !tag:\"\"", Local::now().date_naive());
        assert_eq!(empty.free_text, "tag: tag:\"\" !tag:\"\"");
    }

    #[test]
    fn spotlight_answers_content_and_tags() {
        let parse = |query: &str| ParsedQuery::parse(query, Local::now().date_naive());
        assert_eq!(parse("report ext:pdf").spotlight_query(), None);
        assert_eq!(
            parse("content:tax tag:work ext:pdf")
                .spotlight_query()
                .as_deref(),
            Some("kMDItemTextContent == \"*tax*\"cd && (kMDItemUserTags == \"work\"cd)")
        );
        // For exclusions alone the index has the candidates.
        let excluded = parse("!tag:work !tag:later");
        assert_eq!(excluded.spotlight_query(), None);
        assert_eq!(
            excluded.excluded_tags_query().as_deref(),
            Some("(kMDItemUserTags == \"work\"cd) || (kMDItemUserTags == \"later\"cd)")
        );
    }
}
