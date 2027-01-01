//! General › Inspector (docs/specs/34-settings.md §4.2, spec 32).

use serde::{Deserialize, Serialize};

use crate::listing::ViewMode;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct InspectorPrefs {
    /// Show the inspector with a preview of the focused item (⇧⌘P toggles).
    /// Column view has its own switch.
    pub preview: bool,
    /// Without a focused item the inspector stays and shows the folder the
    /// tab is in; off closes it until an item is focused again.
    pub keep_open: bool,
    /// The preview of a folder lists what is in it; off shows only the
    /// folder's icon.
    pub preview_folders: bool,
    /// Column view shows the preview as its last column (⇧⌘P toggles it
    /// there).
    pub preview_in_columns: bool,
    /// PDFs show every page in a continuous, zoomable scroll; off shows the
    /// first page as a thumbnail.
    pub page_controls: bool,
    /// Add the focused item's details (kind, size, dates, ...) below the
    /// preview. On its own it shows nothing.
    pub information: bool,
    /// False only in files from before `information` depended on `preview`
    /// (up to 0.1.32); see [`InspectorPrefs::migrate`].
    #[serde(default)]
    pub information_needs_preview: bool,
}

impl Default for InspectorPrefs {
    fn default() -> Self {
        InspectorPrefs {
            preview: false,
            keep_open: true,
            preview_folders: true,
            preview_in_columns: true,
            page_controls: true,
            information: false,
            information_needs_preview: true,
        }
    }
}

impl InspectorPrefs {
    /// Up to 0.1.32, Information showed the inspector without Preview, too.
    /// Whoever had only Information on keeps the inspector, now with the
    /// preview in it.
    pub(super) fn migrate(&mut self) {
        if !self.information_needs_preview {
            self.information_needs_preview = true;
            self.preview |= self.information;
        }
    }

    /// The preview's switch in `view`.
    fn preview_in(&mut self, view: ViewMode) -> &mut bool {
        match view {
            ViewMode::Columns => &mut self.preview_in_columns,
            _ => &mut self.preview,
        }
    }

    /// The Show/Hide Preview command while a tab in `view` is active.
    pub fn toggle_preview(&mut self, view: ViewMode) {
        let preview = self.preview_in(view);
        *preview = !*preview;
    }

    /// The Show/Hide Information command while a tab in `view` is active:
    /// hides the details if they show, else shows them, together with the
    /// preview if that is hidden.
    pub fn toggle_information(&mut self, view: ViewMode) {
        let preview = std::mem::replace(self.preview_in(view), true);
        self.information = !(preview && self.information);
    }

    /// These settings while two folders are compared (spec 44), which has a
    /// switch of its own for the preview.
    pub fn while_comparing(&self, preview: bool) -> InspectorPrefs {
        InspectorPrefs {
            preview,
            ..self.clone()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn migrated(json: &str) -> (bool, bool) {
        let mut p: InspectorPrefs = serde_json::from_str(json).unwrap();
        p.migrate();
        assert!(p.information_needs_preview);
        (p.preview, p.information)
    }

    #[test]
    fn defaults_match_the_spec() {
        let p = InspectorPrefs::default();
        assert!(!p.preview);
        assert!(p.keep_open);
        assert!(p.preview_folders);
        assert!(p.preview_in_columns);
        assert!(p.page_controls);
        assert!(!p.information);
    }

    #[test]
    fn information_alone_from_an_old_file_keeps_the_inspector() {
        assert_eq!(
            migrated(r#"{ "preview": false, "information": true }"#),
            (true, true)
        );
        assert_eq!(
            migrated(r#"{ "preview": true, "information": false }"#),
            (true, false)
        );
        assert_eq!(migrated("{}"), (false, false));
    }

    #[test]
    fn column_view_shows_the_preview_with_an_old_file() {
        let p: InspectorPrefs = serde_json::from_str(r#"{ "preview": false }"#).unwrap();
        assert!(p.preview_in_columns);
    }

    #[test]
    fn the_inspector_stays_open_with_an_old_file() {
        let p: InspectorPrefs = serde_json::from_str(r#"{ "preview": true }"#).unwrap();
        assert!(p.keep_open);
    }

    #[test]
    fn folders_keep_their_preview_with_an_old_file() {
        let p: InspectorPrefs = serde_json::from_str(r#"{ "preview": true }"#).unwrap();
        assert!(p.preview_folders);
    }

    #[test]
    fn column_view_has_its_own_preview_switch() {
        let mut p = InspectorPrefs::default();
        p.toggle_preview(ViewMode::Columns);
        assert_eq!((p.preview, p.preview_in_columns), (false, false));
        for view in [ViewMode::List, ViewMode::Icons, ViewMode::Gallery] {
            p.preview = false;
            p.toggle_preview(view);
            assert_eq!((p.preview, p.preview_in_columns), (true, false));
        }
    }

    #[test]
    fn a_hidden_inspector_stays_hidden_after_a_restart() {
        let hidden = InspectorPrefs {
            information: true,
            ..InspectorPrefs::default()
        };
        let json = serde_json::to_string(&hidden).unwrap();
        assert_eq!(migrated(&json), (false, true));
    }

    #[test]
    fn the_information_command_always_shows_or_hides_it() {
        for view in ViewMode::ALL {
            let toggled = |preview, information| {
                let mut p = InspectorPrefs {
                    information,
                    ..InspectorPrefs::default()
                };
                *p.preview_in(view) = preview;
                p.toggle_information(view);
                (*p.preview_in(view), p.information)
            };
            assert_eq!(toggled(true, true), (true, false));
            assert_eq!(toggled(true, false), (true, true));
            assert_eq!(toggled(false, false), (true, true));
            assert_eq!(toggled(false, true), (true, true));
        }
    }
}
