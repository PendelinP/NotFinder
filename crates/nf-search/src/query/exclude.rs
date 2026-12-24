//! `!kind:`, `!ext:`, `!in:`, `!name:` and `!tag:` — operators that drop
//! what they match (spec 31 §3 "Exclusions").

use nf_core::tags::ColorNames;

use super::{Facts, FolderScope, KindClass, NameGlob, TagPattern};

/// What a query excludes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Excluded {
    pub kinds: Vec<KindClass>,
    pub exts: Vec<String>,
    pub folders: Vec<FolderScope>,
    pub names: Vec<NameGlob>,
    pub tags: Vec<TagPattern>,
}

impl Excluded {
    /// Add the exclusion of `key:value` (after the `!`); `false` when the
    /// key can't exclude or the value doesn't parse.
    pub fn apply(&mut self, key: &str, value: &str) -> bool {
        match key.to_ascii_lowercase().as_str() {
            "kind" | "type" => KindClass::parse(value).map(|c| self.kinds.push(c)),
            "ext" | "extension" => super::parse_ext(value).map(|e| self.exts.push(e)),
            "in" => FolderScope::parse(value, &nf_core::places::home_dir())
                .map(|scope| self.folders.push(scope)),
            "name" => NameGlob::parse(value).map(|glob| self.names.push(glob)),
            "tag" | "tags" => TagPattern::parse(value, ColorNames::of_this_mac())
                .map(|pattern| self.tags.push(pattern)),
            _ => None,
        }
        .is_some()
    }

    pub fn is_empty(&self) -> bool {
        self.kinds.is_empty()
            && self.exts.is_empty()
            && self.folders.is_empty()
            && self.names.is_empty()
            && self.tags.is_empty()
    }

    /// Whether an item is excluded by `!kind:`, `!ext:` or `!name:`;
    /// `name` is its folded basename. `!in:` needs the path and `!tag:` the
    /// tags: the matcher tests them (`QueryMatcher::matches_folders`,
    /// `QueryMatcher::matches_tags`).
    pub fn drops(&self, facts: &Facts, name: &str) -> bool {
        let ext = facts.extension();
        self.kinds
            .iter()
            .any(|k| k.matches(facts.is_folder(), ext.as_deref()))
            || ext.is_some_and(|e| self.exts.contains(&e))
            || self.names.iter().any(|glob| glob.matches(name))
    }
}
