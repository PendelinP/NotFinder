//! Settings as a tab (docs/specs/34-settings.md §2): select the existing
//! Settings tab in any pane, or add one at the end of the active pane.

use gpui::{App, Context, Window};

use super::Workspace;
use crate::pane::TabLocation;

impl Workspace {
    pub fn has_settings_tab(&self, cx: &App) -> bool {
        self.panes.iter().any(|pane| {
            pane.read(cx)
                .tabs()
                .any(|tab| matches!(tab.read(cx).location(), TabLocation::Settings))
        })
    }

    pub fn open_settings_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for (pane_index, pane) in self.panes.clone().into_iter().enumerate() {
            let existing = pane
                .read(cx)
                .tabs()
                .position(|tab| matches!(tab.read(cx).location(), TabLocation::Settings));
            if let Some(tab_index) = existing {
                self.activate_pane(pane_index, window, cx);
                pane.update(cx, |pane, cx| pane.activate(tab_index, window, cx));
                return;
            }
        }
        let pane = self.active_pane().clone();
        pane.update(cx, |pane, cx| {
            let end = pane.tab_count();
            pane.insert_tab(end, TabLocation::Settings, window, cx);
        });
    }
}
