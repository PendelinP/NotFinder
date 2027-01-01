//! Compare Folders in the window (spec 44): when it can start, how long it
//! lasts, Swap Sides, and the files to copy. The comparison itself is in
//! `crate::compare`.

use std::path::{Path, PathBuf};
use std::time::Instant;

use gpui::{prelude::*, App, Context, Div, Entity, Stateful, Subscription, Window};
use nf_core::ops::Mode;
use nf_core::Entry;
use nf_i18n::tr;

use super::Workspace;
use crate::actions::compare as act;
use crate::compare::{Comparison, ComparisonEvent, Role};
use crate::pane::split::{self, SplitAnimation};
use crate::pane::toolbar::CompareButton;
use crate::pane::{Pane, TabLocation};
use crate::ui::{MenuEntry, MenuItem};

/// The comparison of a window, shown or paused.
pub(super) struct Compared {
    comparison: Entity<Comparison>,
    _events: Subscription,
}

pub(super) fn register(element: Stateful<Div>, cx: &mut Context<Workspace>) -> Stateful<Div> {
    element
        .on_action(cx.listener(|ws, _: &act::CompareFolders, _, cx| ws.toggle_comparison(cx)))
        .on_action(cx.listener(|ws, _: &act::SwapSides, window, cx| ws.swap_sides(window, cx)))
        .on_action(cx.listener(|ws, _: &act::ToggleOnlyDifferences, _, cx| {
            if let Some(comparison) = ws.comparison_or_hint(cx) {
                comparison.update(cx, |c, cx| c.toggle_only_differences(cx));
            }
        }))
        .on_action(cx.listener(|ws, _: &act::ToggleSubfolders, _, cx| {
            if let Some(comparison) = ws.comparison_or_hint(cx) {
                comparison.update(cx, |c, cx| c.toggle_subfolders(cx));
            }
        }))
        .on_action(cx.listener(|ws, _: &act::ToggleContents, _, cx| {
            if let Some(comparison) = ws.comparison_or_hint(cx) {
                let by_contents = comparison.read(cx).by_contents();
                comparison.update(cx, |c, cx| c.compare_by(!by_contents, cx));
            }
        }))
        .on_action(cx.listener(|ws, action: &act::CompareBy, _, cx| {
            if let Some(comparison) = ws.comparison_or_hint(cx) {
                comparison.update(cx, |c, cx| c.compare_by(action.contents, cx));
            }
        }))
        .on_action(
            cx.listener(|ws, action: &act::ShowCompareByMenu, window, cx| {
                if let Some(comparison) = ws.comparison(cx) {
                    let entries = compare_by_menu(comparison.read(cx).by_contents());
                    ws.show_menu(entries, action.position, window, cx);
                }
            }),
        )
        .on_action(
            cx.listener(|ws, _: &act::SelectToCopy, window, cx| ws.select_to_copy(window, cx)),
        )
        .on_action(cx.listener(|ws, _: &act::CopyAcross, window, cx| ws.copy_across(window, cx)))
        .on_action(
            cx.listener(|ws, action: &act::CompareTwoFolders, window, cx| {
                let folders = [action.master.clone(), action.copy.clone()];
                ws.compare_two_folders(folders, window, cx)
            }),
        )
}

/// Why the folders of the panes can't be compared.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Refusal {
    NotSplit,
    /// A server or a phone.
    Remote,
    /// Search results, Settings, ….
    NoFolder,
    SameFolder,
}

impl Refusal {
    fn text(self) -> &'static str {
        match self {
            Refusal::NotSplit => tr(
                "To compare two folders, show them side by side first: drag a tab to the right. \
                 Or select two folders and choose Compare 2 Folders in the right-click menu.",
            ),
            Refusal::Remote => tr("Folders on servers and phones can't be compared yet"),
            Refusal::NoFolder => tr("To compare them, both sides must show a folder"),
            Refusal::SameFolder => tr("Both sides show the same folder"),
        }
    }
}

/// Whether the places the panes show can be compared.
fn refusal(places: &[&TabLocation]) -> Option<Refusal> {
    let [left, right] = places else {
        return Some(Refusal::NotSplit);
    };
    if places.iter().any(|p| matches!(p, TabLocation::Remote(_))) {
        return Some(Refusal::Remote);
    }
    match (left.local_path(), right.local_path()) {
        (Some(left), Some(right)) if left == right => Some(Refusal::SameFolder),
        (Some(_), Some(_)) => None,
        _ => Some(Refusal::NoFolder),
    }
}

/// Where one of the two compared tabs is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Place {
    /// It is still a tab of its pane.
    exists: bool,
    /// It is the one its pane shows.
    in_front: bool,
    /// It still shows the folder that is compared.
    on_folder: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Standing {
    Shown,
    /// One side shows something else for now: going back compares again.
    Paused,
    Over,
}

/// Whether the comparison goes on (spec 44 "How long it lasts").
fn standing(places: [Place; 2]) -> Standing {
    if places.iter().any(|p| !p.exists) || places.iter().all(|p| !p.on_folder) {
        Standing::Over
    } else if places.iter().all(|p| p.in_front && p.on_folder) {
        Standing::Shown
    } else {
        Standing::Paused
    }
}

/// The selection, in the order of the list, if it is two folders.
pub(super) fn two_folders(selected: &[&Entry]) -> Option<[PathBuf; 2]> {
    match selected {
        [first, second] if first.is_navigable_dir() && second.is_navigable_dir() => {
            Some([first.path.clone(), second.path.clone()])
        }
        _ => None,
    }
}

/// "Compare 2 Folders" for two selected folders, in the order of the list:
/// the first one becomes the master.
pub(super) fn menu_entry(folders: Option<[PathBuf; 2]>) -> Option<MenuEntry> {
    let [master, copy] = folders?;
    let action = act::CompareTwoFolders { master, copy };
    Some(MenuEntry::item(tr("Compare 2 Folders"), action))
}

/// "Compare by" in the bar below the lists.
fn compare_by_menu(by_contents: bool) -> Vec<MenuEntry> {
    let item = |text, contents| {
        let item = MenuItem::new(text, act::CompareBy { contents });
        item.checked(contents == by_contents)
    };
    vec![
        item(tr("Date & Size"), false).into(),
        item(tr("Contents"), true)
            .hint(tr("reads the files"))
            .into(),
    ]
}

impl Workspace {
    /// The comparison the window shows, if any.
    pub(super) fn comparison(&self, cx: &App) -> Option<Entity<Comparison>> {
        let compared = self.chrome.compared.as_ref()?;
        let paused = compared.comparison.read(cx).is_paused();
        (!paused).then(|| compared.comparison.clone())
    }

    fn comparison_or_hint(&self, cx: &mut Context<Self>) -> Option<Entity<Comparison>> {
        let comparison = self.comparison(cx);
        if comparison.is_none() {
            crate::notices::show(cx, tr("Compare two folders first"));
        }
        comparison
    }

    fn comparison_refusal(&self, cx: &App) -> Option<Refusal> {
        let tabs = self.panes.iter().map(|p| p.read(cx).active_tab().read(cx));
        refusal(&tabs.map(|tab| tab.location()).collect::<Vec<_>>())
    }

    /// The toolbar's button (spec 44 "Starting").
    pub(super) fn compare_button(&self, cx: &App) -> CompareButton {
        if !self.is_split() {
            return CompareButton::Hidden;
        }
        if self.comparison(cx).is_some() {
            return CompareButton::On;
        }
        match self.comparison_refusal(cx) {
            Some(why) => CompareButton::Unavailable(why.text()),
            None => CompareButton::Off,
        }
    }

    fn toggle_comparison(&mut self, cx: &mut Context<Self>) {
        if self.comparison(cx).is_some() {
            self.end_comparison(cx);
        } else if let Some(why) = self.comparison_refusal(cx) {
            crate::notices::show(cx, why.text());
        } else {
            self.start_comparison(cx);
        }
    }

    fn start_comparison(&mut self, cx: &mut Context<Self>) {
        self.end_comparison(cx);
        let [left, right] = self.panes.as_slice() else {
            return;
        };
        let tabs = [left, right].map(|pane| pane.read(cx).active_tab().clone());
        let sort = self
            .active_listing(cx)
            .map(|listing| listing.read(cx).sort())
            .unwrap_or_default();
        let Some(comparison) = Comparison::start(tabs, sort, cx) else {
            return;
        };
        self.chrome.compared = Some(Compared {
            _events: cx.subscribe(&comparison, Self::on_comparison_event),
            comparison,
        });
        cx.notify();
    }

    pub(super) fn end_comparison(&mut self, cx: &mut Context<Self>) {
        if let Some(compared) = self.chrome.compared.take() {
            compared.comparison.update(cx, |c, cx| c.pause(cx));
            cx.notify();
        }
    }

    fn on_comparison_event(
        &mut self,
        comparison: Entity<Comparison>,
        event: &ComparisonEvent,
        cx: &mut Context<Self>,
    ) {
        let compared = self.chrome.compared.as_ref();
        if compared.is_none_or(|c| c.comparison != comparison) {
            return;
        }
        self.end_comparison(cx);
        match event {
            ComparisonEvent::SameFolder => {
                crate::notices::show(cx, Refusal::SameFolder.text());
            }
            ComparisonEvent::EndWith { listing, view } => {
                listing.update(cx, |listing, cx| listing.set_view_mode(*view, cx));
            }
        }
    }

    /// Pause, continue or end the comparison after the panes changed.
    pub(super) fn sync_comparison(&mut self, cx: &mut Context<Self>) {
        let Some(compared) = &self.chrome.compared else {
            return;
        };
        let comparison = compared.comparison.clone();
        let place = |role: Role| {
            let comparison = comparison.read(cx);
            let tab = comparison.tab(role);
            let pane = self.panes.get(role as usize).map(|pane| pane.read(cx));
            let is_split = self.is_split();
            Place {
                exists: is_split && pane.is_some_and(|p| p.tabs().any(|t| t == tab)),
                in_front: is_split && pane.is_some_and(|p| p.active_tab() == tab),
                on_folder: comparison.is_on_folder(role, cx),
            }
        };
        match standing([place(Role::Master), place(Role::Copy)]) {
            Standing::Shown => comparison.update(cx, |c, cx| c.resume(cx)),
            Standing::Paused => comparison.update(cx, |c, cx| c.pause(cx)),
            Standing::Over => self.end_comparison(cx),
        }
    }

    /// The two tabs change places, so that the master stays on the left.
    fn swap_sides(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(comparison) = self.comparison_or_hint(cx) else {
            return;
        };
        let [left, right] = self.panes.as_slice() else {
            return;
        };
        let (left, right) = (left.clone(), right.clone());
        let copy = comparison.read(cx).tab(Role::Copy).clone();
        let master = left.update(cx, |pane, cx| pane.replace_active(copy, window, cx));
        right.update(cx, |pane, cx| pane.replace_active(master, window, cx));
        comparison.update(cx, |c, cx| c.swap_sides(cx));
        self.sync_active(window, cx);
        self.active_pane().read(cx).focus_active(window, cx);
    }

    /// Select what brings the copy up to date, in the master's list.
    fn select_to_copy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(comparison) = self.comparison_or_hint(cx) else {
            return;
        };
        let (listing, items) = {
            let comparison = comparison.read(cx);
            let listing = comparison.listing(Role::Master).clone();
            (listing, comparison.to_copy().to_vec())
        };
        self.activate_pane(0, window, cx);
        self.active_pane().read(cx).focus_active(window, cx);
        listing.update(cx, |l, cx| l.select_entries(&items, cx));
    }

    /// Copy what is selected in the master, each item into the folder it
    /// belongs to. What the copy has already is left out.
    fn copy_across(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(comparison) = self.comparison_or_hint(cx) else {
            return;
        };
        let (items, folders) = {
            let comparison = comparison.read(cx);
            let items = comparison.items_to_copy(cx);
            (items.len(), comparison.folders_across(Role::Master, items))
        };
        if items == 0 {
            crate::notices::show(cx, tr("Select on the left what you want to copy"));
            return;
        }
        // The copies are selected in the other pane, as with Copy to Other
        // Pane.
        self.activate_pane(0, window, cx);
        self.transfer_into_folders(Mode::Copy, folders, window, cx);
    }

    /// Open two folders side by side in new tabs and compare them.
    fn compare_two_folders(
        &mut self,
        folders: [PathBuf; 2],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.end_comparison(cx);
        let [master, copy] = folders.map(TabLocation::Local);
        let add = |pane: &Entity<Pane>, at, window: &mut Window, cx: &mut Context<Self>| {
            pane.update(cx, |pane, cx| {
                let next = pane.active_index() + 1;
                pane.insert_tab(next, at, window, cx)
            });
        };
        add(&self.panes[0].clone(), master, window, cx);
        if let Some(right) = self.panes.get(1).cloned() {
            add(&right, copy, window, cx);
        } else {
            let pane = cx.new(|cx| Pane::new(copy, window, cx));
            self.insert_pane(1, pane, window, cx);
            self.chrome.split.ratio = split::DEFAULT_RATIO;
            self.chrome.split.animation = Some(SplitAnimation::Opening {
                started: Instant::now(),
            });
        }
        self.activate_pane(0, window, cx);
        self.active_pane().read(cx).focus_active(window, cx);
        self.start_comparison(cx);
    }

    /// The folders "Copy to Other Pane" puts `sources` into: while comparing,
    /// each keeps the subfolder it has below the active pane's folder.
    pub(super) fn folders_across(
        &self,
        sources: Vec<PathBuf>,
        other: &Path,
        cx: &App,
    ) -> Vec<nf_core::compare::IntoFolder> {
        let role = match self.active_pane {
            0 => Role::Master,
            _ => Role::Copy,
        };
        match self.comparison(cx) {
            Some(comparison) => comparison.read(cx).folders_across(role, sources),
            None => vec![(other.to_path_buf(), sources)],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn local(path: &str) -> TabLocation {
        TabLocation::Local(path.into())
    }

    #[test]
    fn two_different_folders_can_be_compared() {
        let (mac, backup) = (local("/Users/me/Trip"), local("/Volumes/Backup/Trip"));
        let settings = TabLocation::Settings;
        for (places, expected) in [
            (vec![&mac], Some(Refusal::NotSplit)),
            (vec![&mac, &backup], None),
            (vec![&mac, &mac], Some(Refusal::SameFolder)),
            (vec![&mac, &settings], Some(Refusal::NoFolder)),
            (vec![&TabLocation::Trash, &backup], Some(Refusal::NoFolder)),
        ] {
            assert_eq!(refusal(&places), expected);
        }
    }

    #[test]
    fn a_comparison_waits_while_one_side_shows_something_else() {
        let here = Place {
            exists: true,
            in_front: true,
            on_folder: true,
        };
        let other_tab = Place {
            in_front: false,
            ..here
        };
        let other_folder = Place {
            on_folder: false,
            ..here
        };
        let closed = Place {
            exists: false,
            ..other_tab
        };
        for (places, expected) in [
            ([here, here], Standing::Shown),
            ([here, other_tab], Standing::Paused),
            ([other_folder, here], Standing::Paused),
            ([other_tab, other_tab], Standing::Paused),
            ([other_folder, other_folder], Standing::Over),
            ([here, closed], Standing::Over),
        ] {
            assert_eq!(standing(places), expected, "{places:?}");
            let [a, b] = places;
            assert_eq!(standing([b, a]), expected, "the same on the other side");
        }
    }
}
