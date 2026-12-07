//! Bookmarks (spec 13): user-pinned files and folders. The header's **+**
//! pins the active tab's folder (in the rail it is a row of its own);
//! the listing's context menu adds any item (`menus::item_entries`).
//! Folder bookmarks navigate, file bookmarks open with their app.
//! Right-click: Move Up / Move Down / Remove Bookmark. Drag a row onto
//! another to reorder.

use std::path::Path;
use std::rc::Rc;

use gpui::{
    div, prelude::*, px, App, Context, EventEmitter, IntoElement, ParentElement, Render,
    SharedString, Styled, Window,
};

use super::places::boot_volume_name;
use super::store;
use super::tree::{rows, RowAction, RowSpec};
use super::{
    emitter, HeaderAccessory, SectionContext, SidebarEvent, SidebarItem, SidebarSection,
    SidebarTarget,
};
use crate::pane::TabLocation;
use crate::theme::ActiveTheme;

/// What is dragged when a bookmark row is dragged.
#[derive(Clone)]
pub struct DraggedBookmark {
    pub index: usize,
    pub label: SharedString,
}

/// The floating chip with the bookmark's name that follows the pointer.
struct BookmarkChip {
    label: SharedString,
}

impl Render for BookmarkChip {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .px(px(8.))
            .py(px(3.))
            .rounded(px(6.))
            .bg(theme.surface)
            .border_1()
            .border_color(theme.border_strong)
            .shadow_md()
            .text_size(px(12.))
            .text_color(theme.text)
            .child(self.label.clone())
    }
}

pub struct Bookmarks {
    context: SectionContext,
}

impl EventEmitter<SidebarEvent> for Bookmarks {}

impl Bookmarks {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        Bookmarks {
            context: SectionContext::default(),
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

/// A bookmark's label: the item's name ("Macintosh HD" for the root).
pub fn label(path: &Path, cx: &App) -> String {
    if path == Path::new("/") {
        boot_volume_name(cx)
    } else {
        nf_core::entry::display_name(path)
    }
}

impl SidebarSection for Bookmarks {
    fn id(&self) -> &'static str {
        "bookmarks"
    }

    fn title(&self) -> SharedString {
        "Bookmarks".into()
    }

    fn set_context(&mut self, context: &SectionContext, cx: &mut Context<Self>) {
        self.context = context.clone();
        cx.notify();
    }

    fn header_accessory(&self) -> Option<HeaderAccessory> {
        Some(HeaderAccessory {
            glyph: "+",
            tooltip: "Pin current folder",
        })
    }

    fn on_header_accessory(&mut self, cx: &mut Context<Self>) {
        pin_current(&self.context, cx);
    }
}

impl Render for Bookmarks {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let emit = emitter(cx);
        let theme = cx.theme().clone();
        let paths = store::store(cx).bookmarks.paths.clone();
        let mut children = Vec::new();
        if self.context.rail {
            let context = self.context.clone();
            let plus = SidebarItem {
                id: "bookmarks-pin".into(),
                label: "Pin current folder".into(),
                path: None,
                glyph: Some("+"),
                location: TabLocation::Settings,
            };
            let run = Rc::new(move |_: &mut Window, cx: &mut App| pin_current(&context, cx));
            let spec = RowSpec::new("bookmarks", plus, RowAction::Run(run))
                .never_current()
                .with_tooltip("Pin current folder");
            children.extend(rows(spec, &self.context, &emit, cx, |row| row));
        }
        for (index, path) in paths.iter().enumerate() {
            let label: SharedString = label(path, cx).into();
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
            let tint = theme.accent_tint;
            let dragged = DraggedBookmark { index, label };
            children.extend(rows(spec, &self.context, &emit, cx, move |row| {
                row.on_drag(dragged, |dragged, _, _, cx| {
                    cx.new(|_| BookmarkChip {
                        label: dragged.label.clone(),
                    })
                })
                .drag_over::<DraggedBookmark>(move |style, _, _, _| style.bg(tint))
                .on_drop(move |dragged: &DraggedBookmark, _, cx| {
                    let from = dragged.index;
                    store::update_bookmarks(cx, |b| b.move_to(from, index));
                })
            }));
        }
        let empty = paths.is_empty() && !self.context.rail;
        div()
            .flex()
            .flex_col()
            .gap_px()
            .children(children)
            .when(empty, |d| {
                d.child(super::empty_hint("Click + to pin a folder", cx))
            })
    }
}
