//! List view columns (spec 12 "List view", "Column widths and fitting").
//!
//! Name has no width of its own: it fills what the others leave, but never
//! gets narrower than 180 px. Kind, Date Modified, Size and the optional
//! columns (spec 40 F30: Date Created, Date Added, Date Taken, Dimensions,
//! Duration, Pages; F38: Tags) have a preferred width (per listing, changed by dragging the
//! header handles) and shrink proportionally toward their minimums when the
//! pane is narrow. When even the minimums don't fit, the columns overflow
//! and the list scrolls sideways. So they do when the user drags a column
//! wider than the pane has room for; Name then keeps its width, too. The
//! user can put the columns in another order (spec 40 F36, `header_order.rs`), so Name can be anywhere in the
//! row. To add a column, add a variant, give it a row in each `match` and a
//! width slot, and list it in [`LIST_COLUMNS`] or [`OPTIONAL_COLUMNS`].

use gpui::SharedString;
use nf_core::{format, Entry, SortKey};
use nf_i18n::tr;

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
    /// The optional columns (spec 40 F30), turned on from the header's
    /// right-click menu.
    DateCreated,
    /// When the item came into its folder.
    DateAdded,
    DateTaken,
    Dimensions,
    Duration,
    Pages,
    /// The names of the Finder tags (spec 40 F38).
    Tags,
}

/// Columns of the List view, left to right unless the user moved them.
pub const LIST_COLUMNS: [Column; 4] = [
    Column::Name,
    Column::Kind,
    Column::DateModified,
    Column::Size,
];

/// Columns of a search results tab (spec 40 F19) and a Smart Folder (F43).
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

/// The optional columns, in the order they follow Size (spec 40 F30).
pub const OPTIONAL_COLUMNS: [Column; 7] = [
    Column::DateCreated,
    Column::DateAdded,
    Column::DateTaken,
    Column::Dimensions,
    Column::Duration,
    Column::Pages,
    Column::Tags,
];

/// The List view columns for a location with the optional columns in
/// `optional` turned on, in the default order: Name, Kind (or Found in),
/// the date, Size, then the optional ones.
pub fn columns_for(location: &crate::pane::TabLocation, optional: &[Column]) -> Vec<Column> {
    let base: &[Column] = match location {
        crate::pane::TabLocation::SearchResults(_) | crate::pane::TabLocation::SmartFolder(_) => {
            &RESULTS_COLUMNS
        }
        crate::pane::TabLocation::Recents => &RECENTS_COLUMNS,
        _ => &LIST_COLUMNS,
    };
    let mut columns = base.to_vec();
    columns.extend(OPTIONAL_COLUMNS.iter().filter(|c| optional.contains(c)));
    columns
}

/// The columns while two folders are compared, in a pane `width` px wide
/// (0: not measured yet): what the files are compared by. The results are
/// between the lists, so a narrow pane leaves out what doesn't fit.
pub fn compared_columns(width: f32) -> Vec<Column> {
    let with_size = COMPARED_NAME_MIN + 60.0 + 2.0 * ROW_PADDING;
    let mut columns = vec![Column::Name];
    if width <= 0.0 || width >= with_size + COMPARED_DATE_MIN {
        columns.push(Column::DateModified);
    }
    if width <= 0.0 || width >= with_size {
        columns.push(Column::Size);
    }
    columns
}

/// The widths of [`compared_columns`]: they always fit, without a
/// scrollbar.
pub fn fit_compared(preferred: ColumnWidths, columns: Vec<Column>, width: f32) -> Fitted {
    let available = (width - 2.0 * ROW_PADDING).max(0.0);
    let name_min = COMPARED_NAME_MIN.min(available);
    Fitted {
        scrolls: false,
        ..squeeze(preferred, columns, width, name_min)
    }
}

/// The optional columns named in the preferences (`listing.columns`);
/// unknown names are skipped.
pub fn optional_from_ids(ids: &[String]) -> Vec<Column> {
    OPTIONAL_COLUMNS
        .into_iter()
        .filter(|c| ids.iter().any(|id| c.id() == id))
        .collect()
}

/// Name never gets narrower than this.
pub const NAME_MIN_WIDTH: f32 = 180.0;
/// While two folders are compared, there is less room, and dates and sizes
/// are what it is about: Name gives way first (spec 44).
const COMPARED_NAME_MIN: f32 = 146.0;
/// Room for a whole date, below which it is left out while comparing.
const COMPARED_DATE_MIN: f32 = 140.0;
/// Padding at each end of a row.
pub const ROW_PADDING: f32 = 12.0;
/// No preferred width can be dragged below this.
pub const MIN_PREFERRED: f32 = 50.0;
/// Columns that are wider than the pane by less than this fit.
const OVERFLOW_MIN: f32 = 0.5;
/// Width slots: every column but Name has one; columns that stand in for
/// each other (Kind and Found in, the two dates) share theirs.
pub const SLOTS: usize = 10;

impl Column {
    pub fn label(self) -> &'static str {
        match self {
            Column::Name => tr("Name"),
            Column::Kind => tr("Kind"),
            Column::DateModified => tr("Date Modified"),
            Column::Size => tr("Size"),
            Column::FoundIn => tr("Found in"),
            Column::DateLastOpened => tr("Date Last Opened"),
            Column::DateCreated => tr("Date Created"),
            Column::DateAdded => tr("Date Added"),
            Column::DateTaken => tr("Date Taken"),
            Column::Dimensions => tr("Dimensions"),
            Column::Duration => tr("Duration"),
            Column::Pages => tr("Pages"),
            Column::Tags => tr("Tags"),
        }
    }

    /// The name the column is stored under in the preferences. Columns that
    /// stand in for each other share it, as they share their width: a moved
    /// Kind column moves Found in too.
    pub fn id(self) -> &'static str {
        match self {
            Column::Name => "name",
            Column::Kind | Column::FoundIn => "kind",
            Column::DateModified | Column::DateLastOpened => "date_modified",
            Column::Size => "size",
            Column::DateCreated => "date_created",
            Column::DateAdded => "date_added",
            Column::DateTaken => "date_taken",
            Column::Dimensions => "dimensions",
            Column::Duration => "duration",
            Column::Pages => "pages",
            Column::Tags => "tags",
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
            Column::DateCreated => SortKey::DateCreated,
            Column::DateAdded => SortKey::DateAdded,
            Column::DateTaken => SortKey::DateTaken,
            Column::Dimensions => SortKey::Dimensions,
            Column::Duration => SortKey::Duration,
            Column::Pages => SortKey::Pages,
            Column::Tags => SortKey::Tags,
        }
    }

    /// Whether the column shows file metadata read on demand
    /// (`listing/media.rs`).
    pub fn is_media(self) -> bool {
        matches!(
            self,
            Column::DateTaken | Column::Dimensions | Column::Duration | Column::Pages
        )
    }

    /// Preferred and minimum width; `None` for the column that fills.
    pub fn widths(self) -> Option<(f32, f32)> {
        match self {
            Column::Name => None,
            Column::Kind => Some((165.0, 70.0)),
            Column::DateModified
            | Column::DateLastOpened
            | Column::DateCreated
            | Column::DateAdded
            | Column::DateTaken => Some((185.0, 110.0)),
            Column::Size => Some((90.0, 60.0)),
            Column::FoundIn => Some((240.0, 100.0)),
            Column::Dimensions => Some((110.0, 70.0)),
            Column::Duration => Some((80.0, 55.0)),
            Column::Pages => Some((60.0, 45.0)),
            Column::Tags => Some((140.0, 60.0)),
        }
    }

    pub fn right_aligned(self) -> bool {
        matches!(
            self,
            Column::Size | Column::Dimensions | Column::Duration | Column::Pages
        )
    }

    /// Text for a non-name cell. `--` when unknown. Folders and packages
    /// show their total once the background walk has filled it in.
    pub fn text(self, entry: &Entry) -> SharedString {
        let media = entry.media.as_deref();
        let or_dash =
            |text: Option<String>| -> SharedString { text.unwrap_or_else(|| "--".into()).into() };
        match self {
            Column::Name => entry.name.clone().into(),
            Column::Kind => SharedString::from(entry.kind.to_string()),
            Column::DateModified => date_text(entry.modified),
            Column::DateLastOpened => date_text(entry.last_opened),
            Column::DateCreated => date_text(entry.created),
            Column::DateAdded => date_text(entry.added),
            Column::DateTaken => date_text(media.and_then(|m| m.taken)),
            Column::Dimensions => or_dash(media.and_then(|m| m.dimensions_text())),
            Column::Duration => or_dash(media.and_then(|m| m.duration_text())),
            Column::Pages => or_dash(media.and_then(|m| m.pages).map(|p| p.to_string())),
            Column::Tags => or_dash((!entry.tags.is_empty()).then(|| {
                let names: Vec<&str> = entry.tags.iter().map(|t| t.name.as_str()).collect();
                names.join(", ")
            })),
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

    /// The width slot of every column but Name.
    fn slot(self) -> Option<usize> {
        match self {
            Column::Name => None,
            Column::Kind | Column::FoundIn => Some(0),
            Column::DateModified | Column::DateLastOpened => Some(1),
            Column::Size => Some(2),
            Column::DateCreated => Some(3),
            Column::DateAdded => Some(4),
            Column::DateTaken => Some(5),
            Column::Dimensions => Some(6),
            Column::Duration => Some(7),
            Column::Pages => Some(8),
            Column::Tags => Some(9),
        }
    }
}

/// The column whose widths a slot starts from (Kind for Kind and Found in,
/// Date Modified for both dates).
const SLOT_COLUMNS: [Column; SLOTS] = [
    Column::Kind,
    Column::DateModified,
    Column::Size,
    Column::DateCreated,
    Column::DateAdded,
    Column::DateTaken,
    Column::Dimensions,
    Column::Duration,
    Column::Pages,
    Column::Tags,
];

fn slot_widths(slot: usize) -> (f32, f32) {
    SLOT_COLUMNS[slot]
        .widths()
        .unwrap_or((MIN_PREFERRED, MIN_PREFERRED))
}

fn date_text(date: Option<std::time::SystemTime>) -> SharedString {
    date.map(format::format_date)
        .unwrap_or_else(|| "--".into())
        .into()
}

/// Preferred widths of the columns (per listing; not persisted).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColumnWidths {
    slots: [f32; SLOTS],
    /// Name fills what the others leave, unless the user made the columns
    /// wider than the pane: then it keeps at least this width, and the
    /// others keep theirs.
    name: Option<f32>,
}

impl Default for ColumnWidths {
    fn default() -> Self {
        ColumnWidths {
            slots: std::array::from_fn(|i| slot_widths(i).0),
            name: None,
        }
    }
}

impl ColumnWidths {
    /// The preferred width of `column` (0 for Name).
    #[cfg(test)]
    pub fn get(&self, column: Column) -> f32 {
        column.slot().map(|s| self.slots[s]).unwrap_or(0.0)
    }

    /// The same widths with `column` set to `width`.
    #[cfg(test)]
    pub fn with(mut self, column: Column, width: f32) -> Self {
        if let Some(slot) = column.slot() {
            self.slots[slot] = width;
        }
        self
    }
}

/// The columns and widths on screen. Slots not shown keep their preferred
/// width, so resizing never loses it.
#[derive(Clone, Debug, PartialEq)]
pub struct Fitted {
    /// The shown columns, left to right.
    columns: Vec<Column>,
    pub name: f32,
    slots: [f32; SLOTS],
    /// The width Name keeps, see [`ColumnWidths`].
    own_name: Option<f32>,
    /// The width of the pane.
    pane: f32,
    /// Whether the columns may get wider than the pane.
    scrolls: bool,
    /// Empty space at the end of the row, see [`Fitted::hold`].
    spare: f32,
}

impl Fitted {
    pub fn columns(&self) -> &[Column] {
        &self.columns
    }

    pub fn width(&self, column: Column) -> f32 {
        match column.slot() {
            Some(slot) => self.slots[slot],
            None => self.name,
        }
    }

    /// Width of a whole row, padding included.
    pub fn row_width(&self) -> f32 {
        self.edge(self.columns.len()) + self.end_padding()
    }

    /// Padding after the last column.
    pub fn end_padding(&self) -> f32 {
        ROW_PADDING + self.spare
    }

    /// The same columns in a row at least as wide as that of `start`, where
    /// a drag began. A list that is scrolled to its end stays there while a
    /// column gets narrower, so the edge doesn't slip from the pointer.
    pub fn hold(mut self, start: &Fitted) -> Self {
        self.spare = (start.row_width() - self.row_width()).max(0.0);
        self
    }

    /// X within a row (padding included) of the edge before the column at
    /// `index`, or of the last column's right edge.
    pub fn edge(&self, index: usize) -> f32 {
        let before = self.columns.iter().take(index);
        ROW_PADDING + before.map(|&c| self.width(c)).sum::<f32>()
    }

    /// Whether the row starts with Name, as it does by default.
    pub fn name_is_first(&self) -> bool {
        self.columns.first() == Some(&Column::Name)
    }

    /// Left and right edge of the Name column within a row.
    pub fn name_span(&self) -> std::ops::Range<f32> {
        let index = self.columns.iter().position(|&c| c == Column::Name);
        let left = self.edge(index.unwrap_or(0));
        left..left + self.name
    }

    fn widen(&mut self, column: Column, dx: f32) {
        match column.slot() {
            Some(slot) => self.slots[slot] += dx,
            None => self.name += dx,
        }
    }

    pub fn widths(&self) -> ColumnWidths {
        ColumnWidths {
            slots: self.slots,
            name: self.own_name,
        }
    }
}

/// The slots of `columns`.
fn slots_of(columns: &[Column]) -> impl Iterator<Item = usize> + Clone + '_ {
    columns.iter().filter_map(|c| c.slot())
}

/// The narrowest row in which each of `columns` gets its preferred width.
pub fn unsqueezed_width(preferred: ColumnWidths, columns: &[Column]) -> f32 {
    let sum: f32 = slots_of(columns).map(|s| preferred.slots[s]).sum();
    sum + preferred.name.unwrap_or(NAME_MIN_WIDTH) + 2.0 * ROW_PADDING
}

/// Fit `columns` into a row `row_width` wide (padding included): preferred
/// widths while Name keeps its minimum, else every column shrinks in
/// proportion toward its minimum, then the row overflows. Columns that the
/// user made wider than the pane don't shrink.
pub fn fit(preferred: ColumnWidths, columns: Vec<Column>, row_width: f32) -> Fitted {
    let mut fitted = squeeze(preferred, columns, row_width, NAME_MIN_WIDTH);
    if let Some(name) = preferred.name {
        fitted.slots = preferred.slots;
        let others: f32 = slots_of(&fitted.columns).map(|i| fitted.slots[i]).sum();
        fitted.name = (row_width - 2.0 * ROW_PADDING - others).max(name);
    }
    fitted
}

/// The widths while Name has none of its own, but at least `name_min`.
fn squeeze(preferred: ColumnWidths, columns: Vec<Column>, row_width: f32, name_min: f32) -> Fitted {
    let available = (row_width - 2.0 * ROW_PADDING).max(0.0);
    let pref = preferred.slots;
    // A minimum never exceeds the preferred width.
    let mins: [f32; SLOTS] = std::array::from_fn(|i| slot_widths(i).1.min(pref[i]));
    let shown = slots_of(&columns);
    let sum_pref: f32 = shown.clone().map(|i| pref[i]).sum();
    let mut slots = pref;
    if available - sum_pref < name_min {
        let needed = sum_pref + name_min - available;
        let shrinkable: f32 = shown.clone().map(|i| pref[i] - mins[i]).sum();
        for i in shown.clone() {
            slots[i] = if shrinkable > 0.0 && needed <= shrinkable {
                pref[i] - (pref[i] - mins[i]) * (needed / shrinkable)
            } else {
                mins[i]
            };
        }
    }
    let rest: f32 = shown.map(|i| slots[i]).sum();
    Fitted {
        name: (available - rest).max(name_min),
        slots,
        columns,
        own_name: preferred.name,
        pane: row_width,
        scrolls: true,
        spare: 0.0,
    }
}

/// New preferred widths after dragging the right edge of `column` by `dx`
/// pixels, starting from the widths on screen (so a squeezed column doesn't
/// jump).
///
/// While everything fits, the column after the edge makes up for it. Once it
/// has nothing left to give, the columns after the edge are pushed out of
/// view. While the columns are wider than the pane, only `column` changes,
/// until everything fits again.
pub fn resize(start: &Fitted, column: Column, dx: f32) -> ColumnWidths {
    let Some(at) = start.columns.iter().position(|&c| c == column) else {
        return start.widths();
    };
    let hidden = (start.row_width() - start.pane).max(0.0);
    let overflows = start.scrolls && hidden > OVERFLOW_MIN;
    let hidden = if overflows { hidden } else { 0.0 };
    let next = start.columns.get(at + 1).copied();
    // Name fills the row, also when the edge is the end of it.
    let other = next.or((column != Column::Name).then_some(Column::Name));
    // The end of a row that fits stays where it is: dragging it left widens
    // the last column.
    let pinned = !overflows && next.is_none() && column != Column::Name;
    let dx = if pinned { -dx } else { dx };
    // What a column can give up.
    let slack = |c: Column| {
        let min = match c {
            Column::Name => NAME_MIN_WIDTH,
            _ => MIN_PREFERRED,
        };
        (start.width(c) - min).max(0.0)
    };
    let (change, other_change) = if dx > 0.0 {
        let given = match other {
            Some(other) if !overflows => dx.min(slack(other)),
            _ => 0.0,
        };
        let pushes = start.scrolls && !pinned;
        (if pushes { dx } else { given }, -given)
    } else {
        let less = (-dx).min(slack(column));
        match other {
            Some(_) => (-less, (less - hidden).max(0.0)),
            None => (-less.min(hidden), 0.0),
        }
    };
    let mut new = start.clone();
    new.widen(column, change);
    if let Some(other) = other {
        new.widen(other, other_change);
    }
    if start.scrolls {
        let fits = new.row_width() - new.pane <= OVERFLOW_MIN;
        new.own_name = (!fits).then_some(new.name);
    }
    new.widths()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    /// The plain List view: Kind, Date Modified, Size.
    fn base() -> Vec<Column> {
        LIST_COLUMNS.to_vec()
    }

    fn widths(f: &Fitted) -> (f32, f32, f32) {
        (
            f.width(Column::Kind),
            f.width(Column::DateModified),
            f.width(Column::Size),
        )
    }

    fn triple(w: ColumnWidths) -> (f32, f32, f32) {
        (
            w.get(Column::Kind),
            w.get(Column::DateModified),
            w.get(Column::Size),
        )
    }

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

    /// The panes of a 700 px window, of the default one, and of a wide one.
    #[test]
    fn compared_folders_leave_out_what_does_not_fit() {
        use Column::{DateModified, Name, Size};
        for (width, columns) in [
            (0.0, vec![Name, DateModified, Size]),
            (170.0, vec![Name]),
            (240.0, vec![Name, Size]),
            (400.0, vec![Name, DateModified, Size]),
        ] {
            assert_eq!(compared_columns(width), columns, "{width}");
        }
        for width in (160..900).step_by(10).map(|w| w as f32) {
            let columns = compared_columns(width);
            let fitted = fit_compared(ColumnWidths::default(), columns, width);
            assert!(fitted.row_width() <= width + 0.01, "{width}: no scrollbar");
        }
        let default = compared_columns(400.0);
        let fitted = fit_compared(ColumnWidths::default(), default, 400.0);
        assert!(fitted.width(DateModified) >= COMPARED_DATE_MIN);
    }

    #[test]
    fn media_cells() {
        let mut clip = Entry::synthetic("clip.mov", false);
        for column in OPTIONAL_COLUMNS {
            assert_eq!(column.text(&clip), "--", "{column:?}");
        }
        clip.media = Some(Arc::new(nf_core::media::MediaMeta {
            width: Some(1920),
            height: Some(1080),
            duration_ms: Some(65_000),
            pages: None,
            taken: Some(std::time::SystemTime::now()),
        }));
        assert_eq!(Column::Dimensions.text(&clip), "1920 × 1080");
        assert_eq!(Column::Duration.text(&clip), "1:05");
        assert_eq!(Column::Pages.text(&clip), "--");
        assert_ne!(Column::DateTaken.text(&clip), "--");
        assert!(Column::Duration.is_media() && !Column::DateCreated.is_media());
        assert_eq!(Column::Dimensions.sort_key(), SortKey::Dimensions);
    }

    #[test]
    fn the_date_added_column() {
        let mut file = Entry::synthetic("a.txt", false);
        file.added = Some(std::time::SystemTime::now());
        assert_ne!(Column::DateAdded.text(&file), "--");
        assert_eq!(Column::DateCreated.text(&file), "--");
        assert_eq!(Column::DateAdded.sort_key(), SortKey::DateAdded);
        // Every listing has it: nothing to read on demand.
        assert!(!Column::DateAdded.is_media());
        // Each width slot belongs to the column it starts from.
        for (slot, column) in SLOT_COLUMNS.iter().enumerate() {
            assert_eq!(column.slot(), Some(slot), "{column:?}");
        }
    }

    #[test]
    fn the_tags_column_lists_the_names() {
        use nf_core::tags::Tag;
        let mut file = Entry::synthetic("a.txt", false);
        file.tags = vec![Tag::new("Red", 6), Tag::new("Client A", 0)];
        assert_eq!(Column::Tags.text(&file), "Red, Client A");
        assert_eq!(Column::Tags.sort_key(), SortKey::Tags);
        // Every listing has them: nothing to read on demand.
        assert!(!Column::Tags.is_media() && !Column::Tags.right_aligned());
    }

    #[test]
    fn optional_columns_follow_size_in_their_order() {
        let folder = crate::pane::TabLocation::local("/tmp");
        assert_eq!(columns_for(&folder, &[]), LIST_COLUMNS.to_vec());
        let ids = vec!["pages".to_string(), "bogus".into(), "date_taken".into()];
        let optional = optional_from_ids(&ids);
        assert_eq!(optional, vec![Column::DateTaken, Column::Pages]);
        let columns = columns_for(&folder, &optional);
        assert_eq!(
            columns,
            vec![
                Column::Name,
                Column::Kind,
                Column::DateModified,
                Column::Size,
                Column::DateTaken,
                Column::Pages
            ]
        );
        for column in OPTIONAL_COLUMNS {
            assert_eq!(optional_from_ids(&[column.id().into()]), vec![column]);
        }
        // The columns that are always shown aren't optional.
        assert_eq!(optional_from_ids(&["kind".into(), "name".into()]), vec![]);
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
            find: None,
        });
        assert_eq!(columns_for(&results, &[])[1], Column::FoundIn);
        assert_eq!(Column::FoundIn.sort_key(), SortKey::FoundIn);
    }

    #[test]
    fn only_name_fills() {
        assert!(Column::Name.widths().is_none());
        for col in LIST_COLUMNS.iter().skip(1).chain(&OPTIONAL_COLUMNS) {
            let (pref, min) = col.widths().unwrap();
            assert!(min <= pref);
        }
    }

    #[test]
    fn wide_panes_use_preferred_widths() {
        let f = fit(ColumnWidths::default(), base(), 1000.0);
        assert_eq!(widths(&f), (165.0, 185.0, 90.0));
        assert_eq!(f.name, 1000.0 - 24.0 - 440.0);
        assert_eq!(f.row_width(), 1000.0);
    }

    #[test]
    fn narrow_panes_shrink_proportionally_until_name_fits() {
        // 440 preferred + 180 name + 24 padding = 644 needed; give 600.
        let f = fit(ColumnWidths::default(), base(), 600.0);
        assert!((f.name - 180.0).abs() < 0.01);
        assert!((f.row_width() - 600.0).abs() < 0.01);
        // Shrunk by 44 in proportion to (pref - min): 95, 75, 30 of 200.
        let (kind, _, size) = widths(&f);
        assert!((kind - (165.0 - 44.0 * 95.0 / 200.0)).abs() < 0.01);
        assert!((size - (90.0 - 44.0 * 30.0 / 200.0)).abs() < 0.01);
    }

    #[test]
    fn very_narrow_panes_overflow_at_minimums() {
        let f = fit(ColumnWidths::default(), base(), 300.0);
        assert_eq!(f.name, 180.0);
        assert_eq!(widths(&f), (70.0, 110.0, 60.0));
        assert!(f.row_width() > 300.0);
    }

    #[test]
    fn minimum_is_never_above_preferred() {
        let w = ColumnWidths::default().with(Column::Kind, 50.0);
        let f = fit(w, base(), 300.0);
        assert_eq!(f.width(Column::Kind), 50.0);
    }

    #[test]
    fn resizing_edges() {
        let start = fit(ColumnWidths::default(), base(), 1000.0);
        // Name's edge: dragging right narrows Kind.
        assert_eq!(resize(&start, Column::Name, 20.0).get(Column::Kind), 145.0);
        assert_eq!(
            resize(&start, Column::Name, 500.0).get(Column::Kind),
            MIN_PREFERRED
        );
        // Kind's edge: Kind grows, Date shrinks by the same amount.
        assert_eq!(
            triple(resize(&start, Column::Kind, 30.0)),
            (195.0, 155.0, 90.0)
        );
        let (kind, date, _) = triple(resize(&start, Column::Kind, 135.0));
        assert_eq!((kind, date), (300.0, MIN_PREFERRED));
        // Date's edge trades with Size.
        let (_, date, size) = triple(resize(&start, Column::DateModified, -10.0));
        assert_eq!((date, size), (175.0, 100.0));
        // Size's edge: dragging left widens Size.
        assert_eq!(resize(&start, Column::Size, -40.0).get(Column::Size), 130.0);
        assert_eq!(
            resize(&start, Column::Size, 80.0).get(Column::Size),
            MIN_PREFERRED
        );
    }

    #[test]
    fn optional_columns_take_part_in_fitting_and_resizing() {
        let columns = columns_for(
            &crate::pane::TabLocation::local("/tmp"),
            &[Column::Dimensions, Column::Duration],
        );
        let w = ColumnWidths::default();
        assert_eq!(
            unsqueezed_width(w, &columns),
            440.0 + 110.0 + 80.0 + 180.0 + 24.0
        );
        let f = fit(w, columns, 1200.0);
        assert_eq!(f.width(Column::Dimensions), 110.0);
        assert_eq!(f.edge(6), 1200.0 - 12.0);
        // Size is no longer last: its edge trades with Dimensions.
        let r = resize(&f, Column::Size, 10.0);
        assert_eq!(
            (r.get(Column::Size), r.get(Column::Dimensions)),
            (100.0, 100.0)
        );
        // Duration is last now: dragging left widens it.
        assert_eq!(
            resize(&f, Column::Duration, -20.0).get(Column::Duration),
            100.0
        );
        // A hidden column keeps its preferred width through a resize.
        assert_eq!(r.get(Column::Pages), 60.0);
    }

    #[test]
    fn unsqueezed_rows_keep_preferred_widths() {
        let w = ColumnWidths::default();
        let f = fit(w, base(), unsqueezed_width(w, &base()));
        assert_eq!(widths(&f), (165.0, 185.0, 90.0));
        assert_eq!(f.name, 180.0);
    }

    #[test]
    fn edges() {
        let f = fit(ColumnWidths::default(), base(), 1000.0);
        assert_eq!(f.edge(0), 12.0);
        assert_eq!(f.edge(1), 12.0 + f.name);
        assert_eq!(f.edge(4), 1000.0 - 12.0);
        assert!(f.name_is_first());
        assert_eq!(f.name_span(), 12.0..12.0 + f.name);
        // Columns that stand in for each other share their width.
        assert_eq!(f.width(Column::FoundIn), f.width(Column::Kind));
        assert_eq!(
            f.width(Column::DateLastOpened),
            f.width(Column::DateModified)
        );
    }

    #[test]
    fn name_fills_wherever_it_is() {
        let columns = vec![
            Column::Size,
            Column::Name,
            Column::Kind,
            Column::DateModified,
        ];
        let f = fit(ColumnWidths::default(), columns, 1000.0);
        assert_eq!(widths(&f), (165.0, 185.0, 90.0));
        assert_eq!((f.name, f.row_width()), (536.0, 1000.0));
        assert!(!f.name_is_first());
        assert_eq!(f.name_span(), 102.0..638.0);
        // The edge left of Name: Size grows, Name gives up the space.
        assert_eq!(resize(&f, Column::Size, 30.0).get(Column::Size), 120.0);
        let all = 536.0 - NAME_MIN_WIDTH;
        let wide = resize(&f, Column::Size, all);
        assert_eq!((wide.get(Column::Size), wide.name), (90.0 + all, None));
        // Name has nothing left to give: the rest is pushed out of view.
        let wider = resize(&f, Column::Size, all + 50.0);
        assert_eq!(wider.get(Column::Size), 90.0 + all + 50.0);
        assert_eq!(wider.name, Some(NAME_MIN_WIDTH));
        // Name's right edge trades with Kind, its neighbour now.
        assert_eq!(triple(resize(&f, Column::Name, 20.0)), (145.0, 185.0, 90.0));
        // Date Modified is last: dragging left widens it.
        assert_eq!(
            triple(resize(&f, Column::DateModified, -15.0)),
            (165.0, 200.0, 90.0)
        );
    }

    #[test]
    fn name_at_the_end_of_a_row_only_gets_wider_than_the_pane() {
        let columns = vec![Column::Kind, Column::Name];
        let f = fit(ColumnWidths::default(), columns.clone(), 1000.0);
        // Name fills the row: there is nothing to make it narrower for.
        assert_eq!(resize(&f, Column::Name, -50.0), ColumnWidths::default());
        // A column that isn't shown has no edge.
        assert_eq!(resize(&f, Column::Size, 50.0), ColumnWidths::default());
        let wide = fit(resize(&f, Column::Name, 70.0), columns.clone(), 1000.0);
        assert_eq!((wide.name, wide.row_width()), (f.name + 70.0, 1070.0));
        let back = fit(resize(&wide, Column::Name, -200.0), columns, 1000.0);
        assert_eq!(back, f);
    }

    /// Issue #161: a small window with long file names, where Name could not
    /// get wider once Kind was at its minimum.
    #[test]
    fn name_pushes_the_other_columns_out_of_view() {
        const PANE: f32 = 465.0;
        let drag = |f: &Fitted, column, dx| fit(resize(f, column, dx), base(), PANE);
        let start = fit(ColumnWidths::default(), base(), PANE);
        assert!(start.row_width() <= PANE + 0.01);
        let (kind, date, size) = widths(&start);

        // First Kind gives up its space, and everything stays in view.
        let given = kind - MIN_PREFERRED;
        let traded = drag(&start, Column::Name, given);
        assert!((traded.name - (start.name + given)).abs() < 0.01);
        assert!((traded.row_width() - PANE).abs() < 0.01);

        // Then the other columns move to the right as they are.
        for wide in [
            drag(&traded, Column::Name, 200.0),
            drag(&start, Column::Name, given + 200.0),
        ] {
            assert!((wide.name - (start.name + given + 200.0)).abs() < 0.01);
            assert_eq!(widths(&wide), (MIN_PREFERRED, date, size));
            assert!((wide.row_width() - (PANE + 200.0)).abs() < 0.01);

            // Back again: first the columns come back into view, then Kind
            // gets its space.
            let less = drag(&wide, Column::Name, -150.0);
            assert_eq!(widths(&less), (MIN_PREFERRED, date, size));
            assert!((less.row_width() - (PANE + 50.0)).abs() < 0.01);
            let back = drag(&wide, Column::Name, -200.0 - given);
            assert!((back.name - start.name).abs() < 0.01);
            assert!((back.width(Column::Kind) - kind).abs() < 0.01);
            assert!((back.row_width() - PANE).abs() < 0.01);
            assert_eq!(back.widths().name, None);
        }
    }

    #[test]
    fn only_the_dragged_column_changes_while_the_list_scrolls() {
        let start = fit(ColumnWidths::default(), base(), 1000.0);
        let wide = fit(resize(&start, Column::Name, 400.0), base(), 1000.0);
        assert!(wide.row_width() > 1000.0);
        for column in base() {
            for dx in [60.0_f32, -20.0] {
                // Kind is at its minimum already.
                let dx = if column == Column::Kind {
                    dx.max(0.0)
                } else {
                    dx
                };
                let new = fit(resize(&wide, column, dx), base(), 1000.0);
                assert_eq!(new.row_width(), wide.row_width() + dx, "{column:?}");
                for other in base() {
                    let change = if other == column { dx } else { 0.0 };
                    assert_eq!(new.width(other), wide.width(other) + change);
                }
            }
        }
        // No column gets narrower than its minimum.
        let size = resize(&wide, Column::Size, -900.0).get(Column::Size);
        assert_eq!(size, MIN_PREFERRED);
    }

    #[test]
    fn columns_wider_than_the_pane_keep_their_widths() {
        let start = fit(ColumnWidths::default(), base(), 600.0);
        let wide = fit(resize(&start, Column::Name, 300.0), base(), 600.0);
        let w = wide.widths();
        // A narrower pane squeezes nothing, a wide one gives Name the rest.
        let narrow = fit(w, base(), 400.0);
        assert_eq!(widths(&narrow), widths(&wide));
        assert_eq!(narrow.name, wide.name);
        let roomy = fit(w, base(), 1500.0);
        assert_eq!((roomy.row_width(), widths(&roomy)), (1500.0, widths(&wide)));
        // Not measured yet: wide enough for all of it.
        assert_eq!(unsqueezed_width(w, &base()), wide.row_width());
    }

    /// Two compared lists never scroll sideways (spec 44).
    #[test]
    fn compared_columns_never_get_wider_than_the_pane() {
        let start = fit(ColumnWidths::default(), base(), 600.0);
        let w = resize(&start, Column::Name, 300.0);
        for width in [300.0, 400.0, 700.0] {
            let columns = compared_columns(width);
            let f = fit_compared(w, columns.clone(), width);
            assert!(f.row_width() <= width + 0.01, "{width}");
            for &column in &columns {
                for dx in [-500.0, 500.0] {
                    let new = resize(&f, column, dx);
                    let after = fit_compared(new, columns.clone(), width);
                    assert!(after.row_width() <= width + 0.01, "{width} {column:?}");
                    // It comes back once the lists aren't compared any more.
                    assert_eq!(new.name, w.name);
                }
            }
        }
    }

    #[test]
    fn a_row_stays_wide_while_a_column_gets_narrower() {
        let start = fit(ColumnWidths::default(), base(), 600.0);
        let wide = fit(resize(&start, Column::Name, 300.0), base(), 600.0);
        let less = fit(resize(&wide, Column::Name, -100.0), base(), 600.0);
        let held = less.clone().hold(&wide);
        assert_eq!(held.row_width(), wide.row_width());
        assert_eq!((held.name, widths(&held)), (less.name, widths(&less)));
        assert_eq!(held.edge(4), less.edge(4));
        // A wider one is as wide as it is.
        assert_eq!(wide.clone().hold(&less), wide);
    }

    #[test]
    fn recents_shows_the_date_last_opened() {
        let mut file = Entry::synthetic("a.txt", false);
        assert_eq!(Column::DateLastOpened.text(&file), "--");
        file.last_opened = Some(std::time::SystemTime::now());
        assert_ne!(Column::DateLastOpened.text(&file), "--");
        let columns = columns_for(&crate::pane::TabLocation::Recents, &[]);
        assert_eq!(columns[1], Column::FoundIn);
        assert_eq!(columns[2], Column::DateLastOpened);
        assert_eq!(Column::DateLastOpened.sort_key(), SortKey::DateLastOpened);
    }
}
