//! The saved tab layout (spec 11 "Session save and restore"). This module
//! defines the format and capture; restoring at launch and the periodic save
//! belong to the session work.

use std::path::PathBuf;

use nf_core::SortSpec;
use serde::{Deserialize, Serialize};

use super::Workspace;
use crate::listing::ViewMode;
use crate::pane::TabLocation;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    pub panes: Vec<PaneSession>,
    pub active_pane: usize,
    pub split_ratio: f32,
    pub inspector_width: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PaneSession {
    pub active_tab: usize,
    pub tabs: Vec<TabSession>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TabSession {
    pub path: PathBuf,
    pub view: ViewMode,
    pub sort: SortSpec,
}

#[allow(dead_code)] // wired up by session restore
impl Session {
    /// The current layout. Remote and Settings tabs are not saved.
    pub fn capture(workspace: &Workspace, cx: &gpui::App) -> Session {
        let panes = workspace
            .panes
            .iter()
            .map(|pane| {
                let pane = pane.read(cx);
                let tabs = pane
                    .tabs()
                    .filter_map(|tab| {
                        let tab = tab.read(cx);
                        let TabLocation::Local(path) = tab.location() else {
                            return None;
                        };
                        let listing = tab.listing()?.read(cx);
                        Some(TabSession {
                            path: path.clone(),
                            view: listing.view_mode(),
                            sort: listing.sort(),
                        })
                    })
                    .collect::<Vec<_>>();
                PaneSession {
                    active_tab: pane.active_index().min(tabs.len().saturating_sub(1)),
                    tabs,
                }
            })
            .filter(|p| !p.tabs.is_empty())
            .collect();
        Session {
            panes,
            active_pane: workspace.active_pane,
            split_ratio: 0.5,
            inspector_width: 380.0,
        }
    }

    pub fn load() -> Option<Session> {
        crate::paths::read_json(&crate::paths::session_file())
    }

    pub fn save(&self) -> std::io::Result<()> {
        let json = serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?;
        crate::paths::write_atomic(&crate::paths::session_file(), &json)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_tolerates_missing_fields() {
        let s: Session =
            serde_json::from_str(r#"{ "panes": [ { "tabs": [ { "path": "/tmp" } ] } ] }"#).unwrap();
        assert_eq!(s.panes[0].tabs[0].path, PathBuf::from("/tmp"));
        assert_eq!(s.panes[0].tabs[0].view, ViewMode::List);
    }
}
