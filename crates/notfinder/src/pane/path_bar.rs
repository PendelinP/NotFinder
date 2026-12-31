//! The path bar under the tab strip (spec 14 "Path bar", "Breadcrumb"):
//! back/forward/up, the breadcrumb (or the path editor while editing), and
//! the pane toolbar on the right. Right-click anywhere opens the path bar
//! menu.

use gpui::{
    div, prelude::*, px, Action, Context, Div, IntoElement, MouseButton, MouseDownEvent,
    ParentElement, Pixels, SharedString, Stateful, Styled, Window,
};
use nf_i18n::{tf, tr};

use super::location::TabLocation;
use super::tab::{Tab, TabEvent};
use crate::actions::search::{EditSearch, SaveSearch};
use crate::actions::smart_folders::EditSmartFolder;
use crate::dialogs::common;
use crate::search::saved;
use crate::theme::ActiveTheme;
use crate::ui::glyphs::Glyph;
use crate::ui::{icon_button, tooltip};

/// Height of the path bar with the line below it.
pub(super) const HEIGHT: Pixels = px(31.);

pub(super) fn render(tab: &Tab, window: &mut Window, cx: &mut Context<Tab>) -> impl IntoElement {
    let theme = cx.theme().clone();
    let back = icon_button("path-back", Glyph::ChevronLeft, tab.can_go_back(), cx)
        .tooltip(tooltip(tr("Back")))
        .on_click(cx.listener(|tab, _, _, cx| tab.go_back(cx)));
    let forward = icon_button(
        "path-forward",
        Glyph::ChevronRight,
        tab.can_go_forward(),
        cx,
    )
    .tooltip(tooltip(tr("Forward")))
    .on_click(cx.listener(|tab, _, _, cx| tab.go_forward(cx)));
    let up = icon_button("path-up", Glyph::ArrowUp, tab.can_go_to_parent(), cx)
        .tooltip(tooltip(up_tooltip(tab, cx)))
        .on_click(cx.listener(|tab, _, _, cx| tab.go_to_parent(cx)));
    let middle = match &tab.path_editor {
        Some(editor) => {
            let border = if editor.invalid {
                theme.error
            } else {
                theme.accent
            };
            div()
                .flex_1()
                .min_w_0()
                .h(px(22.))
                .px(px(8.))
                .flex()
                .items_center()
                .rounded(px(5.))
                .bg(theme.surface)
                .border_1()
                .border_color(border)
                .text_size(px(13.))
                .child(editor.input.clone())
                .into_any_element()
        }
        None => breadcrumb(tab, window, cx).into_any_element(),
    };

    div()
        .id("path-bar")
        .flex_none()
        .h(HEIGHT)
        .flex()
        .flex_row()
        .items_center()
        .gap(px(4.))
        .px(px(8.))
        .py(px(4.))
        .bg(theme.tab_bar)
        .border_b_1()
        .border_color(theme.border)
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(|_, event: &MouseDownEvent, _, cx| {
                cx.stop_propagation();
                cx.emit(TabEvent::PathBarMenu {
                    position: event.position,
                });
            }),
        )
        .child(back)
        .child(forward)
        .child(up)
        .child(middle)
        .children(search_buttons(tab, cx))
        .when(
            tab.location().is_folder() || tab.location().is_results(),
            |d| d.child(super::toolbar::render(tab, window, cx)),
        )
}

/// "Edit…" in a results tab, and "Save Search…" until its search is saved
/// (spec 40 F14), or "Edit in Finder…" for a Smart Folder (F43), unless the
/// pane is narrow: the empty-area menu has them, too. A Find Files tab has
/// its form to edit the search.
fn search_buttons(tab: &Tab, cx: &Context<Tab>) -> Vec<Stateful<Div>> {
    let width = tab
        .listing()
        .map_or(0., |l| f32::from(l.read(cx).measured_width()));
    let layout = super::toolbar::layout_for(width, false);
    if layout.hide_extras {
        return Vec::new();
    }
    let button = |id: &'static str, label: &'static str, hint: &'static str| {
        common::button(id, label, common::ButtonKind::Normal, true, cx)
            .h(px(22.))
            .px(px(9.))
            .text_size(px(12.))
            .tooltip(tooltip(hint))
    };
    let query = match tab.location() {
        TabLocation::SearchResults(query) => query,
        // Without results the error has the buttons that help.
        TabLocation::SmartFolder(path) if !tab.has_failed(cx) => {
            let action = EditSmartFolder { path: path.clone() };
            let hint = tr("Change in Finder what this Smart Folder searches for");
            let label = match layout.fold_views {
                true => tr("Edit…"),
                false => tr("Edit in Finder…"),
            };
            return vec![button("edit-smart-folder", label, hint)
                .on_click(move |_, window, cx| window.dispatch_action(action.boxed_clone(), cx))];
        }
        _ => return Vec::new(),
    };
    let edit = query.find.is_none().then(|| {
        let hint = tr("Change what this search looks for, and where");
        button("edit-search", tr("Edit…"), hint)
            .on_click(|_, window, cx| window.dispatch_action(Box::new(EditSearch), cx))
    });
    let save = saved::offers_saving(tab.location(), cx).then(|| {
        let hint = tr("Keep this search in the sidebar");
        // Little space: leave some for what was searched.
        let label = match layout.fold_views {
            true => tr("Save…"),
            false => tr("Save Search…"),
        };
        button("save-search", label, hint)
            .on_click(|_, window, cx| window.dispatch_action(Box::new(SaveSearch), cx))
    });
    edit.into_iter().chain(save).collect()
}

/// Segments from the disk root to the deepest folder visited along the
/// current path; the ones after the current folder (the forward tail) are
/// dim. Click a segment to go there, the current one for its actions, the
/// empty space after the last one to edit the path.
/// "Up to “Documents”", like Explorer's Up button; "Enclosing Folder" at
/// the top, where the button is disabled.
fn up_tooltip(tab: &Tab, cx: &Context<Tab>) -> SharedString {
    match tab.location().parent() {
        Some(parent) => {
            let boot = crate::sidebar::boot_volume_name(cx);
            tf!("Up to “{}”", parent.title(&boot)).into()
        }
        None => tr("Enclosing Folder").into(),
    }
}

fn breadcrumb(tab: &Tab, window: &mut Window, cx: &mut Context<Tab>) -> impl IntoElement {
    let theme = cx.theme().clone();
    let boot = crate::sidebar::boot_volume_name(cx);
    let current = current_index(tab.location());
    let segments = segments(&tab.deepest, &boot);
    let named = named_search(tab.location(), cx).or_else(|| smart_folder(tab, &boot, cx));
    let (segments, detail) = match named {
        Some((name, detail)) => (vec![(name, tab.location().clone())], Some(detail)),
        None => (segments, None),
    };
    let hover = theme.tab_hover;
    let is_local = tab.location().local_path().is_some();
    let children = segments
        .into_iter()
        .enumerate()
        .flat_map(|(i, (label, location))| {
            let separator = (i > 0).then(|| {
                div()
                    .flex_none()
                    .px(px(2.))
                    .text_color(theme.text_dim)
                    .child("/")
            });
            let color = match i.cmp(&current) {
                std::cmp::Ordering::Less => theme.text_muted,
                std::cmp::Ordering::Equal => theme.text,
                std::cmp::Ordering::Greater => theme.text_dim,
            };
            let text_hover = theme.text;
            let segment = div()
                .id(("crumb", i))
                .flex_none()
                .h(px(20.))
                .px(px(4.))
                .flex()
                .items_center()
                .rounded(px(4.))
                .whitespace_nowrap()
                .text_color(color)
                .cursor_pointer()
                .hover(move |s| s.bg(hover).text_color(text_hover))
                .child(label);
            let segment = if i == current {
                segment
                    .when(is_local, |d| {
                        d.tooltip(tooltip(tr("Actions for this folder…")))
                    })
                    .on_click(cx.listener(move |tab, event: &gpui::ClickEvent, _, cx| {
                        if tab.location().local_path().is_some() {
                            cx.emit(TabEvent::FolderActions {
                                position: event.position(),
                            });
                        }
                    }))
            } else {
                segment.on_click(cx.listener(move |tab, _, _, cx| {
                    tab.navigate(location.clone(), None, cx);
                }))
            };
            [
                separator.map(|s| s.into_any_element()),
                Some(segment.into_any_element()),
            ]
            .into_iter()
            .flatten()
        })
        .collect::<Vec<_>>();
    tab.follow_crumb_width();
    tab.apply_crumb_reveal();
    if tab.crumb_reveal_frames.get() > 0 {
        window.request_animation_frame();
    }
    div()
        .id("breadcrumb")
        .flex_1()
        .min_w_0()
        .h(px(22.))
        .flex()
        .flex_row()
        .items_center()
        .overflow_x_scroll()
        .track_scroll(&tab.breadcrumb_scroll)
        .text_size(px(13.))
        .children(children)
        .when_some(detail, |d, detail| {
            d.child(
                div()
                    .flex_none()
                    .whitespace_nowrap()
                    .text_color(theme.text_muted)
                    .child(detail),
            )
        })
        .child(
            div()
                .id("breadcrumb-empty")
                .flex_1()
                .min_w(px(24.))
                .h_full()
                .cursor_text()
                .on_click(cx.listener(|tab, _, window, cx| {
                    tab.edit_path(window, cx);
                })),
        )
}

/// A saved search with a name: the name, and what it looks for behind it.
fn named_search(location: &TabLocation, cx: &gpui::App) -> Option<(SharedString, SharedString)> {
    let search = saved::shown_in(location, cx)?;
    let detail = match (&search.find, location) {
        (Some(_), TabLocation::SearchResults(query)) => {
            tf!("Find Files in “{}”", query.find.as_ref()?.folder())
        }
        _ => search.summary(),
    };
    Some((search.name?.into(), format!("· {detail}").into()))
}

/// The name of a Smart Folder, and where it looks behind it (spec 40 F43).
fn smart_folder(
    tab: &Tab,
    boot_name: &str,
    cx: &gpui::App,
) -> Option<(SharedString, SharedString)> {
    let listing = tab.listing()?.read(cx);
    let name = nf_search::smart_folders::name(listing.smart_folder()?);
    let places = listing.smart_folder_places();
    let detail = crate::smart_folders::describe(places.as_deref(), boot_name);
    Some((name.into(), format!("· {detail}").into()))
}

/// Index of the current folder's segment: the number of its ancestors.
fn current_index(location: &TabLocation) -> usize {
    std::iter::successors(location.parent(), |l| l.parent()).count()
}

/// Labels and locations of the breadcrumb, root first.
fn segments(location: &TabLocation, boot_name: &str) -> Vec<(SharedString, TabLocation)> {
    // Find Files names the searched folder (spec 40 F32).
    if let TabLocation::SearchResults(super::location::SearchQuery {
        find: Some(find), ..
    }) = location
    {
        let label = tf!("Find Files in “{}”", find.folder());
        return vec![(label.into(), location.clone())];
    }
    // A results tab shows its query instead of a path (spec 40 F19).
    if let TabLocation::SearchResults(query) = location {
        let label = match &query.scope {
            Some(folder) => tf!(
                "Search results for “{}” in all of {}",
                query.text,
                nf_core::entry::display_name(folder)
            ),
            None => tf!("Search results for “{}”", query.text),
        };
        return vec![(label.into(), location.clone())];
    }
    // Duplicates name the searched folder (spec 40 F29).
    if let TabLocation::Duplicates(root) = location {
        let name = super::location::folder_name(root, boot_name);
        return vec![(tf!("Duplicates in “{name}”").into(), location.clone())];
    }
    let mut out = Vec::new();
    let mut current = Some(location.clone());
    while let Some(loc) = current {
        // Disk usage segments are plain folder names (spec 40 F28).
        let label = match &loc {
            TabLocation::DiskUsage(place) => place.name(boot_name),
            _ => loc.title(boot_name),
        };
        current = loc.parent();
        out.push((label.into(), loc));
    }
    out.reverse();
    out
}

impl Tab {
    /// Scroll the breadcrumb so the current folder's segment is in view
    /// (during the next frames: a new path is laid out first).
    pub(super) fn reveal_current_crumb(&self) {
        self.crumb_reveal_frames.set(2);
    }

    /// Keep the current folder in view when the pane gets narrower or wider,
    /// for example while two folders are compared.
    fn follow_crumb_width(&self) {
        let width = self.breadcrumb_scroll.bounds().size.width;
        if self.crumb_width.replace(width) != width {
            self.reveal_current_crumb();
        }
    }

    fn apply_crumb_reveal(&self) {
        let frames = self.crumb_reveal_frames.get();
        if frames > 0 {
            self.crumb_reveal_frames.set(frames - 1);
            // Segments and separators alternate: segment `i` is child `2 i`.
            let index = current_index(self.location());
            self.breadcrumb_scroll.scroll_to_item(index * 2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::saved::{SavedSearch, Scope};

    #[test]
    fn breadcrumb_segments() {
        let segs = segments(&TabLocation::local("/Users/me/Docs"), "Macintosh HD");
        let labels: Vec<_> = segs.iter().map(|(l, _)| l.to_string()).collect();
        assert_eq!(labels, vec!["Macintosh HD", "Users", "me", "Docs"]);
        assert_eq!(segs[1].1, TabLocation::local("/Users"));
        assert_eq!(current_index(&TabLocation::local("/Users/me")), 2);
        assert_eq!(current_index(&TabLocation::local("/")), 0);
        let usage = TabLocation::disk_usage("/Users/me")
            .child("Library")
            .unwrap();
        let labels: Vec<_> = segments(&usage, "HD")
            .into_iter()
            .map(|(l, _)| l.to_string())
            .collect();
        assert_eq!(labels, vec!["me", "Library"]);
        assert_eq!(current_index(&usage), 1);
        let below = SavedSearch::new("ext:png", Scope::Subfolders, "/Users/me/Work");
        let labels: Vec<_> = segments(&below.results().unwrap(), "HD")
            .into_iter()
            .map(|(l, _)| l.to_string())
            .collect();
        assert_eq!(labels, vec!["Search results for “ext:png” in all of Work"]);
        let dups = TabLocation::duplicates("/");
        let labels: Vec<_> = segments(&dups, "HD")
            .into_iter()
            .map(|(l, _)| l.to_string())
            .collect();
        assert_eq!(labels, vec!["Duplicates in “HD”"]);
        assert_eq!(current_index(&dups), 0);
    }
}
