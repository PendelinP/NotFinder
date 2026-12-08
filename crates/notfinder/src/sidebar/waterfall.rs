//! The waterfall folder tree (spec 13 "Waterfall folder tree"): an
//! expandable tree of the active tab's current folder's subfolders at the
//! bottom of the expanded sidebar, with "Waterfall folder tree" on and a
//! local tab active. Shares the subfolder cache and live refresh with the
//! Explorer tree; its expansion is kept by path while navigating.

use std::path::PathBuf;

use gpui::{
    div, prelude::*, App, Context, EventEmitter, IntoElement, ParentElement, Render, SharedString,
    Styled, Window,
};

use super::header::empty_hint;
use super::tree::{rows, RowSpec, WATERFALL};
use super::{emitter, SectionContext, SidebarEvent, SidebarItem, SidebarSection};
use crate::pane::TabLocation;

/// Indentation per level (spec 13: 8 px + 12 px per depth level).
const INDENT: f32 = 12.0;

pub struct Waterfall {
    context: SectionContext,
}

impl EventEmitter<SidebarEvent> for Waterfall {}

impl Waterfall {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Waterfall {
            context: SectionContext::default(),
        }
    }

    fn folder(&self) -> Option<PathBuf> {
        match &self.context.current {
            Some(TabLocation::Local(path)) => Some(path.clone()),
            _ => None,
        }
    }
}

impl SidebarSection for Waterfall {
    fn id(&self) -> &'static str {
        WATERFALL
    }

    fn title(&self) -> SharedString {
        "Waterfall".into()
    }

    fn set_context(&mut self, context: &SectionContext, cx: &mut Context<Self>) {
        self.context = context.clone();
        cx.notify();
    }

    fn is_visible(&self, cx: &App) -> bool {
        crate::prefs::prefs(cx).sidebar.waterfall_tree
            && !self.context.rail
            && self.folder().is_some()
    }
}

impl Render for Waterfall {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let emit = emitter(cx);
        let (Some(folder), Some(tree)) = (self.folder(), self.context.tree.clone()) else {
            return div();
        };
        let Some(list) = tree.update(cx, |t, cx| t.children(&folder, cx)) else {
            return div();
        };
        let show_hidden = self.context.show_hidden;
        let mut children = Vec::new();
        for sub in list.iter().filter(|s| show_hidden || !s.hidden) {
            let item = SidebarItem {
                id: SharedString::from(format!("waterfall:{}", sub.path.display())).into(),
                label: sub.name.clone().into(),
                path: Some(sub.path.clone()),
                glyph: None,
                location: TabLocation::Local(sub.path.clone()),
            };
            let mut spec = RowSpec::folder(WATERFALL, item, sub.path.clone()).generic_icon();
            spec.always_tree = true;
            spec.indent = INDENT;
            children.extend(rows(spec, &self.context, &emit, cx, |row| row));
        }
        let empty = children.is_empty();
        div()
            .flex()
            .flex_col()
            .gap_px()
            .children(children)
            .when(empty, |d| d.child(empty_hint("No subfolders", cx)))
    }
}
