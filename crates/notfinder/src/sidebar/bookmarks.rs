//! Bookmarks (spec 13): user-pinned files and folders. The header's **+**
//! pins the active tab's folder (in the rail it is a row of its own);
//! the listing's context menu adds any item (`menus::item_entries`).
//! Folder bookmarks navigate, file bookmarks open with their app.
//! Right-click: Move Up / Move Down / Remove Bookmark. Drag a row up or
//! down to reorder (`reorder.rs`).

use std::path::PathBuf;
use std::rc::Rc;

use gpui::{
    div, App, Context, EventEmitter, IntoElement, ParentElement, Render, SharedString, Styled,
    Window,
};
use nf_i18n::tr;

use super::motion::Fold;
use super::places::path_label;
use super::reorder::{self, movable, Reorder, Reorderable};
use super::store;
use super::tree::{rows, RowAction, RowSpec};
use super::{
    emitter, HeaderAccessory, SectionContext, SidebarEvent, SidebarItem, SidebarSection,
    SidebarTarget,
};
use crate::pane::TabLocation;

pub struct Bookmarks {
    context: SectionContext,
    /// The row being dragged to another place.
    reorder: Reorder<PathBuf>,
}

impl EventEmitter<SidebarEvent> for Bookmarks {}

impl Bookmarks {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Bookmarks {
            context: SectionContext::default(),
            reorder: Reorder::default(),
        }
    }
}

/// Pin the active tab's folder (the **+**). Only local folders.
pub fn pin_current(context: &SectionContext, cx: &mut App) {
    let Some(TabLocation::Local(path)) = context.current.clone() else {
        return;
    };
    store::note_kind(cx, &path, true);
    store::update_bookmarks(cx, |b| b.add(path));
}

impl SidebarSection for Bookmarks {
    fn id(&self) -> &'static str {
        "bookmarks"
    }

    fn title(&self) -> SharedString {
        tr("Bookmarks").into()
    }

    fn set_context(&mut self, context: &SectionContext, cx: &mut Context<Self>) {
        self.context = context.clone();
        cx.notify();
    }

    fn header_accessory(&self) -> Option<HeaderAccessory> {
        Some(HeaderAccessory {
            glyph: "+",
            tooltip: tr("Pin current folder"),
        })
    }

    fn on_header_accessory(&mut self, cx: &mut Context<Self>) {
        pin_current(&self.context, cx);
    }
}

impl Reorderable for Bookmarks {
    type Key = PathBuf;

    fn reorder(&mut self) -> &mut Reorder<PathBuf> {
        &mut self.reorder
    }

    fn dropped(&mut self, path: PathBuf, edge: usize, _: &[PathBuf], cx: &mut Context<Self>) {
        store::update_bookmarks(cx, |b| b.move_to_edge(&path, edge));
    }
}

impl Render for Bookmarks {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let emit = emitter(cx);
        let paths = store::store(cx).bookmarks.paths.clone();
        let mut plus_row = None;
        if self.context.rail {
            let context = self.context.clone();
            let plus = SidebarItem {
                id: "bookmarks-pin".into(),
                label: tr("Pin current folder").into(),
                path: None,
                glyph: Some("+"),
                location: TabLocation::Settings,
            };
            let run = Rc::new(move |_: &mut Window, cx: &mut App| pin_current(&context, cx));
            let spec = RowSpec::new("bookmarks", plus, RowAction::Run(run))
                .never_current()
                .with_tooltip(tr("Pin current folder"));
            plus_row = Some(rows(spec, &self.context, &emit, cx, |row| row));
        }
        let mut blocks = Vec::new();
        for path in &paths {
            let label: SharedString = path_label(path, cx).into();
            let item = SidebarItem {
                id: SharedString::from(format!("bookmark-{}", path.display())).into(),
                label: label.clone(),
                path: Some(path.clone()),
                glyph: None,
                location: TabLocation::Local(path.clone()),
            };
            let mut spec = RowSpec::new("bookmarks", item, RowAction::Open(path.clone()))
                .with_menu(SidebarTarget::Bookmark(path.clone()));
            if store::is_folder(cx, path) == Some(true) {
                spec.folder = Some(path.clone());
            }
            let movable = movable(path.clone(), label, cx);
            blocks.push(rows(spec, &self.context, &emit, cx, movable));
        }
        if paths.is_empty() && !self.context.rail {
            let hint = super::empty_hint(tr("Click + to pin a folder"), cx);
            return self.context.column(self.id(), vec![hint]);
        }
        let blocks = self
            .context
            .motions
            .cascade(&Fold::section(self.id()), blocks);
        div()
            .flex()
            .flex_col()
            .gap_px()
            .children(plus_row)
            .child(reorder::rows(
                self,
                paths.into_iter().zip(blocks).collect(),
                cx,
            ))
    }
}
