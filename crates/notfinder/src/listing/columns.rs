//! List view columns (spec 12 "List view", "Column widths and fitting").
//!
//! Name has no width of its own: it fills what the others leave, but never
//! gets narrower than 180 px. Kind, Date Modified and Size have a preferred
//! width (per listing, changed by dragging the header handles) and shrink
//! proportionally toward their minimums when the pane is narrow. When even
//! the minimums don't fit, the columns overflow and the list scrolls
//! sideways. To add a column, add a variant, give it a row in each `match`,
//! and list it in [`LIST_COLUMNS`].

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
    /// When the file was last opened (Recents, spec 40 F27).
    DateLastOpened,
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

/// Columns of Recents (spec 40 F27).
pub const RECENTS_COLUMNS: [Column; 4] = [
    Column::Name,
    Column::FoundIn,
    Column::DateLastOpened,
    Column::Size,
];

/// The List view columns for a location.
pub fn columns_for(location: &crate::pane::TabLocation) -> &'static [Column] {
    match location {
        crate::pane::TabLocation::SearchResults(_) => &RESULTS_COLUMNS,
        crate::pane::TabLocation::Recents => &RECENTS_COLUMNS,
        _ => &LIST_COLUMNS,
    }
}

/// Name never gets narrower than this.
pub const NAME_MIN_WIDTH: f32 = 180.0;
/// Padding at each end of a row.
pub const ROW_PADDING: f32 = 12.0;
/// No preferred width can be dragged below this.
pub const MIN_PREFERRED: f32 = 50.0;

impl Column {
    pub fn label(self) -> &'static str {
        match self {
            Column::Name => "Name",
            Column::Kind => "Kind",
            Column::DateModified => "Date Modified",
            Column::Size => "Size",
            Column::FoundIn => "Found in",
            Column::DateLastOpened => "Date Last Opened",
        }
    }

    pub fn sort_key(self) -> SortKey {
        match self {
            Column::Name => SortKey::Name,
            Column::Kind => SortKey::Kind,
            Column::DateModified => SortKey::DateModified,
            Column::Size => SortKey::Size,
            Column::FoundIn => SortKey::FoundIn,
            Column::DateLastOpened => SortKey::DateLastOpened,
        }
    }

    /// Preferred and minimum width; `None` for the column that fills.
    pub fn widths(self) -> Option<(f32, f32)> {
        match self {
            Column::Name => None,
            Column::Kind => Some((165.0, 70.0)),
            Column::DateModified | Column::DateLastOpened => Some((185.0, 110.0)),
            Column::Size => Some((90.0, 60.0)),
            Column::FoundIn => Some((240.0, 100.0)),
        }
    }

    pub fn right_aligned(self) -> bool {
        self == Column::Size
    }

    /// Text for a non-name cell. `--` when unknown. Folders and packages
    /// show their total once the background walk has filled it in.
    pub fn text(self, entry: &Entry) -> SharedString {
        match self {
            Column::Name => entry.name.clone().into(),
            Column::Kind => SharedString::from(entry.kind.to_string()),
            Column::DateModified => date_text(entry.modified),
            Column::DateLastOpened => date_text(entry.last_opened),
            Column::Size => match entry.size {
                Some(size) => format::format_size(size).into(),
                None => "--".into(),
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

fn date_text(date: Option<std::time::SystemTime>) -> SharedString {
    date.map(format::format_date)
        .unwrap_or_else(|| "--".into())
        .into()
}

/// Preferred widths of Kind, Date Modified and Size (per listing; not
/// persisted).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColumnWidths {
    pub kind: f32,
    pub date: f32,
    pub size: f32,
}

impl Default for ColumnWidths {
    fn default() -> Self {
        let pref = |c: Column| c.widths().map(|(p, _)| p).unwrap_or(0.0);
        ColumnWidths {
            kind: pref(Column::Kind),
            date: pref(Column::DateModified),
            size: pref(Column::Size),
        }
    }
}

impl ColumnWidths {
    fn as_array(self) -> [f32; 3] {
        [self.kind, self.date, self.size]
    }
}

/// The widths on screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fitted {
    pub name: f32,
    pub kind: f32,
    pub date: f32,
    pub size: f32,
}

impl Column {
    /// The slot a column fills: 0 Name, 1 Kind (or Found in), 2 the date,
    /// 3 Size. Results tabs and Recents swap columns within a slot.
    fn slot(self) -> usize {
        match self {
            Column::Name => 0,
            Column::Kind | Column::FoundIn => 1,
            Column::DateModified | Column::DateLastOpened => 2,
            Column::Size => 3,
        }
    }
}

impl Fitted {
    pub fn width(&self, column: Column) -> f32 {
        [self.name, self.kind, self.date, self.size][column.slot()]
    }

    /// Width of a whole row, padding included.
    pub fn row_width(&self) -> f32 {
        self.name + self.kind + self.date + self.size + 2.0 * ROW_PADDING
    }

    /// X of a column's right edge within a row (padding included).
    pub fn right_edge(&self, column: Column) -> f32 {
        LIST_COLUMNS[..=column.slot()]
            .iter()
            .fold(ROW_PADDING, |x, &c| x + self.width(c))
    }

    pub fn widths(&self) -> ColumnWidths {
        ColumnWidths {
            kind: self.kind,
            date: self.date,
            size: self.size,
        }
    }
}

/// The narrowest row in which every column gets its preferred width.
pub fn unsqueezed_width(preferred: ColumnWidths) -> f32 {
    preferred.as_array().iter().sum::<f32>() + NAME_MIN_WIDTH + 2.0 * ROW_PADDING
}

/// Fit the columns into a row `row_width` wide (padding included).
pub fn fit(preferred: ColumnWidths, row_width: f32) -> Fitted {
    let available = (row_width - 2.0 * ROW_PADDING).max(0.0);
    let pref = preferred.as_array();
    let mins = [Column::Kind, Column::DateModified, Column::Size]
        .map(|c| c.widths().map(|(_, m)| m).unwrap_or(0.0));
    // A minimum never exceeds the preferred width.
    let mins: [f32; 3] = std::array::from_fn(|i| mins[i].min(pref[i]));
    let sum_pref: f32 = pref.iter().sum();
    let widths = if available - sum_pref >= NAME_MIN_WIDTH {
        pref
    } else {
        let needed = sum_pref + NAME_MIN_WIDTH - available;
        let shrinkable: f32 = (0..3).map(|i| pref[i] - mins[i]).sum();
        if shrinkable > 0.0 && needed <= shrinkable {
            let ratio = needed / shrinkable;
            std::array::from_fn(|i| pref[i] - (pref[i] - mins[i]) * ratio)
        } else {
            mins
        }
    };
    let rest: f32 = widths.iter().sum();
    Fitted {
        name: (available - rest).max(NAME_MIN_WIDTH),
        kind: widths[0],
        date: widths[1],
        size: widths[2],
    }
}

/// New preferred widths after dragging the right edge of `column` by `dx`
/// pixels, starting from the widths on screen (so a squeezed column doesn't
/// jump).
pub fn resize(start: Fitted, column: Column, dx: f32) -> ColumnWidths {
    let mut w = start.widths();
    // Name can give up space down to its minimum.
    let name_slack = (start.name - NAME_MIN_WIDTH).max(0.0);
    match column {
        // Name trades width with Kind.
        Column::Name => {
            w.kind = (start.kind - dx).clamp(MIN_PREFERRED, start.kind + name_slack);
        }
        // The boundary follows the pointer: the column grows and its right
        // neighbour shrinks by the same amount.
        Column::Kind | Column::FoundIn => {
            let dx = dx.clamp(MIN_PREFERRED - start.kind, start.date - MIN_PREFERRED);
            w.kind = start.kind + dx;
            w.date = start.date - dx;
        }
        Column::DateModified | Column::DateLastOpened => {
            let dx = dx.clamp(MIN_PREFERRED - start.date, start.size - MIN_PREFERRED);
            w.date = start.date + dx;
            w.size = start.size - dx;
        }
        // The last column: dragging left widens it (Name gives up space).
        Column::Size => {
            w.size = (start.size - dx).clamp(MIN_PREFERRED, start.size + name_slack);
        }
    }
    w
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
        let mut dir = Entry::synthetic("Docs", true);
        assert_eq!(Column::Size.text(&dir), "--");
        assert_eq!(Column::Kind.text(&dir), "Directory");
        dir.size = Some(0);
        assert_eq!(Column::Size.text(&dir), "0 B");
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

    #[test]
    fn wide_panes_use_preferred_widths() {
        let f = fit(ColumnWidths::default(), 1000.0);
        assert_eq!((f.kind, f.date, f.size), (165.0, 185.0, 90.0));
        assert_eq!(f.name, 1000.0 - 24.0 - 440.0);
        assert_eq!(f.row_width(), 1000.0);
    }

    #[test]
    fn narrow_panes_shrink_proportionally_until_name_fits() {
        // 440 preferred + 180 name + 24 padding = 644 needed; give 600.
        let f = fit(ColumnWidths::default(), 600.0);
        assert!((f.name - 180.0).abs() < 0.01);
        assert!((f.row_width() - 600.0).abs() < 0.01);
        // Shrunk by 44 in proportion to (pref - min): 95, 75, 30 of 200.
        assert!((f.kind - (165.0 - 44.0 * 95.0 / 200.0)).abs() < 0.01);
        assert!((f.size - (90.0 - 44.0 * 30.0 / 200.0)).abs() < 0.01);
    }

    #[test]
    fn very_narrow_panes_overflow_at_minimums() {
        let f = fit(ColumnWidths::default(), 300.0);
        assert_eq!((f.name, f.kind, f.date, f.size), (180.0, 70.0, 110.0, 60.0));
        assert!(f.row_width() > 300.0);
    }

    #[test]
    fn minimum_is_never_above_preferred() {
        let w = ColumnWidths {
            kind: 50.0,
            date: 185.0,
            size: 90.0,
        };
        let f = fit(w, 300.0);
        assert_eq!(f.kind, 50.0);
    }

    #[test]
    fn resizing_edges() {
        let start = fit(ColumnWidths::default(), 1000.0);
        // Name's edge: dragging right narrows Kind.
        assert_eq!(resize(start, Column::Name, 20.0).kind, 145.0);
        assert_eq!(resize(start, Column::Name, 500.0).kind, MIN_PREFERRED);
        // Kind's edge: Kind grows, Date shrinks by the same amount.
        let w = resize(start, Column::Kind, 30.0);
        assert_eq!((w.kind, w.date, w.size), (195.0, 155.0, 90.0));
        let w = resize(start, Column::Kind, 1000.0);
        assert_eq!((w.kind + w.date, w.date), (350.0, MIN_PREFERRED));
        // Date's edge trades with Size.
        let w = resize(start, Column::DateModified, -10.0);
        assert_eq!((w.date, w.size), (175.0, 100.0));
        // Size's edge: dragging left widens Size.
        assert_eq!(resize(start, Column::Size, -40.0).size, 130.0);
        assert_eq!(resize(start, Column::Size, 80.0).size, MIN_PREFERRED);
    }

    #[test]
    fn unsqueezed_rows_keep_preferred_widths() {
        let w = ColumnWidths::default();
        let f = fit(w, unsqueezed_width(w));
        assert_eq!(
            (f.kind, f.date, f.size, f.name),
            (165.0, 185.0, 90.0, 180.0)
        );
    }

    #[test]
    fn edges() {
        let f = fit(ColumnWidths::default(), 1000.0);
        assert_eq!(f.right_edge(Column::Name), 12.0 + f.name);
        assert_eq!(f.right_edge(Column::Size), 1000.0 - 12.0);
        // Swapped columns use the edge of their slot.
        assert_eq!(f.right_edge(Column::FoundIn), f.right_edge(Column::Kind));
        assert_eq!(
            f.right_edge(Column::DateLastOpened),
            f.right_edge(Column::DateModified)
        );
    }

    #[test]
    fn recents_shows_the_date_last_opened() {
        let mut file = Entry::synthetic("a.txt", false);
        assert_eq!(Column::DateLastOpened.text(&file), "--");
        file.last_opened = Some(std::time::SystemTime::now());
        assert_ne!(Column::DateLastOpened.text(&file), "--");
        let columns = columns_for(&crate::pane::TabLocation::Recents);
        assert_eq!(columns[1], Column::FoundIn);
        assert_eq!(columns[2], Column::DateLastOpened);
        assert_eq!(Column::DateLastOpened.sort_key(), SortKey::DateLastOpened);
    }
}
