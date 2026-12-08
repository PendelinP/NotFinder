//! General › Inspector (docs/specs/34-settings.md §4.2, spec 32).

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct InspectorPrefs {
    /// Show a preview of the focused item in the inspector (Space toggles).
    pub preview: bool,
    /// PDFs show every page in a continuous, zoomable scroll; off shows the
    /// first page as a thumbnail.
    pub page_controls: bool,
    /// Show the focused item's details (kind, size, dates, ...).
    pub information: bool,
}

impl Default for InspectorPrefs {
    fn default() -> Self {
        InspectorPrefs {
            preview: false,
            page_controls: true,
            information: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_spec() {
        let p = InspectorPrefs::default();
        assert!(!p.preview);
        assert!(p.page_controls);
        assert!(!p.information);
    }
}
