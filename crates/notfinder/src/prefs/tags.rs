//! What NotFinder remembers about Finder tags (docs/specs/
//! 40-extended-features.md F38). No Settings control.

use std::collections::BTreeMap;

use nf_core::tags::{same_name, Tag, GRAY};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TagsPrefs {
    /// The colours of the user's own tags that were added in NotFinder, by
    /// name: iCloud Drive turns them gray on the files, and Finder may not
    /// know them.
    pub colors: BTreeMap<String, u8>,
}

impl TagsPrefs {
    /// `tag` was added in this colour; the last one counts.
    pub fn remember(&mut self, tag: &Tag) {
        self.colors.retain(|name, _| !same_name(name, &tag.name));
        if tag.color > GRAY && nf_core::tags::color_of(&tag.name).is_none() {
            self.colors.insert(tag.name.clone(), tag.color);
        }
    }

    pub fn remembered(&self) -> impl Iterator<Item = Tag> + '_ {
        self.colors
            .iter()
            .map(|(name, &color)| Tag::new(name.clone(), color))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_tags_are_remembered_with_their_last_colour() {
        let mut prefs = TagsPrefs::default();
        for (name, color) in [("Red", 6), ("Later", 0), ("Client A", 4), ("client a", 2)] {
            prefs.remember(&Tag::new(name, color));
        }
        let remembered: Vec<Tag> = prefs.remembered().collect();
        assert_eq!(remembered, [Tag::new("client a", 2)]);
        // Made anew, and gray on purpose this time.
        prefs.remember(&Tag::new("Client A", GRAY));
        assert!(prefs.colors.is_empty());
    }
}
