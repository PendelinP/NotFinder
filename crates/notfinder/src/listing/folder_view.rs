//! A folder's own view (spec 40 F41). View mode and sort belong to the tab;
//! while it shows a folder with a remembered view (`crate::folder_views`),
//! that view takes over and the tab's own is kept aside for the next folder
//! without one. When every folder's view is remembered (Settings), the
//! default view takes the place of the tab's in folders without their own.

use gpui::{App, Context, Subscription};
use nf_core::SortSpec;
use nf_i18n::{tf, tr};

use super::{Listing, ListingEvent, ViewMode};
use crate::folder_views::{self, FolderView, FolderViews};
use crate::pane::TabLocation;
use crate::prefs::{prefs, PrefsGlobal};

#[derive(Default)]
pub(super) struct FolderViewState {
    rules: Rules,
    /// Focus the first file once the folder is listed (it opened in
    /// Gallery).
    focus_first: bool,
    _observe: Vec<Subscription>,
}

/// Whose view a place is shown in.
#[derive(Clone, Debug, Default, PartialEq)]
enum Place {
    /// The tab's own.
    #[default]
    Tab,
    /// The default view: every folder's view is remembered, and this one
    /// has none yet.
    Default(FolderView),
    /// The one remembered for the folder.
    Own(FolderView),
}

impl Place {
    /// The view that goes before the tab's.
    fn view(&self) -> Option<&FolderView> {
        match self {
            Place::Tab => None,
            Place::Default(view) | Place::Own(view) => Some(view),
        }
    }
}

/// Which view is the tab's and which is the folder's.
#[derive(Default)]
struct Rules {
    /// The view the tab came to this folder with.
    tab: FolderView,
    place: Place,
}

impl Rules {
    /// The tab's own view while `shown` is on screen. What was changed in a
    /// folder with a view of its own stays behind there.
    fn tab_view(&self, shown: FolderView) -> FolderView {
        match self.place {
            Place::Tab => shown,
            _ => self.tab.clone(),
        }
    }

    /// The tab comes to `place` with the view `tab`. Returns the view to
    /// show.
    fn arrive(&mut self, tab: FolderView, place: Place) -> FolderView {
        self.tab = tab;
        self.place = place;
        self.view()
    }

    fn view(&self) -> FolderView {
        self.place.view().unwrap_or(&self.tab).clone()
    }

    /// The remembered view or the settings may have changed, here or in
    /// another tab. Returns the view to show if they did.
    fn follow(&mut self, place: Place) -> Option<FolderView> {
        if place == self.place {
            return None;
        }
        self.place = place;
        Some(self.view())
    }

    /// Whether remembering every folder's view was just turned on while
    /// `shown` is on screen, which the folder then keeps.
    fn keeps_shown(&self, place: &Place, shown: &FolderView) -> bool {
        matches!((&self.place, place), (Place::Tab, Place::Default(view)) if view != shown)
    }
}

impl Listing {
    /// While comparing (spec 44), the view it goes back to.
    fn shown_view(&self) -> FolderView {
        if let Some(compared) = &self.compared {
            return compared.before.clone();
        }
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
        matches!(self.folder_view.rules.place, Place::Own(_))
    }

    fn place(&self, cx: &App) -> Place {
        let Some(folder) = self.location.local_path() else {
            return Place::Tab;
        };
        let prefs = &prefs(cx).listing;
        match folder_views::get(folder, cx) {
            Some(view) => Place::Own(view),
            None if prefs.remember_views => Place::Default(prefs.default_view()),
            None => Place::Tab,
        }
    }

    /// A new tab on a folder starts in the default view. Follow changes of
    /// the remembered views and of the settings.
    pub(super) fn start_folder_view(&mut self, cx: &mut Context<Self>) {
        if self.location.is_folder() {
            let FolderView { view, sort } = prefs(cx).listing.default_view();
            self.view_mode = view;
            self.sort = sort;
        }
        self.folder_view._observe = vec![
            cx.observe_global::<FolderViews>(Self::follow_folder_view),
            cx.observe_global::<PrefsGlobal>(Self::follow_folder_view),
        ];
    }

    fn follow_folder_view(&mut self, cx: &mut Context<Self>) {
        let (place, shown) = (self.place(cx), self.shown_view());
        if !self.flat.on && self.folder_view.rules.keeps_shown(&place, &shown) {
            self.remember_view(cx);
        } else if let Some(view) = self.folder_view.rules.follow(place) {
            self.show_view(view, cx);
        }
    }

    /// Before the listing goes elsewhere: the tab's own view comes along.
    pub(super) fn leave_folder_view(&mut self, cx: &App) {
        let FolderView { mut view, mut sort } = self.tab_view();
        if !self.location.is_folder() && self.loader.has_started() {
            // Results, Recents and the Trash start as a plain list whatever
            // the default view is. Left like that, it is the folder's turn.
            let default = prefs(cx).listing.default_view();
            if view == ViewMode::default() {
                view = default.view;
            }
            if sort == SortSpec::default() {
                sort = default.sort;
            }
        }
        self.view_mode = view;
        self.sort = sort;
    }

    /// The listing is at another place, not yet read: show it in its own
    /// view if it has one. `before`: the view mode of the last place.
    pub(super) fn enter_folder_view(&mut self, before: ViewMode, cx: &mut Context<Self>) {
        let (tab, place) = (self.shown_view(), self.place(cx));
        let opens = place != Place::Tab || !self.loader.has_started();
        let FolderView { view, sort } = self.folder_view.rules.arrive(tab, place);
        self.folder_view.focus_first = opens && view == ViewMode::Gallery;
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

    /// The tab's view after a restart (spec 11). The folder's own wins, and
    /// so does the default view when every folder's is remembered.
    pub fn restore_tab_view(&mut self, view: FolderView, cx: &mut Context<Self>) {
        if self.folder_view.rules.place == Place::Tab {
            self.show_view(view, cx);
        } else {
            self.folder_view.rules.tab = view;
        }
    }

    pub(super) fn tab_or_folder_view(&self) -> FolderView {
        self.shown_view()
    }

    pub(super) fn show_view(&mut self, view: FolderView, cx: &mut Context<Self>) {
        if let Some(compared) = &mut self.compared {
            compared.before = view;
            return;
        }
        self.apply_sort(view.sort, cx);
        self.apply_view_mode(view.view, cx);
    }

    /// The user changes the view mode or the sort with `change`: a folder
    /// with a view of its own remembers it, or every folder does (Settings).
    /// Not in flat view, which is a look at the files of all subfolders and
    /// ends when the folder is left.
    pub(super) fn change_view(
        &mut self,
        change: impl FnOnce(&mut Self, &mut Context<Self>),
        cx: &mut Context<Self>,
    ) {
        let before = self.shown_view();
        change(self, cx);
        let changed = self.shown_view() != before;
        if changed && !self.flat.on && self.folder_view.rules.place != Place::Tab {
            self.remember_view(cx);
        }
    }

    /// Flat view was turned off: back to the folder's own view.
    pub(super) fn restore_folder_view(&mut self, cx: &mut Context<Self>) {
        if let Some(view) = self.folder_view.rules.place.view().cloned() {
            self.show_view(view, cx);
        }
    }

    fn remember_view(&mut self, cx: &mut Context<Self>) {
        let Some(folder) = self.location.local_path().map(|p| p.to_path_buf()) else {
            return;
        };
        let view = self.shown_view();
        self.folder_view.rules.place = Place::Own(view.clone());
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
            // The view without it is back once this is seen (`follow`).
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
    use nf_core::SortKey;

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
        assert_eq!(rules.arrive(list(), Place::Tab), list());
        // Switched to Gallery there, on to the next folder.
        let tab = rules.tab_view(gallery());
        assert_eq!(rules.arrive(tab, Place::Tab), gallery());
    }

    #[test]
    fn a_folders_view_stays_behind_when_the_tab_leaves() {
        let mut rules = Rules::default();
        let icons = view(ViewMode::Icons, SortKey::Name);
        assert_eq!(
            rules.arrive(icons.clone(), Place::Own(gallery())),
            gallery()
        );
        assert_eq!(rules.tab_view(gallery()), icons);
        // From one such folder straight to another one.
        let by_size = view(ViewMode::List, SortKey::Size);
        let tab = rules.tab_view(gallery());
        assert_eq!(rules.arrive(tab, Place::Own(by_size.clone())), by_size);
        assert_eq!(rules.tab_view(by_size), icons);
    }

    #[test]
    fn what_was_set_up_before_remembering_belongs_to_the_folder() {
        // The way of issue #59: open Photos, switch to Gallery, remember
        // it, go to Documents. Documents isn't a gallery.
        let mut rules = Rules::default();
        rules.arrive(list(), Place::Tab);
        rules.place = Place::Own(gallery());
        assert_eq!(rules.tab_view(gallery()), list());
    }

    #[test]
    fn listings_of_the_same_folder_follow() {
        let mut other = Rules::default();
        other.arrive(list(), Place::Tab);
        assert_eq!(other.follow(Place::Tab), None);
        assert_eq!(other.follow(Place::Own(gallery())), Some(gallery()));
        assert_eq!(other.follow(Place::Own(gallery())), None);
        // Forgotten: back to the tab's own view.
        assert_eq!(other.follow(Place::Tab), Some(list()));
        assert_eq!(other.tab_view(list()), list());
    }

    #[test]
    fn with_every_view_remembered_other_folders_open_in_the_default_view() {
        let icons = view(ViewMode::Icons, SortKey::DateModified);
        let mut rules = Rules::default();
        // The tab's own view stays aside, for servers and the like.
        assert_eq!(
            rules.arrive(list(), Place::Default(icons.clone())),
            icons.clone()
        );
        assert_eq!(rules.tab_view(icons.clone()), list());
        // Another default view shows at once, and so does a forgotten one.
        assert_eq!(rules.follow(Place::Default(gallery())), Some(gallery()));
        rules.place = Place::Own(list());
        assert_eq!(rules.follow(Place::Default(icons.clone())), Some(icons));
    }

    #[test]
    fn turning_it_on_keeps_what_is_on_screen() {
        let mut rules = Rules::default();
        rules.arrive(list(), Place::Tab);
        let on = Place::Default(list());
        assert!(rules.keeps_shown(&on, &gallery()));
        // Nothing to remember in the default view.
        assert!(!rules.keeps_shown(&on, &list()));
        // Only then: a new default view changes the folders without their own.
        rules.place = on;
        assert!(!rules.keeps_shown(&Place::Default(gallery()), &list()));
    }
}
