//! A folder's own view (spec 40 F41). View mode and sort belong to the tab;
//! while it shows a folder with a remembered view (`crate::folder_views`),
//! that view takes over and the tab's own is kept aside for the next folder
//! without one.

use gpui::{Context, Subscription};
use nf_i18n::{tf, tr};

use super::{Listing, ListingEvent, ViewMode};
use crate::folder_views::{self, FolderView, FolderViews};
use crate::pane::TabLocation;

#[derive(Default)]
pub(super) struct FolderViewState {
    rules: Rules,
    /// Focus the first file once the folder is listed (it opened in
    /// Gallery).
    focus_first: bool,
    _observe: Option<Subscription>,
}

/// Which view is the tab's and which is the folder's.
#[derive(Default)]
struct Rules {
    /// The view the tab came to this folder with.
    tab: FolderView,
    /// The folder's own view; `None` when the tab's is shown.
    folder: Option<FolderView>,
}

impl Rules {
    /// The tab's own view while `shown` is on screen. What was changed in a
    /// folder with a view of its own stays behind there.
    fn tab_view(&self, shown: FolderView) -> FolderView {
        match self.folder {
            Some(_) => self.tab.clone(),
            None => shown,
        }
    }

    /// The tab comes to a folder with the view `tab`; `saved` is the one
    /// remembered for the folder. Returns the view to show.
    fn arrive(&mut self, tab: FolderView, saved: Option<FolderView>) -> FolderView {
        self.tab = tab.clone();
        self.folder = saved.clone();
        saved.unwrap_or(tab)
    }

    /// The remembered view may have changed, in this tab or another one.
    /// Returns the view to show if it did.
    fn follow(&mut self, saved: Option<FolderView>) -> Option<FolderView> {
        if saved == self.folder {
            return None;
        }
        self.folder = saved.clone();
        Some(saved.unwrap_or_else(|| self.tab.clone()))
    }
}

impl Listing {
    fn shown_view(&self) -> FolderView {
        FolderView {
            view: self.view_mode,
            sort: self.sort,
        }
    }

    /// The tab's own view, which the session keeps: not the folder's.
    pub fn tab_view(&self) -> FolderView {
        self.folder_view.rules.tab_view(self.shown_view())
    }

    /// Whether the folder shown has a view of its own.
    pub fn has_folder_view(&self) -> bool {
        self.folder_view.rules.folder.is_some()
    }

    fn saved_view(&self, cx: &gpui::App) -> Option<FolderView> {
        folder_views::get(self.location.local_path()?, cx)
    }

    /// Follow changes of the remembered views.
    pub(super) fn observe_folder_views(&mut self, cx: &mut Context<Self>) {
        self.folder_view._observe = Some(cx.observe_global::<FolderViews>(|this, cx| {
            let saved = this.saved_view(cx);
            if let Some(view) = this.folder_view.rules.follow(saved) {
                this.show_view(view, cx);
            }
        }));
    }

    /// Before the listing goes elsewhere: the tab's own view comes along.
    pub(super) fn leave_folder_view(&mut self) {
        let FolderView { view, sort } = self.tab_view();
        self.view_mode = view;
        self.sort = sort;
    }

    /// The listing is at another place, not yet read: show it in its own
    /// view if it has one. `before`: the view mode of the last place.
    pub(super) fn enter_folder_view(&mut self, before: ViewMode, cx: &mut Context<Self>) {
        let (tab, saved) = (self.shown_view(), self.saved_view(cx));
        self.folder_view.focus_first = saved.as_ref().is_some_and(|v| v.view == ViewMode::Gallery);
        let FolderView { view, sort } = self.folder_view.rules.arrive(tab, saved);
        self.view_mode = view;
        self.sort = sort;
        if before == ViewMode::Columns && view != before {
            self.close_column_preview(cx);
        }
    }

    /// The folder was listed: Gallery starts with its first file, as when
    /// switching to it.
    pub(super) fn focus_first_in_gallery(&mut self, cx: &mut Context<Self>) {
        if self.loader.is_loading() || !std::mem::take(&mut self.folder_view.focus_first) {
            return;
        }
        if self.view_mode == ViewMode::Gallery {
            self.enter_gallery(cx);
        }
    }

    /// The tab's view after a restart (spec 11). The folder's own wins.
    pub fn restore_tab_view(&mut self, view: FolderView, cx: &mut Context<Self>) {
        if self.has_folder_view() {
            self.folder_view.rules.tab = view;
        } else {
            self.show_view(view, cx);
        }
    }

    fn show_view(&mut self, view: FolderView, cx: &mut Context<Self>) {
        self.apply_sort(view.sort, cx);
        self.apply_view_mode(view.view, cx);
    }

    /// The user changed the view mode or the sort: a folder with a view of
    /// its own remembers it. Not in flat view, which is a look at the files
    /// of all subfolders and ends when the folder is left.
    pub(super) fn update_folder_view(&mut self, cx: &mut Context<Self>) {
        if self.has_folder_view() && !self.flat.on {
            self.remember_view(cx);
        }
    }

    /// Flat view was turned off: back to the folder's own view.
    pub(super) fn restore_folder_view(&mut self, cx: &mut Context<Self>) {
        if let Some(view) = self.folder_view.rules.folder.clone() {
            self.show_view(view, cx);
        }
    }

    fn remember_view(&mut self, cx: &mut Context<Self>) {
        let Some(folder) = self.location.local_path().map(|p| p.to_path_buf()) else {
            return;
        };
        let view = self.shown_view();
        self.folder_view.rules.folder = Some(view.clone());
        folder_views::set(&folder, Some(view), cx);
    }

    /// Remember / Forget This Folder's View.
    pub fn toggle_folder_view(&mut self, cx: &mut Context<Self>) {
        let TabLocation::Local(folder) = self.location.clone() else {
            crate::notices::show(cx, tr("Only folders on this Mac can have their own view"));
            return;
        };
        let name = self.location.title(&crate::sidebar::boot_volume_name(cx));
        if self.has_folder_view() {
            // The tab's own view is back once this is seen (`follow`).
            folder_views::set(&folder, None, cx);
            crate::notices::show(cx, tf!("“{name}” no longer has its own view"));
        } else {
            self.remember_view(cx);
            crate::notices::show(cx, tf!("Remembering the view of “{name}”"));
        }
        cx.emit(ListingEvent::Changed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nf_core::{SortKey, SortSpec};

    fn view(view: ViewMode, key: SortKey) -> FolderView {
        FolderView {
            view,
            sort: SortSpec {
                key,
                ..Default::default()
            },
        }
    }

    fn list() -> FolderView {
        FolderView::default()
    }

    fn gallery() -> FolderView {
        view(ViewMode::Gallery, SortKey::None)
    }

    #[test]
    fn without_remembered_views_the_tabs_view_goes_everywhere() {
        let mut rules = Rules::default();
        assert_eq!(rules.arrive(list(), None), list());
        // Switched to Gallery there, on to the next folder.
        let tab = rules.tab_view(gallery());
        assert_eq!(rules.arrive(tab, None), gallery());
    }

    #[test]
    fn a_folders_view_stays_behind_when_the_tab_leaves() {
        let mut rules = Rules::default();
        let icons = view(ViewMode::Icons, SortKey::Name);
        assert_eq!(rules.arrive(icons.clone(), Some(gallery())), gallery());
        assert_eq!(rules.tab_view(gallery()), icons);
        // From one such folder straight to another one.
        let by_size = view(ViewMode::List, SortKey::Size);
        let tab = rules.tab_view(gallery());
        assert_eq!(rules.arrive(tab, Some(by_size.clone())), by_size);
        assert_eq!(rules.tab_view(by_size), icons);
    }

    #[test]
    fn what_was_set_up_before_remembering_belongs_to_the_folder() {
        // The way of issue #59: open Photos, switch to Gallery, remember
        // it, go to Documents. Documents isn't a gallery.
        let mut rules = Rules::default();
        rules.arrive(list(), None);
        rules.folder = Some(gallery());
        assert_eq!(rules.tab_view(gallery()), list());
    }

    #[test]
    fn listings_of_the_same_folder_follow() {
        let mut other = Rules::default();
        other.arrive(list(), None);
        assert_eq!(other.follow(None), None);
        assert_eq!(other.follow(Some(gallery())), Some(gallery()));
        assert_eq!(other.follow(Some(gallery())), None);
        // Forgotten: back to the tab's own view.
        assert_eq!(other.follow(None), Some(list()));
        assert_eq!(other.tab_view(list()), list());
    }
}
