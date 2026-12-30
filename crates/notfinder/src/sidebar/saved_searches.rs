//! Saved Searches (spec 40 F14): shown once a search is saved, after
//! Recent Folders and before Cloud. A search over many folders opens its
//! results tab and is highlighted while that shows. A search of one folder
//! reopens the folder with the query in its filter; its row is never
//! highlighted, as the folder's own rows are. The menu renames and removes.

use std::rc::Rc;

use gpui::{App, Context, EventEmitter, IntoElement, Render, SharedString, Window};
use nf_i18n::tr;

use super::tree::{self, RowAction, RowSpec};
use super::{emitter, SectionContext, SidebarEvent, SidebarItem, SidebarSection, SidebarTarget};
use crate::pane::TabLocation;
use crate::search::saved::{self, SavedSearch, SavedSearches, Scope};
use crate::ui::glyphs::Glyph;

pub struct SavedSearchesSection {
    context: SectionContext,
    _observe: gpui::Subscription,
}

impl EventEmitter<SidebarEvent> for SavedSearchesSection {}

impl SavedSearchesSection {
    pub fn new(cx: &mut Context<Self>) -> Self {
        saved::init(cx);
        SavedSearchesSection {
            context: SectionContext::default(),
            _observe: cx.observe_global::<SavedSearches>(|_, cx| cx.notify()),
        }
    }
}

impl SidebarSection for SavedSearchesSection {
    fn id(&self) -> &'static str {
        "saved_searches"
    }

    fn title(&self) -> SharedString {
        tr("Saved Searches").into()
    }

    fn set_context(&mut self, context: &SectionContext, cx: &mut Context<Self>) {
        self.context = context.clone();
        cx.notify();
    }

    fn is_visible(&self, cx: &App) -> bool {
        !saved::all(cx).is_empty()
    }
}

/// The name if it has one, what it looks for, and the folder's path.
fn tooltip(search: &SavedSearch) -> String {
    let mut lines = vec![search.title()];
    if search.name.is_some() {
        lines.push(search.summary());
    }
    if search.scope != Scope::Home {
        let home = nf_core::places::home_dir();
        lines.push(nf_core::places::abbreviate_home(&search.folder, &home));
    }
    lines.join("\n")
}

/// `shown`: what the active tab shows.
fn row(ix: usize, search: SavedSearch, shown: Option<&TabLocation>) -> RowSpec {
    // A Find Files tab is the same place only as itself. It is this search
    // until its form is changed; then a click opens the saved form again.
    let shown = shown.filter(|location| {
        search.find.is_some()
            && SavedSearch::of_results(location).is_some_and(|shown| shown.is_same(&search))
    });
    let results = shown.cloned().or_else(|| search.results());
    let action = match &results {
        Some(location) => RowAction::Navigate(location.clone()),
        None => {
            let search = search.clone();
            RowAction::Run(Rc::new(move |window, cx| {
                crate::search::saved_actions::open_folder(search.clone(), window, cx)
            }))
        }
    };
    let many_folders = results.is_some();
    let item = SidebarItem {
        id: ("saved-search", ix).into(),
        label: search.title().into(),
        path: Some(search.folder.clone()),
        glyph: None,
        location: results.unwrap_or_else(|| TabLocation::Local(search.folder.clone())),
    };
    let spec = RowSpec::new("saved_searches", item, action)
        .with_tooltip(tooltip(&search))
        .with_menu(SidebarTarget::SavedSearch(search));
    if many_folders {
        spec.with_glyph_icon(Glyph::Search)
    } else {
        spec.generic_icon().never_current()
    }
}

impl Render for SavedSearchesSection {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let emit = emitter(cx);
        let rows = saved::all(cx)
            .into_iter()
            .enumerate()
            .map(|(ix, search)| {
                let spec = row(ix, search, self.context.current.as_ref());
                tree::rows(spec, &self.context, &emit, cx, |row| row)
            })
            .collect();
        self.context.column(self.id(), rows)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tooltips_say_what_a_name_stands_for() {
        let mut search = SavedSearch::new("ext:png", Scope::Subfolders, "/Volumes/Stick/Work");
        assert_eq!(
            tooltip(&search),
            "“ext:png” in all of Work\n/Volumes/Stick/Work"
        );
        search.name = Some("Drawings".into());
        assert_eq!(
            tooltip(&search),
            "Drawings\n“ext:png” in all of Work\n/Volumes/Stick/Work"
        );
        let mut search = SavedSearch::new("invoice", Scope::Home, "");
        assert_eq!(tooltip(&search), "“invoice” in Home");
        search.name = Some("Invoices".into());
        assert_eq!(tooltip(&search), "Invoices\n“invoice” in Home");
    }

    #[test]
    fn a_folders_filter_is_no_place_of_its_own() {
        let folder = row(0, SavedSearch::new("ext:png", Scope::Folder, "/Work"), None);
        assert!(folder.never_current && folder.generic_folder_icon);
        assert!(matches!(folder.action, RowAction::Run(_)));
        let search = SavedSearch::new("ext:png", Scope::Home, "");
        let home = row(0, search.clone(), None);
        assert!(!home.never_current && home.glyph_icon.is_some());
        assert_eq!(home.item.location, search.results().unwrap());
    }
}
