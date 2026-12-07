//! Listing display options (docs/specs/12-listing-views.md).

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ListingPrefs {
    /// ⇧⌘. Show dot files and items flagged hidden.
    pub show_hidden_files: bool,
    /// Keep folders above files for every sort key, like Finder's "Keep
    /// folders on top". The "None" sort always does.
    pub folders_first: bool,
    /// Group List view by Kind (Sort By menu).
    pub group_by_kind: bool,
}
