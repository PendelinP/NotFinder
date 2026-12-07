//! Recents (spec 13): the most recently visited local folders, newest
//! first. The sidebar records every local navigation of the active tab
//! (`Sidebar::set_current`). Shows the first N ("Recent folders" setting,
//! 0 hides the section). Generic folder icons; no right-click menu.

use std::path::Path;

use gpui::{
    div, prelude::*, px, App, Context, EventEmitter, IntoElement, ParentElement, Render,
    SharedString, Styled, Window,
};

use super::places::boot_volume_name;
use super::store;
use super::tree::{rows, RowSpec};
use super::{emitter, SectionContext, SidebarEvent, SidebarItem, SidebarSection};
use crate::pane::TabLocation;
use crate::theme::ActiveTheme;

pub struct Recents {
    context: SectionContext,
}

impl EventEmitter<SidebarEvent> for Recents {}

impl Recents {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Recents {
            context: SectionContext::default(),
        }
    }
}

/// The label of a recent folder: its name, "Macintosh HD" for the root.
fn label(path: &Path, cx: &App) -> String {
    if path == Path::new("/") {
        boot_volume_name(cx)
    } else {
        nf_core::entry::display_name(path)
    }
}

impl SidebarSection for Recents {
    fn id(&self) -> &'static str {
        "recents"
    }

    fn title(&self) -> SharedString {
        "Recents".into()
    }

    fn set_context(&mut self, context: &SectionContext, cx: &mut Context<Self>) {
        self.context = context.clone();
        cx.notify();
    }

    fn is_visible(&self, cx: &App) -> bool {
        crate::prefs::prefs(cx).sidebar.recent_folders > 0
    }
}

impl Render for Recents {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let emit = emitter(cx);
        let count = crate::prefs::prefs(cx).sidebar.recent_folders as usize;
        let folders = store::store(cx).recents.shown(count).to_vec();
        let mut children = Vec::new();
        for path in &folders {
            let item = SidebarItem {
                id: SharedString::from(format!("recent-{}", path.display())).into(),
                label: label(path, cx).into(),
                path: Some(path.clone()),
                glyph: None,
                location: TabLocation::Local(path.clone()),
            };
            let spec = RowSpec::folder("recents", item, path.clone()).generic_icon();
            children.extend(rows(spec, &self.context, &emit, cx, |row| row));
        }
        let empty = folders.is_empty() && !self.context.rail;
        div()
            .flex()
            .flex_col()
            .gap_px()
            .children(children)
            .when(empty, |d| {
                d.child(super::empty_hint("No recent folders", cx))
            })
            .when(empty, |d| d.pb(px(2.)))
            .text_color(cx.theme().sidebar_text)
    }
}
