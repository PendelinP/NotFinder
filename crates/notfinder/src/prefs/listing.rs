//! Listing display options (docs/specs/12-listing-views.md).

use nf_core::{SortKey, SortSpec};
use serde::{Deserialize, Deserializer, Serialize};

use crate::folder_views::FolderView;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ListingPrefs {
    /// ⇧⌘. Show dot files and items flagged hidden.
    pub show_hidden_files: bool,
    /// Keep folders above files for every sort key, like Finder's "Keep
    /// folders on top". The "None" sort always does.
    pub folders_first: bool,
    /// Group List view by Kind (Sort By menu).
    pub group_by_kind: bool,
    /// Font size in px of the rows in List and Column view (11–20).
    pub text_size: u8,
    /// The optional List view columns turned on (spec 40 F30, F38), by id:
    /// `date_created`, `date_added`, `date_taken`, `dimensions`,
    /// `duration`, `pages`, `tags`. Unknown ids are ignored.
    pub columns: Vec<String>,
    /// The order the user dragged the List view columns into (spec 40 F36),
    /// left to right, by id: `name`, `kind`, `date_modified`, `size` and
    /// the optional ones above. Empty for the default order; unknown ids
    /// are ignored.
    pub column_order: Vec<String>,
    /// Column view: fit each column to its longest name (spec 40 F35,
    /// "Resize columns to fit filenames").
    pub fit_column_widths: bool,
    /// List view: shade every second row (spec 40 F39, "Alternate row
    /// colors").
    pub alternate_row_colors: bool,
    /// Icon view: the size of the icons in px (32–128).
    pub icon_size: u16,
    /// Remember the view of every folder, not only of those the user picks
    /// (spec 40 F41).
    pub remember_views: bool,
    /// Compare Folders: list the items in subfolders (spec 44).
    pub compare_subfolders: bool,
    /// How new tabs start and, with `remember_views`, how folders without a
    /// view of their own open.
    #[serde(deserialize_with = "known_view")]
    default_view: FolderView,
}

/// A view this version doesn't know leaves the other settings alone.
fn known_view<'de, D: Deserializer<'de>>(json: D) -> Result<FolderView, D::Error> {
    let json = serde_json::Value::deserialize(json)?;
    Ok(serde_json::from_value(json).unwrap_or_default())
}

impl Default for ListingPrefs {
    fn default() -> Self {
        ListingPrefs {
            show_hidden_files: false,
            folders_first: false,
            group_by_kind: false,
            text_size: ListingPrefs::TEXT_SIZE_DEFAULT,
            columns: Vec::new(),
            column_order: Vec::new(),
            fit_column_widths: false,
            alternate_row_colors: false,
            icon_size: ListingPrefs::ICON_SIZE_DEFAULT,
            remember_views: false,
            compare_subfolders: false,
            default_view: FolderView::default(),
        }
    }
}

impl ListingPrefs {
    pub const TEXT_SIZE_MIN: u8 = 11;
    pub const TEXT_SIZE_MAX: u8 = 20;
    pub const TEXT_SIZE_DEFAULT: u8 = 13;
    pub const ICON_SIZE_MIN: u16 = 32;
    pub const ICON_SIZE_MAX: u16 = 128;
    pub const ICON_SIZE_DEFAULT: u16 = 52;
    /// The slider's steps.
    pub const ICON_SIZE_STEP: u16 = 4;
    /// The sizes ⌘= and ⌘− go through.
    const ICON_SIZES: [u16; 8] = [32, 40, 52, 64, 80, 96, 112, 128];
    /// The row height at the default text size and below.
    const ROW_HEIGHT_MIN: f32 = 24.0;

    /// The text size, clamped to 11–20 (a hand-edited `prefs.json` may hold
    /// anything).
    pub fn text_size(&self) -> f32 {
        self.text_size
            .clamp(Self::TEXT_SIZE_MIN, Self::TEXT_SIZE_MAX) as f32
    }

    /// Change the text size by `steps` px, clamped to 11–20.
    pub fn step_text_size(&mut self, steps: i32) {
        let value = self.text_size() as i32 + steps;
        self.text_size = value.clamp(Self::TEXT_SIZE_MIN as i32, Self::TEXT_SIZE_MAX as i32) as u8;
    }

    /// Row height for the text size: 24 px up to 13 px text, then growing
    /// with it so larger text keeps the same space around it.
    pub fn row_height(&self) -> f32 {
        (self.text_size() + 11.0).max(Self::ROW_HEIGHT_MIN)
    }

    /// The icon size, clamped to 32–128.
    pub fn icon_size(&self) -> u16 {
        self.icon_size
            .clamp(Self::ICON_SIZE_MIN, Self::ICON_SIZE_MAX)
    }

    /// The icon size after zooming from `size` by `steps` of the usual sizes
    /// (0 = back to the default).
    pub fn zoomed_icon_size(size: u16, steps: isize) -> u16 {
        let sizes = Self::ICON_SIZES;
        let at = match steps {
            0 => return Self::ICON_SIZE_DEFAULT,
            // The slider may have left it between two of them.
            1.. => sizes.iter().rposition(|&s| s <= size).unwrap_or(0),
            _ => sizes
                .iter()
                .position(|&s| s >= size)
                .unwrap_or(sizes.len() - 1),
        };
        sizes[at.saturating_add_signed(steps).min(sizes.len() - 1)]
    }

    /// The default view. Its sort is one that every folder has (a
    /// hand-edited `prefs.json` may hold anything).
    pub fn default_view(&self) -> FolderView {
        let mut view = self.default_view.clone();
        if !SortKey::ALL.contains(&view.sort.key) {
            view.sort = SortSpec::default();
        }
        view
    }

    pub fn set_default_view(&mut self, view: FolderView) {
        self.default_view = view;
    }

    /// Turn the optional column `id` on or off.
    pub fn toggle_column(&mut self, id: &str) {
        if let Some(at) = self.columns.iter().position(|c| c == id) {
            self.columns.remove(at);
        } else {
            self.columns.push(id.to_string());
        }
    }

    /// Tab titles are 1 px smaller than the rows (12 px at the default).
    pub fn tab_text_size(&self) -> f32 {
        self.text_size() - 1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::listing::ViewMode;
    use nf_core::SortDirection;

    #[test]
    fn row_colors_alternate_only_when_turned_on() {
        // Files from before the setting existed don't name it.
        let old: ListingPrefs = serde_json::from_str(r#"{"text_size": 14}"#).unwrap();
        assert!(!old.alternate_row_colors);
        let on: ListingPrefs = serde_json::from_str(r#"{"alternate_row_colors": true}"#).unwrap();
        assert!(on.alternate_row_colors);
    }

    #[test]
    fn icon_size_is_clamped_and_defaults_to_52() {
        let size = |json: &str| {
            serde_json::from_str::<ListingPrefs>(json)
                .unwrap()
                .icon_size()
        };
        // Files from before the setting existed don't name it.
        assert_eq!(size("{}"), 52);
        assert_eq!(size(r#"{"icon_size": 96}"#), 96);
        assert_eq!(size(r#"{"icon_size": 4}"#), 32);
        assert_eq!(size(r#"{"icon_size": 512}"#), 128);
    }

    #[test]
    fn zooming_goes_through_the_usual_icon_sizes() {
        let zoomed = ListingPrefs::zoomed_icon_size;
        assert_eq!((zoomed(52, 1), zoomed(52, -1)), (64, 40));
        // From between two of them to the next one, never past it.
        assert_eq!((zoomed(72, 1), zoomed(72, -1)), (80, 64));
        // It stops at the ends.
        assert_eq!((zoomed(128, 1), zoomed(32, -1)), (128, 32));
        assert_eq!((zoomed(120, 1), zoomed(36, -1)), (128, 32));
        assert_eq!((zoomed(128, 0), zoomed(36, 0)), (52, 52));
    }

    #[test]
    fn the_slider_reaches_every_usual_icon_size() {
        for size in ListingPrefs::ICON_SIZES {
            let from_min = size - ListingPrefs::ICON_SIZE_MIN;
            assert_eq!(from_min % ListingPrefs::ICON_SIZE_STEP, 0, "{size}");
        }
        assert!(ListingPrefs::ICON_SIZES.contains(&ListingPrefs::ICON_SIZE_DEFAULT));
    }

    #[test]
    fn views_are_remembered_for_picked_folders_only_until_turned_on() {
        // Files from before the settings existed don't name them.
        let old: ListingPrefs = serde_json::from_str(r#"{"text_size": 14}"#).unwrap();
        assert!(!old.remember_views);
        assert_eq!(old.default_view(), FolderView::default());
    }

    #[test]
    fn the_default_view_survives_a_round_trip() {
        let by_date = FolderView {
            view: ViewMode::Icons,
            sort: SortSpec {
                key: SortKey::DateModified,
                direction: SortDirection::Descending,
            },
        };
        let mut p = ListingPrefs::default();
        p.set_default_view(by_date.clone());
        let json = serde_json::to_string(&p).unwrap();
        let back: ListingPrefs = serde_json::from_str(&json).unwrap();
        assert_eq!(back.default_view(), by_date);
    }

    #[test]
    fn an_odd_default_view_leaves_the_other_settings_alone() {
        for view in [
            r#"{"view": "timeline"}"#,
            "7",
            r#"{"view": "list", "sort": {"key": "relevance"}}"#,
        ] {
            let json = format!(r#"{{"default_view": {view}, "text_size": 14}}"#);
            let p: ListingPrefs = serde_json::from_str(&json).unwrap();
            assert_eq!(p.default_view(), FolderView::default(), "{view}");
            assert_eq!(p.text_size(), 14.0);
        }
    }

    #[test]
    fn default_text_size_keeps_24_px_rows() {
        let p = ListingPrefs::default();
        assert_eq!(p.text_size(), 13.0);
        assert_eq!(p.row_height(), 24.0);
    }

    #[test]
    fn columns_toggle_and_survive_a_round_trip() {
        let mut p = ListingPrefs::default();
        assert!(p.columns.is_empty());
        p.toggle_column("duration");
        p.toggle_column("pages");
        p.toggle_column("duration");
        assert_eq!(p.columns, vec!["pages".to_string()]);
        let json = serde_json::to_string(&p).unwrap();
        let back: ListingPrefs = serde_json::from_str(&json).unwrap();
        assert_eq!(back.columns, p.columns);
        // Older files have no `columns` and no order.
        let old: ListingPrefs = serde_json::from_str(r#"{"text_size":14}"#).unwrap();
        assert!(old.columns.is_empty() && old.column_order.is_empty());
    }

    #[test]
    fn larger_text_grows_the_rows() {
        let mut p = ListingPrefs::default();
        p.step_text_size(1);
        assert_eq!((p.text_size(), p.row_height()), (14.0, 25.0));
        p.step_text_size(6);
        assert_eq!((p.text_size(), p.row_height()), (20.0, 31.0));
    }

    #[test]
    fn tab_titles_follow_one_px_smaller() {
        let mut p = ListingPrefs::default();
        assert_eq!(p.tab_text_size(), 12.0);
        p.step_text_size(3);
        assert_eq!(p.tab_text_size(), 15.0);
    }

    #[test]
    fn smaller_text_keeps_24_px_rows() {
        let mut p = ListingPrefs::default();
        p.step_text_size(-2);
        assert_eq!((p.text_size(), p.row_height()), (11.0, 24.0));
    }

    #[test]
    fn steps_stop_at_the_limits() {
        let mut p = ListingPrefs::default();
        p.step_text_size(-20);
        assert_eq!(p.text_size, 11);
        p.step_text_size(40);
        assert_eq!(p.text_size, 20);
    }

    #[test]
    fn out_of_range_file_value_is_clamped() {
        let p: ListingPrefs = serde_json::from_str(r#"{"text_size": 200}"#).unwrap();
        assert_eq!(p.text_size(), 20.0);
        let p: ListingPrefs = serde_json::from_str("{}").unwrap();
        assert_eq!(p.text_size, 13);
    }
}
