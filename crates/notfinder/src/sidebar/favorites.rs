//! Favorites (spec 13, spec 40 F25): Disk Usage (F28), Recents (F27), the
//! Trash (F33), then Home and the standard folders, each shown only if it
//! exists and the user hasn't removed it. Right-click: Open, Remove from
//! Favorites. The user can drag the rows into another order (F37,
//! `favorite_order.rs`, `reorder.rs`); a re-shown row returns to its place.
//!
//! Home is the first folder, as on main before this section was extended
//! (the specs disagree on it; it can be removed like the others).

use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;

use gpui::{
    div, prelude::*, App, Context, Div, DragMoveEvent, EventEmitter, ExternalPaths, IntoElement,
    MouseButton, ParentElement, Render, SharedString, Stateful, Styled, Window,
};
use nf_core::places::StandardPlace;
use nf_macos::drag::{set_drop_badge, DropBadge};

use super::favorite_order::{moved, ordered};
use super::item::{render_row, Disclosure, RowStyle};
use super::reorder::{self, movable, Reorder, Reorderable};
use super::tree::{rows, RowSpec};
use super::{
    emitter, Emit, SectionContext, SidebarEvent, SidebarItem, SidebarSection, SidebarTarget,
};
use crate::actions::file_ops::TrashFiles;
use crate::pane::TabLocation;
use crate::prefs::SidebarPrefs;
use crate::theme::ActiveTheme;
use crate::ui::glyphs::Glyph;

/// The Recents row's id in `sidebar.hidden_favorites` (spec 40 F27). It
/// is not a folder.
pub const RECENTS_ID: &str = "recents";

/// The Disk Usage row's id in `sidebar.hidden_favorites` (spec 40 F28).
/// It comes first by default, above Recents.
pub const DISK_USAGE_ID: &str = "disk-usage";

/// The Trash row's id in `sidebar.hidden_favorites` (spec 40 F33). It
/// comes below Recents by default.
pub const TRASH_ID: &str = "trash";

/// The default Favorites in their default order, with the stable ids stored
/// in `prefs.json` (`sidebar.hidden_favorites`, `sidebar.favorite_order`).
/// Settings › General › Sidebar lists one "Show <Name> in Favorites" switch
/// per entry.
pub const DEFAULT_FAVORITES: [(&str, StandardPlace); 8] = [
    ("home", StandardPlace::Home),
    ("applications", StandardPlace::Applications),
    ("desktop", StandardPlace::Desktop),
    ("documents", StandardPlace::Documents),
    ("downloads", StandardPlace::Downloads),
    ("pictures", StandardPlace::Pictures),
    ("music", StandardPlace::Music),
    ("movies", StandardPlace::Movies),
];

/// A default favorite for Settings: id, label, path.
pub fn default_favorites() -> Vec<(&'static str, String, PathBuf)> {
    DEFAULT_FAVORITES
        .iter()
        .map(|(id, place)| (*id, label(*place, &place.path()), place.path()))
        .collect()
}

/// The Favorites folders the user hasn't removed, top to bottom: label and
/// path, whether they exist or not (the folder picker, F31).
pub fn favorite_folders(prefs: &SidebarPrefs) -> Vec<(String, PathBuf)> {
    let all = DEFAULT_FAVORITES.map(|(id, place)| (id, place.path()));
    shown_ids(&all, prefs)
        .into_iter()
        .filter_map(|id| all.iter().find(|(i, _)| *i == id))
        .map(|(id, path)| (label(Favorites::place(id), path), path.clone()))
        .collect()
}

/// The ids of the rows shown, top to bottom, given the folders that exist
/// (pure, see the tests).
fn shown_ids(existing: &[(&'static str, PathBuf)], prefs: &SidebarPrefs) -> Vec<&'static str> {
    ordered(&prefs.favorite_order)
        .into_iter()
        .filter(|id| {
            let folder = DEFAULT_FAVORITES.iter().any(|(i, _)| i == id);
            !folder || existing.iter().any(|(i, _)| i == id)
        })
        .filter(|id| !prefs.is_favorite_hidden(id))
        .collect()
}

fn label(place: StandardPlace, path: &std::path::Path) -> String {
    match place {
        StandardPlace::Home => nf_core::entry::display_name(path),
        other => other.label().to_string(),
    }
}

pub struct Favorites {
    /// Defaults whose folders exist.
    existing: Vec<(&'static str, PathBuf)>,
    context: SectionContext,
    /// A file drag is over the Trash row (it shows the move badge).
    over_trash: Rc<Cell<bool>>,
    /// The row being dragged to another place (F37).
    reorder: Reorder<&'static str>,
}

impl EventEmitter<SidebarEvent> for Favorites {}

impl Favorites {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let all: Vec<(&'static str, PathBuf)> = DEFAULT_FAVORITES
            .iter()
            .map(|(id, place)| (*id, place.path()))
            .collect();
        let check = all.clone();
        // Drop folders that don't exist, off the main thread.
        let check = cx
            .background_executor()
            .spawn(async move { check.into_iter().filter(|(_, p)| p.is_dir()).collect() });
        cx.spawn(async move |this, cx| {
            let existing: Vec<_> = check.await;
            this.update(cx, |this, cx| {
                this.existing = existing;
                cx.notify();
            })
            .ok();
        })
        .detach();
        Favorites {
            existing: all,
            context: SectionContext::default(),
            over_trash: Rc::default(),
            reorder: Reorder::default(),
        }
    }

    /// The ids of the rows shown, top to bottom.
    fn shown(&self, cx: &App) -> Vec<&'static str> {
        shown_ids(&self.existing, &crate::prefs::prefs(cx).sidebar)
    }

    fn place(id: &str) -> StandardPlace {
        DEFAULT_FAVORITES
            .iter()
            .find(|(i, _)| *i == id)
            .map(|(_, p)| *p)
            .unwrap_or(StandardPlace::Home)
    }
}

impl SidebarSection for Favorites {
    fn id(&self) -> &'static str {
        "favorites"
    }

    fn title(&self) -> SharedString {
        "Favorites".into()
    }

    fn set_context(&mut self, context: &SectionContext, cx: &mut Context<Self>) {
        self.context = context.clone();
        cx.notify();
    }

    fn is_visible(&self, cx: &App) -> bool {
        !self.shown(cx).is_empty()
    }
}

impl Favorites {
    /// The Disk Usage row: a treemap glyph, "Disk Usage", the home
    /// folder's disk usage on click.
    fn disk_usage_row(&self, emit: &Emit, cx: &mut App) -> Stateful<Div> {
        let location = TabLocation::disk_usage(nf_core::places::home_dir());
        let item = SidebarItem {
            id: "fav-disk-usage".into(),
            label: "Disk Usage".into(),
            path: None,
            glyph: None,
            location: location.clone(),
        };
        let style = RowStyle {
            disclosure: if self.context.explorer_tree {
                Disclosure::Spacer
            } else {
                Disclosure::None
            },
            tooltip: Some("What takes up the space on this Mac".into()),
            icon: Some(Glyph::DiskUsage),
            ..RowStyle::default()
        };
        let (click, menu) = (emit.clone(), emit.clone());
        render_row(&item, &self.context, style, cx, move |_, _, cx| {
            click(SidebarEvent::Navigate(location.clone()), cx)
        })
        .on_mouse_down(MouseButton::Right, move |event, _, cx| {
            cx.stop_propagation();
            menu(
                SidebarEvent::ContextMenu {
                    position: event.position,
                    target: SidebarTarget::DiskUsage,
                },
                cx,
            );
        })
    }

    /// The Recents row: a clock, "Recents", the Recents list on click.
    fn recents_row(&self, emit: &Emit, cx: &mut App) -> Stateful<Div> {
        let item = SidebarItem {
            id: "fav-recents".into(),
            label: "Recents".into(),
            path: None,
            glyph: None,
            location: TabLocation::Recents,
        };
        let style = RowStyle {
            disclosure: if self.context.explorer_tree {
                Disclosure::Spacer
            } else {
                Disclosure::None
            },
            tooltip: Some("Files you opened lately".into()),
            icon: Some(Glyph::Clock),
            ..RowStyle::default()
        };
        let (click, menu) = (emit.clone(), emit.clone());
        render_row(&item, &self.context, style, cx, move |_, _, cx| {
            click(SidebarEvent::Navigate(TabLocation::Recents), cx)
        })
        .on_mouse_down(MouseButton::Right, move |event, _, cx| {
            cx.stop_propagation();
            menu(
                SidebarEvent::ContextMenu {
                    position: event.position,
                    target: SidebarTarget::Recents,
                },
                cx,
            );
        })
    }
}

impl Favorites {
    /// The Trash row: opens the Trash on click; files dropped on it go to
    /// the Trash.
    fn trash_row(&self, emit: &Emit, cx: &mut App) -> Stateful<Div> {
        let item = SidebarItem {
            id: "fav-trash".into(),
            label: nf_core::trash::TRASH_LABEL.into(),
            path: None,
            glyph: None,
            location: TabLocation::Trash,
        };
        let style = RowStyle {
            disclosure: if self.context.explorer_tree {
                Disclosure::Spacer
            } else {
                Disclosure::None
            },
            tooltip: Some("Deleted files, until you empty the Trash".into()),
            icon: Some(Glyph::Trash),
            ..RowStyle::default()
        };
        let tint = cx.theme().accent.opacity(0.2);
        let over = self.over_trash.clone();
        let (click, menu) = (emit.clone(), emit.clone());
        render_row(&item, &self.context, style, cx, move |_, _, cx| {
            click(SidebarEvent::Navigate(TabLocation::Trash), cx)
        })
        .on_mouse_down(MouseButton::Right, move |event, _, cx| {
            cx.stop_propagation();
            menu(
                SidebarEvent::ContextMenu {
                    position: event.position,
                    target: SidebarTarget::Trash,
                },
                cx,
            );
        })
        .drag_over::<ExternalPaths>(move |style, _, _, _| style.bg(tint))
        .on_drag_move::<ExternalPaths>(move |event: &DragMoveEvent<ExternalPaths>, window, _| {
            let inside = event.bounds.contains(&event.event.position);
            if inside {
                if let Some(view) = crate::ops::ns_view(window) {
                    // SAFETY: the window's own content view, on the main
                    // thread.
                    unsafe { nf_macos::drag::install_drop_badge_hook(view) };
                }
                set_drop_badge(DropBadge::Move);
            } else if over.get() {
                set_drop_badge(DropBadge::Copy);
            }
            over.set(inside);
        })
        .on_drop::<ExternalPaths>(|paths, window, cx| {
            let paths = paths.paths().to_vec();
            window.dispatch_action(Box::new(TrashFiles { paths }), cx);
        })
    }
}

impl Favorites {
    /// The row of Favorite `id`, and its expanded subfolders (F01).
    fn block(&self, id: &'static str, emit: &Emit, cx: &mut Context<Self>) -> Div {
        let block = div().flex().flex_col().gap_px();
        // Disk Usage, Recents and the Trash aren't folders.
        let row = match id {
            DISK_USAGE_ID => Some((self.disk_usage_row(emit, cx), "Disk Usage")),
            RECENTS_ID => Some((self.recents_row(emit, cx), "Recents")),
            TRASH_ID => Some((self.trash_row(emit, cx), nf_core::trash::TRASH_LABEL)),
            _ => None,
        };
        if let Some((row, label)) = row {
            return block.child(movable(id, label.into(), cx)(row));
        }
        let Some((_, path)) = self.existing.iter().find(|(i, _)| *i == id) else {
            return block;
        };
        let label: SharedString = label(Self::place(id), path).into();
        let item = SidebarItem {
            id: SharedString::from(format!("fav-{id}")).into(),
            label: label.clone(),
            path: Some(path.clone()),
            glyph: None,
            location: TabLocation::Local(path.clone()),
        };
        let spec =
            RowSpec::folder("favorites", item, path.clone()).with_menu(SidebarTarget::Favorite {
                id,
                path: path.clone(),
            });
        let movable = movable(id, label, cx);
        block.children(rows(spec, &self.context, emit, cx, movable))
    }
}

impl Reorderable for Favorites {
    type Key = &'static str;

    fn reorder(&mut self) -> &mut Reorder<&'static str> {
        &mut self.reorder
    }

    fn dropped(
        &mut self,
        id: &'static str,
        edge: usize,
        shown: &[&'static str],
        cx: &mut Context<Self>,
    ) {
        let saved = &crate::prefs::prefs(cx).sidebar.favorite_order;
        let order = moved(saved, shown, id, edge);
        crate::prefs::update(cx, move |p| p.sidebar.favorite_order = order);
    }
}

impl Render for Favorites {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let emit = emitter(cx);
        let blocks = self
            .shown(cx)
            .into_iter()
            .map(|id| (id, self.block(id, &emit, cx)))
            .collect();
        reorder::rows(self, blocks, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn existing() -> Vec<(&'static str, PathBuf)> {
        DEFAULT_FAVORITES
            .iter()
            .map(|(id, place)| (*id, place.path_in(std::path::Path::new("/Users/me"))))
            .collect()
    }

    #[test]
    fn all_show_in_order_when_nothing_is_hidden() {
        assert_eq!(
            shown_ids(&existing(), &SidebarPrefs::default()),
            vec![
                "disk-usage",
                "recents",
                "trash",
                "home",
                "applications",
                "desktop",
                "documents",
                "downloads",
                "pictures",
                "music",
                "movies"
            ]
        );
    }

    #[test]
    fn hidden_ones_are_left_out_and_come_back_in_place() {
        let all = existing();
        let mut prefs = SidebarPrefs::default();
        prefs.set_favorite_hidden("music", true);
        prefs.set_favorite_hidden("movies", true);
        prefs.set_favorite_hidden("music", true);
        assert_eq!(prefs.hidden_favorites.len(), 2);
        let shown = shown_ids(&all, &prefs);
        assert!(!shown.contains(&"music") && !shown.contains(&"movies"));
        assert_eq!(shown.last(), Some(&"pictures"));
        prefs.set_favorite_hidden("music", false);
        assert_eq!(shown_ids(&all, &prefs).last(), Some(&"music"));
    }

    #[test]
    fn folders_that_do_not_exist_are_left_out() {
        let mut some = existing();
        some.retain(|(id, _)| *id != "home");
        let shown = shown_ids(&some, &SidebarPrefs::default());
        assert_eq!(
            shown[..4],
            ["disk-usage", "recents", "trash", "applications"]
        );
    }

    #[test]
    fn the_folder_picker_follows_the_order() {
        let mut prefs = SidebarPrefs {
            favorite_order: vec!["downloads".into(), "trash".into(), "desktop".into()],
            ..SidebarPrefs::default()
        };
        prefs.set_favorite_hidden("home", true);
        let folders = favorite_folders(&prefs);
        let labels: Vec<&str> = folders.iter().map(|(label, _)| label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "Downloads",
                "Desktop",
                "Applications",
                "Documents",
                "Pictures",
                "Music",
                "Movies"
            ]
        );
    }
}
