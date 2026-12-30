//! General › Inspector (docs/specs/34-settings.md §4.2, spec 32).

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct InspectorPrefs {
    /// Show the inspector with a preview of the focused item (⇧⌘P toggles).
    pub preview: bool,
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

    /// The Show/Hide Information command: hides the details if they show,
    /// else shows them, together with the inspector if that is hidden.
    pub fn toggle_information(&mut self) {
        if self.preview && self.information {
            self.information = false;
        } else {
            self.preview = true;
            self.information = true;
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
        let toggled = |preview, information| {
            let mut p = InspectorPrefs {
                preview,
                information,
                ..InspectorPrefs::default()
            };
            p.toggle_information();
            (p.preview, p.information)
        };
        assert_eq!(toggled(true, true), (true, false));
        assert_eq!(toggled(true, false), (true, true));
        assert_eq!(toggled(false, false), (true, true));
        assert_eq!(toggled(false, true), (true, true));
    }
}
