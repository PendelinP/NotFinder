//! Finder tags (spec 40 F38): what a tag is, how a change applies to a
//! file's tags, and which tags the menu offers. `store.rs` reads and
//! writes them on the file, `names.rs` knows Finder's colour names, and
//! `colors.rs` the colour of a tag that iCloud Drive turned gray.
//!
//! A file has any number of tags, each a name with one of Finder's seven
//! colours or none. Names are compared without regard to case, as macOS
//! does ("rot" is the tag "Rot").

mod colors;
mod names;
mod store;

use std::collections::HashMap;

use unicode_normalization::UnicodeNormalization;

pub use colors::{set_finder_colors, set_known_colors, GRAY};
pub use names::{color_of, set_names_source, ColorNames};
pub use store::{load, save, shown, Shown, Stored};

/// Finder's colours are numbered 1 to 7; 0 is no colour.
pub const COLORS: usize = 7;

/// The colours in the order Finder lists them: red, orange, yellow, green,
/// blue, purple, gray.
pub const COLOR_ORDER: [u8; COLORS] = [6, 7, 5, 2, 4, 3, 1];

/// Dots shown at most for one item, as in Finder.
pub const MAX_DOTS: usize = 3;

/// Own tags offered at most, besides those the files already have.
pub const MAX_OWN_TAGS: usize = 12;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tag {
    pub name: String,
    /// 1 gray, 2 green, 3 purple, 4 blue, 5 yellow, 6 red, 7 orange;
    /// 0 none.
    pub color: u8,
}

impl Tag {
    pub fn new(name: impl Into<String>, color: u8) -> Tag {
        Tag {
            name: name.into(),
            color: if usize::from(color) <= COLORS {
                color
            } else {
                0
            },
        }
    }

    /// The tag a user typed: trimmed, on one line. `None` without a name.
    pub fn typed(text: &str, color: u8) -> Option<Tag> {
        let name = text.split_whitespace().collect::<Vec<_>>().join(" ");
        (!name.is_empty()).then(|| Tag::new(name, color))
    }
}

/// Equal for names of the same tag: lowercase, accents composed (files
/// have "ö" as one character, Spotlight answers with two).
fn name_key(name: &str) -> String {
    name.to_lowercase().nfc().collect()
}

/// Whether two names are the same tag.
pub fn same_name(a: &str, b: &str) -> bool {
    a == b || name_key(a) == name_key(b)
}

pub fn has(tags: &[Tag], name: &str) -> bool {
    tags.iter().any(|t| same_name(&t.name, name))
}

/// The colours of the dots an item shows, left to right: those of the tags
/// added last, the newest first, as in Finder. A tag without a colour has
/// no dot.
pub fn dots(tags: &[Tag]) -> Vec<u8> {
    let newest_first = tags.iter().rev().map(|t| t.color);
    newest_first.filter(|&c| c != 0).take(MAX_DOTS).collect()
}

/// The tag every one of `files` has gets a tick.
pub fn on_all(files: &[Vec<Tag>], name: &str) -> bool {
    !files.is_empty() && files.iter().all(|tags| has(tags, name))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TagChange {
    Add(Tag),
    Remove(String),
    RemoveAll,
}

impl TagChange {
    /// The tags after the change. A new tag goes last; one the file has
    /// already stays as it is.
    pub fn apply(&self, tags: &[Tag]) -> Vec<Tag> {
        let mut out = tags.to_vec();
        match self {
            TagChange::Add(tag) => {
                if !has(&out, &tag.name) {
                    out.push(tag.clone());
                }
            }
            TagChange::Remove(name) => out.retain(|t| !same_name(&t.name, name)),
            TagChange::RemoveAll => out.clear(),
        }
        out
    }
}

/// What Spotlight knows about a tagged file: its tags' names, without
/// their colours, and its colour label.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaggedFile {
    pub names: Vec<String>,
    pub label: u8,
}

impl TaggedFile {
    /// The colour of each name, where it can be told: the label is the
    /// colour of the last tag that has one, so it is a user's own tag's
    /// if the file has only one and no colour tag explains it. A gray
    /// label may be any colour tag's (see `colors.rs`).
    fn colors(&self) -> Vec<Option<u8>> {
        let known: Vec<Option<u8>> = self.names.iter().map(|n| color_of(n)).collect();
        let own = known.iter().filter(|c| c.is_none()).count();
        let explained = match self.label {
            GRAY => own < known.len(),
            label => known.contains(&Some(label)),
        };
        let telling = self.label == 0 || (own == 1 && !explained);
        known
            .into_iter()
            .map(|c| c.or(telling.then_some(self.label)))
            .collect()
    }
}

/// The different tags of `files`, the most used first, each in the
/// spelling and colour most of them have. Gray counts for the tag's other
/// colour if it has one, and is looked up otherwise (see `colors.rs`).
/// Blocks briefly then.
pub fn collect(files: &[TaggedFile]) -> Vec<Tag> {
    #[derive(Default)]
    struct Votes {
        files: usize,
        names: HashMap<String, usize>,
        colors: HashMap<u8, usize>,
    }
    /// The most frequent; of equals the smallest, so it stays the same.
    fn winner<T: Clone + Ord>(votes: &HashMap<T, usize>) -> Option<T> {
        votes
            .iter()
            .max_by(|a, b| a.1.cmp(b.1).then_with(|| b.0.cmp(a.0)))
            .map(|(value, _)| value.clone())
    }
    fn color_voted(mut votes: HashMap<u8, usize>) -> u8 {
        let mut others = votes.clone();
        others.retain(|&color, _| color > GRAY);
        if let Some(other) = winner(&others) {
            let gray = votes.remove(&GRAY).unwrap_or(0);
            *votes.entry(other).or_default() += gray;
        }
        winner(&votes).unwrap_or(0)
    }
    let mut votes: HashMap<String, Votes> = HashMap::new();
    for file in files {
        for (name, color) in file.names.iter().zip(file.colors()) {
            let tag = votes.entry(name_key(name)).or_default();
            tag.files += 1;
            *tag.names.entry(name.nfc().collect()).or_default() += 1;
            if let Some(color) = color {
                *tag.colors.entry(color).or_default() += 1;
            }
        }
    }
    let mut tags: Vec<(usize, Tag)> = votes
        .into_values()
        .filter_map(|v| {
            let name = winner(&v.names)?;
            let color = colors::real_color(&name, color_voted(v.colors));
            Some((v.files, Tag::new(name, color)))
        })
        .collect();
    tags.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));
    tags.into_iter().map(|(_, tag)| tag).collect()
}

/// The tags to choose from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Choices {
    /// The seven colour tags under Finder's names, in its order.
    pub colors: Vec<Tag>,
    /// The user's own: those on the files first, then Finder's favorites,
    /// then the most used, up to [`MAX_OWN_TAGS`].
    pub own: Vec<Tag>,
}

impl Choices {
    pub fn new(
        names: &ColorNames,
        favorites: &[String],
        in_use: &[Tag],
        on_files: &[Vec<Tag>],
    ) -> Choices {
        let colors: Vec<Tag> = COLOR_ORDER.iter().filter_map(|&c| names.tag(c)).collect();
        let mut own: Vec<Tag> = Vec::new();
        let mut offer = |tag: Tag, limit: usize| {
            if own.len() < limit && !has(&colors, &tag.name) && !has(&own, &tag.name) {
                own.push(tag);
            }
        };
        for tag in on_files.iter().flatten() {
            offer(tag.clone(), usize::MAX);
        }
        for name in favorites.iter().filter(|n| !n.trim().is_empty()) {
            // Finder's list has only names: the files tell the colour.
            let color = in_use
                .iter()
                .find(|t| same_name(&t.name, name))
                .map(|t| t.color)
                .or_else(|| color_of(name));
            offer(Tag::new(name.clone(), color.unwrap_or(0)), MAX_OWN_TAGS);
        }
        for tag in in_use {
            offer(tag.clone(), MAX_OWN_TAGS);
        }
        Choices { colors, own }
    }

    /// The known tag called `name`.
    pub fn find(&self, name: &str) -> Option<&Tag> {
        self.colors
            .iter()
            .chain(&self.own)
            .find(|t| same_name(&t.name, name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tag(name: &str, color: u8) -> Tag {
        Tag::new(name, color)
    }

    fn names(tags: &[Tag]) -> Vec<&str> {
        tags.iter().map(|t| t.name.as_str()).collect()
    }

    #[test]
    fn changes_keep_the_other_tags() {
        let tags = [tag("Invoice", 0), tag("Red", 6)];
        let added = TagChange::Add(tag("Blue", 4)).apply(&tags);
        assert_eq!(names(&added), ["Invoice", "Red", "Blue"]);
        assert_eq!(TagChange::Add(tag("invoice", 3)).apply(&tags), tags);
        let removed = TagChange::Remove("RED".into()).apply(&tags);
        assert_eq!(names(&removed), ["Invoice"]);
        assert_eq!(TagChange::Remove("Blue".into()).apply(&tags), tags);
        assert!(TagChange::RemoveAll.apply(&tags).is_empty());
    }

    #[test]
    fn dots_are_the_newest_colours() {
        assert!(dots(&[]).is_empty());
        assert!(dots(&[tag("Later", 0)]).is_empty());
        assert_eq!(dots(&[tag("Red", 6), tag("Blue", 4)]), [4, 6]);
        // Two tags of one colour are two dots; colourless ones don't count.
        assert_eq!(dots(&[tag("Red", 6), tag("Work", 6), tag("X", 0)]), [6, 6]);
        let many = [6, 4, 2, 5, 3].map(|c| tag(&c.to_string(), c));
        assert_eq!(dots(&many), [3, 5, 2]);
    }

    #[test]
    fn typed_names_are_tidied() {
        assert_eq!(Tag::typed("  Client \n A ", 2), Some(tag("Client A", 2)));
        assert_eq!(Tag::typed(" \n", 2), None);
        assert_eq!(Tag::new("x", 9).color, 0);
    }

    #[test]
    fn a_tick_needs_the_tag_on_every_file() {
        let files = [vec![tag("Red", 6)], vec![tag("red", 6), tag("Work", 0)]];
        assert!(on_all(&files, "Red"));
        assert!(!on_all(&files, "Work"));
        assert!(!on_all(&[], "Red"));
    }

    fn file(names: &[&str], label: u8) -> TaggedFile {
        TaggedFile {
            names: names.iter().map(|n| n.to_string()).collect(),
            label,
        }
    }

    #[test]
    fn collected_tags_by_use() {
        let files = [
            file(&["Work", "Home"], 0),
            file(&["Work"], 6),
            file(&["work"], 6),
            file(&["Gr\u{f6}\u{df}e"], 0),
            file(&["Gro\u{308}\u{df}e"], 0),
        ];
        assert_eq!(
            collect(&files),
            [tag("Work", 6), tag("Gr\u{f6}\u{df}e", 0), tag("Home", 0)]
        );
    }

    #[test]
    fn colours_told_by_the_label() {
        // Purple can only be Work's; blue is the colour tag's.
        assert_eq!(file(&["Blau", "Work"], 3).colors(), [Some(4), Some(3)]);
        assert_eq!(file(&["Work", "Blau"], 4).colors(), [None, Some(4)]);
        assert_eq!(file(&["Work", "Home"], 3).colors(), [None, None]);
        assert_eq!(file(&["Work", "Home"], 0).colors(), [Some(0), Some(0)]);
        // In iCloud Drive the gray may be Blau's.
        assert_eq!(file(&["Work"], GRAY).colors(), [Some(GRAY)]);
        assert_eq!(file(&["Blau", "Work"], GRAY).colors(), [Some(4), None]);
    }

    #[test]
    fn gray_counts_for_the_other_colour() {
        let gray = || file(&["Taxes"], GRAY);
        let color = |files: &[TaggedFile]| collect(files)[0].color;
        assert_eq!(color(&[gray(), gray(), file(&["Taxes"], 2)]), 2);
        // Two with a colour, one without.
        let files = [gray(), file(&["Taxes"], 2), file(&["Taxes"], 0)];
        assert_eq!(color(&files), 2);
        assert_eq!(color(&[gray(), gray()]), GRAY);
        assert_eq!(
            color(&[file(&["Taxes"], 0), file(&["Taxes"], 0), gray()]),
            0
        );
    }

    #[test]
    fn names_match_without_case_and_however_accents_are_stored() {
        assert!(same_name("Gr\u{fc}n", "gru\u{308}n"));
        assert!(!same_name("Grun", "Gr\u{fc}n"));
    }

    #[test]
    fn choices_offer_colours_then_own_tags_once() {
        let favorites = ["", "Red", "Client A", "Later"].map(String::from);
        let in_use = [tag("Client A", 4), tag("Taxes", 2), tag("Red", 6)];
        let on_files = [vec![tag("taxes", 2)], vec![tag("Blue", 4)]];
        let choices = Choices::new(&ColorNames::default(), &favorites, &in_use, &on_files);
        assert_eq!(
            names(&choices.colors),
            ["Red", "Orange", "Yellow", "Green", "Blue", "Purple", "Gray"]
        );
        assert_eq!(
            choices.own,
            [tag("taxes", 2), tag("Client A", 4), tag("Later", 0)]
        );
        assert_eq!(choices.find("client a"), Some(&tag("Client A", 4)));
        assert_eq!(choices.find("nope"), None);
    }

    #[test]
    fn many_own_tags_are_cut_but_never_those_on_the_files() {
        let in_use: Vec<Tag> = (0..40).map(|i| tag(&format!("u{i}"), 0)).collect();
        let on_files = [(0..20).map(|i| tag(&format!("f{i}"), 0)).collect()];
        let choices = |files: &[Vec<Tag>]| {
            Choices::new(&ColorNames::default(), &[], &in_use, files)
                .own
                .len()
        };
        assert_eq!(choices(&[]), MAX_OWN_TAGS);
        assert_eq!(choices(&on_files), 20);
    }
}
