//! Smart Folders (spec 40 F43): the searches saved in Finder, shown once
//! there is one, after Saved Searches and before Cloud. The first six by
//! name, then a row that shows them all.

use std::path::PathBuf;
use std::rc::Rc;

use gpui::{px, App, Context, EventEmitter, IntoElement, Render, SharedString, Styled, Window};
use nf_i18n::{tf, tr};

use super::tree::{self, RowAction, RowSpec};
use super::{emitter, SectionContext, SidebarEvent, SidebarItem, SidebarSection, SidebarTarget};
use crate::pane::TabLocation;
use crate::smart_folders;
use crate::theme::ActiveTheme;

/// So many are shown until the user asks for the others.
const FIRST: usize = 6;

pub struct SmartFoldersSection {
    context: SectionContext,
    _observe: gpui::Subscription,
}

impl EventEmitter<SidebarEvent> for SmartFoldersSection {}

impl SmartFoldersSection {
    pub fn new(cx: &mut Context<Self>) -> Self {
        smart_folders::init(cx);
        SmartFoldersSection {
            context: SectionContext::default(),
            _observe: smart_folders::observe(cx, |_, cx| cx.notify()),
        }
    }
}

impl SidebarSection for SmartFoldersSection {
    fn id(&self) -> &'static str {
        "smart_folders"
    }

    fn title(&self) -> SharedString {
        tr("Smart Folders").into()
    }

    fn set_context(&mut self, context: &SectionContext, cx: &mut Context<Self>) {
        self.context = context.clone();
        cx.notify();
    }

    fn is_visible(&self, cx: &App) -> bool {
        !smart_folders::all(cx).is_empty()
    }
}

/// How many of `count` are shown, and the row below them.
fn shown(count: usize, all: bool) -> (usize, Option<String>) {
    match (count > FIRST, all) {
        (false, _) => (count, None),
        (true, false) => (FIRST, Some(tf!("Show All {count}"))),
        (true, true) => (count, Some(tr("Show Fewer").into())),
    }
}

fn row(path: PathBuf) -> RowSpec {
    let name: SharedString = nf_search::smart_folders::name(&path).into();
    let location = TabLocation::SmartFolder(path.clone());
    let item = SidebarItem {
        id: SharedString::from(format!("smart-folder-{}", path.display())).into(),
        label: name.clone(),
        path: Some(path.clone()),
        glyph: None,
        location: location.clone(),
    };
    RowSpec::new("smart_folders", item, RowAction::Navigate(location))
        .with_tooltip(name)
        .with_menu(SidebarTarget::SmartFolder(path))
}

/// The row that shows them all, or only the first ones again.
fn more(label: String, rail: bool) -> RowSpec {
    let toggle = Rc::new(|_: &mut Window, cx: &mut App| {
        crate::prefs::update(cx, |p| {
            p.sidebar.all_smart_folders = !p.sidebar.all_smart_folders
        })
    });
    let item = SidebarItem {
        id: "smart-folders-more".into(),
        label: label.clone().into(),
        path: None,
        glyph: rail.then_some("⋯"),
        location: TabLocation::Settings,
    };
    RowSpec::new("smart_folders", item, RowAction::Run(toggle))
        .never_current()
        .with_tooltip(label)
}

impl Render for SmartFoldersSection {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let emit = emitter(cx);
        let mut folders = smart_folders::all(cx).to_vec();
        let all = crate::prefs::prefs(cx).sidebar.all_smart_folders;
        let (count, more_label) = shown(folders.len(), all);
        folders.truncate(count);
        let mut rows: Vec<_> = folders
            .into_iter()
            .map(|path| tree::rows(row(path), &self.context, &emit, cx, |row| row))
            .collect();
        if let Some(label) = more_label {
            let color = cx.theme().text_muted;
            let spec = more(label, self.context.rail);
            rows.push(tree::rows(spec, &self.context, &emit, cx, move |row| {
                row.text_size(px(12.)).text_color(color)
            }));
        }
        self.context.column(self.id(), rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn six_are_shown_until_all_are_wanted() {
        assert_eq!(shown(0, false), (0, None));
        assert_eq!(shown(6, false), (6, None));
        assert_eq!(shown(7, false), (6, Some("Show All 7".into())));
        assert_eq!(shown(24, false), (6, Some("Show All 24".into())));
        assert_eq!(shown(24, true), (24, Some("Show Fewer".into())));
        // Some were deleted since then: nothing to hide.
        assert_eq!(shown(5, true), (5, None));
    }

    #[test]
    fn a_row_is_the_place_it_opens() {
        let spec = row("/Work/Tax receipts.savedSearch".into());
        assert_eq!(spec.item.label.as_ref(), "Tax receipts");
        let RowAction::Navigate(location) = &spec.action else {
            panic!("it opens in the tab");
        };
        assert_eq!(location, &spec.item.location);
        assert!(!spec.never_current && spec.folder.is_none());
        assert!(more("Show All 7".into(), false).never_current);
    }
}
