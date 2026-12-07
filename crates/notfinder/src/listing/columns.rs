//! List view columns (spec 12 "List view", "Column widths and fitting").
//!
//! Name fills the remaining width (at least 180 px); the others have a
//! preferred width and shrink proportionally down to their minimum when the
//! pane is narrow (flex layout does the fitting). To add a column, add a
//! variant, give it a row in each `match`, and list it in [`LIST_COLUMNS`].

use gpui::SharedString;
use nf_core::{format, Entry, SortKey};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Column {
    Name,
    Kind,
    DateModified,
    Size,
    /// The folder a search hit is in (results tabs, spec 40 F19).
    FoundIn,
}

/// Columns of the List view, left to right.
pub const LIST_COLUMNS: [Column; 4] = [
    Column::Name,
    Column::Kind,
    Column::DateModified,
    Column::Size,
];

/// Columns of a search results tab (spec 40 F19).
pub const RESULTS_COLUMNS: [Column; 4] = [
    Column::Name,
    Column::FoundIn,
    Column::DateModified,
    Column::Size,
];

/// The List view columns for a location.
pub fn columns_for(location: &crate::pane::TabLocation) -> &'static [Column] {
    match location {
        crate::pane::TabLocation::SearchResults(_) => &RESULTS_COLUMNS,
        _ => &LIST_COLUMNS,
    }
}

/// Name never gets narrower than this.
pub const NAME_MIN_WIDTH: f32 = 180.0;

impl Column {
    pub fn label(self) -> &'static str {
        match self {
            Column::Name => "Name",
            Column::Kind => "Kind",
            Column::DateModified => "Date Modified",
            Column::Size => "Size",
            Column::FoundIn => "Found in",
        }
    }

    pub fn sort_key(self) -> SortKey {
        match self {
            Column::Name => SortKey::Name,
            Column::Kind => SortKey::Kind,
            Column::DateModified => SortKey::DateModified,
            Column::Size => SortKey::Size,
            Column::FoundIn => SortKey::FoundIn,
        }
    }

    /// Preferred and minimum width; `None` for the column that fills.
    pub fn widths(self) -> Option<(f32, f32)> {
        match self {
            Column::Name => None,
            Column::Kind => Some((165.0, 70.0)),
            Column::DateModified => Some((185.0, 110.0)),
            Column::Size => Some((90.0, 60.0)),
            Column::FoundIn => Some((240.0, 100.0)),
        }
    }

    pub fn right_aligned(self) -> bool {
        self == Column::Size
    }

    /// Text for a non-name cell. `--` when unknown.
    pub fn text(self, entry: &Entry) -> SharedString {
        match self {
            Column::Name => entry.name.clone().into(),
            Column::Kind => SharedString::from(entry.kind.to_string()),
            Column::DateModified => entry
                .modified
                .map(format::format_date)
                .unwrap_or_else(|| "--".into())
                .into(),
            Column::Size => match entry.size {
                Some(size) if !entry.is_dir => format::format_size(size).into(),
                _ => "--".into(),
            },
            Column::FoundIn => entry
                .path
                .parent()
                .map(|p| nf_core::places::abbreviate_home(p, &nf_core::places::home_dir()))
                .unwrap_or_default()
                .into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cells() {
        let mut file = Entry::synthetic("a.txt", false);
        file.size = Some(2_500);
        assert_eq!(Column::Size.text(&file), "2.5 KB");
        assert_eq!(Column::DateModified.text(&file), "--");
        let dir = Entry::synthetic("Docs", true);
        assert_eq!(Column::Size.text(&dir), "--");
        assert_eq!(Column::Kind.text(&dir), "Directory");
    }

    #[test]
    fn found_in_shows_the_friendly_folder() {
        let home = nf_core::places::home_dir();
        let mut hit = Entry::synthetic("a.txt", false);
        hit.path = home.join("Docs/a.txt");
        assert_eq!(Column::FoundIn.text(&hit), "~/Docs");
        hit.path = "/tmp/x/a.txt".into();
        assert_eq!(Column::FoundIn.text(&hit), "/tmp/x");
        let results = crate::pane::TabLocation::SearchResults(crate::pane::location::SearchQuery {
            text: "a".into(),
            scope: None,
        });
        assert_eq!(columns_for(&results)[1], Column::FoundIn);
        assert_eq!(Column::FoundIn.sort_key(), SortKey::FoundIn);
    }

    #[test]
    fn only_name_fills() {
        assert!(Column::Name.widths().is_none());
        for col in LIST_COLUMNS.iter().skip(1) {
            let (pref, min) = col.widths().unwrap();
            assert!(min <= pref);
        }
    }
}
