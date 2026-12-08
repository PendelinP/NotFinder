//! This Mac (spec 40 F01): Explorer's "This PC". Two roots, the home
//! folder and the boot disk, shown only while the Explorer folder tree is
//! on. The sidebar expands the open folder's ancestors here on every
//! navigation (see `Sidebar::set_current`).

use std::path::PathBuf;

use gpui::{
    div, App, Context, EventEmitter, IntoElement, ParentElement, Render, SharedString, Styled,
    Window,
};

use super::places::boot_volume_name;
use super::tree::{rows, RowSpec, THIS_MAC};
use super::{emitter, SectionContext, SidebarEvent, SidebarItem, SidebarSection};
use crate::pane::TabLocation;

pub struct ThisMac {
    context: SectionContext,
}

impl EventEmitter<SidebarEvent> for ThisMac {}

impl ThisMac {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        ThisMac {
            context: SectionContext::default(),
        }
    }
}

impl SidebarSection for ThisMac {
    fn id(&self) -> &'static str {
        THIS_MAC
    }

    fn title(&self) -> SharedString {
        "This Mac".into()
    }

    fn set_context(&mut self, context: &SectionContext, cx: &mut Context<Self>) {
        self.context = context.clone();
        cx.notify();
    }

    fn is_visible(&self, cx: &App) -> bool {
        crate::prefs::prefs(cx).sidebar.explorer_tree
    }
}

impl Render for ThisMac {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let emit = emitter(cx);
        let home = nf_core::places::home_dir();
        let roots = [
            (
                "this-mac-home",
                nf_core::entry::display_name(&home),
                home.clone(),
            ),
            ("this-mac-disk", boot_volume_name(cx), PathBuf::from("/")),
        ];
        let mut children = Vec::new();
        for (id, label, path) in roots {
            let item = SidebarItem {
                id: id.into(),
                label: label.into(),
                path: Some(path.clone()),
                glyph: None,
                location: TabLocation::Local(path.clone()),
            };
            let spec = RowSpec::folder(THIS_MAC, item, path);
            children.extend(rows(spec, &self.context, &emit, cx, |row| row));
        }
        div().flex().flex_col().gap_px().children(children)
    }
}
