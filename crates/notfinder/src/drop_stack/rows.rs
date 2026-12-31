//! A group in the panel, and its files when it is expanded.

use std::path::Path;
use std::sync::Arc;

use gpui::{
    div, img, prelude::*, px, AnyElement, App, ClickEvent, Context, Div, ElementId, MouseButton,
    MouseDownEvent, RenderImage, SharedString, Stateful, Window,
};
use nf_core::drop_stack::presence::Presence;
use nf_core::drop_stack::{folder_label, Group, StackItem, Which};
use nf_core::entry::display_name;
use nf_core::ops::journal::items;
use nf_core::ops::Mode;
use nf_i18n::{tf, tr};

use super::folded::MenuOpened;
use super::panel::{badge, destination, Panel, Place};
use super::store;
use crate::actions::drop_stack as act;
use crate::listing::{fit_name, fit_text};
use crate::sidebar::triangle;
use crate::theme::ActiveTheme;
use crate::ui::{MenuEntry, MenuItem};
use crate::workspace::Workspace;

/// An expanded group lists this many files, then "… and 312 more".
const MAX_FILES: usize = 200;

/// How many files of `group` aren't in their place, and what to say about
/// it instead of its folder.
fn away_text(group: &Group, home: &Path, cx: &App) -> Option<(usize, String)> {
    if !store::any_away(cx) {
        return None;
    }
    let away: Vec<&Presence> = group
        .paths()
        .filter_map(|path| store::away(cx, path))
        .collect();
    let first = *away.first()?;
    let (n, total) = (away.len(), group.items.len());
    Some((n, describe_away(first, n, total, &group.origin(home))))
}

/// "Missing · was in Receipts", "2 of 4 missing · Receipts",
/// "“Backup” isn't connected". Pure.
fn describe_away(first: &Presence, away: usize, total: usize, origin: &str) -> String {
    match first {
        Presence::NotConnected(drive) if away == total => tf!("“{drive}” isn't connected"),
        _ if away == total => tf!("Missing · was in {origin}"),
        _ => tf!("{away} of {total} missing · {origin}"),
    }
}

fn icon(item: &StackItem, there: bool, cx: &mut App) -> Option<Arc<RenderImage>> {
    let name = display_name(&item.path);
    // A folder or an app may have an icon of its own.
    if there && (item.folder || name.ends_with(".app")) {
        crate::icons::path_icon(&item.path, cx)
    } else if item.folder {
        crate::icons::folder_icon(cx)
    } else {
        crate::icons::name_icon(&name, cx)
    }
}

impl Panel {
    /// The row of a group and, when it is expanded, its files.
    pub(super) fn group_rows(
        &self,
        group: &Group,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let open = store::is_expanded(cx, group.id) && group.items.len() > 1;
        let files: Vec<Stateful<Div>> = match open {
            true => group
                .items
                .iter()
                .take(MAX_FILES)
                .enumerate()
                .map(|(ix, item)| self.file_row(group.id, ix, item, window, cx))
                .collect(),
            false => Vec::new(),
        };
        let more = group.items.len().saturating_sub(MAX_FILES);
        div()
            .flex()
            .flex_col()
            .child(self.group_row(group, open, cx))
            .children(files)
            .when(open && more > 0, |d| {
                d.child(
                    div()
                        .ml(px(33.))
                        .py(px(2.))
                        .text_size(px(12.))
                        .text_color(cx.theme().text_muted)
                        .child(tf!("…and {} more", more)),
                )
            })
            .into_any_element()
    }

    fn group_row(&self, group: &Group, open: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let theme = cx.theme().clone();
        let home = nf_core::places::home_dir();
        let which = Which::Group(group.id);
        let away = away_text(group, &home, cx);
        let gone = away.as_ref().is_some_and(|(n, _)| *n == group.items.len());
        let expandable = group.items.len() > 1;
        let row_id = SharedString::from(format!("drop-stack-group-{}", group.id));
        let arrow = div().flex_none().w(px(10.)).when(expandable, |d| {
            d.child(triangle(
                if open { 1. } else { 0. },
                theme.text_dim,
                row_id.clone(),
                theme.text,
            ))
        });
        let mut icons = div().relative().flex_none().size(px(22.));
        for (i, item) in group.items.iter().take(2).enumerate() {
            let there = store::away(cx, &item.path).is_none();
            if let Some(image) = icon(item, there, cx) {
                let at = px(4. * i as f32);
                icons = icons.child(img(image).absolute().left(at).top(at).size(px(18.)));
            }
        }
        // Margins, arrow, icons, gaps and the count.
        let digits = group.items.len().to_string().len() as f32;
        let room = self.width - 82. - (12. + 7. * digits).max(20.);
        let names = div()
            .text_size(px(12.5))
            .line_height(px(16.))
            .text_color(theme.text)
            .when(gone, |d| d.line_through().text_color(theme.text_muted))
            .child(fit_text(group.names(), room, 12.5, cx));
        let origin = div()
            .text_size(px(11.))
            .line_height(px(14.))
            .map(|d| match away {
                Some((_, text)) => d
                    .text_color(theme.error)
                    .child(fit_text(text, room, 11., cx)),
                None => d.text_color(theme.text_muted).child(fit_text(
                    group.origin(&home),
                    room,
                    11.,
                    cx,
                )),
            });
        let tooltip = tooltip_text(group, &home);
        let id = group.id;
        let click = cx.listener(move |this, _: &ClickEvent, _, cx| {
            if expandable && !this.just_dragged() {
                store::toggle_expanded(cx, id);
            }
        });
        let row = div()
            .id(ElementId::Name(row_id.clone()))
            .group(row_id.clone())
            .flex()
            .items_center()
            .gap(px(7.))
            .min_w_0()
            .mx(px(8.))
            .pl(px(5.))
            .pr(px(7.))
            .py(px(4.))
            .rounded(px(6.))
            .cursor_pointer()
            .hover(move |s| s.bg(theme.sidebar_hover))
            .child(arrow)
            .child(icons.when(gone, |d| d.opacity(0.45)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(names)
                    .child(origin),
            )
            .child(self.count_or_remove(group, gone, row_id, cx))
            .tooltip(crate::ui::tooltip(tooltip))
            .on_click(click);
        self.movable(row, which, group.folder(), cx)
    }

    /// The group's count; ✕ in its place while the pointer is over the row,
    /// and always when all its files are gone.
    fn count_or_remove(
        &self,
        group: &Group,
        gone: bool,
        row: SharedString,
        cx: &mut Context<Self>,
    ) -> Div {
        let remove = self.remove_button(
            ("drop-stack-remove", group.id as usize).into(),
            Which::Group(group.id),
            cx,
        );
        let slot = div().relative().flex_none().flex().justify_end();
        if gone {
            return slot.child(remove);
        }
        slot.child(badge(group.items.len(), cx).group_hover(row.clone(), |s| s.opacity(0.)))
            .child(
                div()
                    .absolute()
                    .right_0()
                    .top_0()
                    .opacity(0.)
                    .group_hover(row, |s| s.opacity(1.))
                    .child(remove),
            )
    }

    fn remove_button(&self, id: ElementId, which: Which, cx: &mut Context<Self>) -> Stateful<Div> {
        let theme = cx.theme();
        let (dim, text, hover) = (theme.text_muted, theme.text, theme.hover);
        div()
            .id(id)
            .flex_none()
            .px(px(4.))
            .rounded(px(4.))
            .text_size(px(11.))
            .line_height(px(16.))
            .text_color(dim)
            .hover(move |s| s.text_color(text).bg(hover))
            .child("✕")
            .tooltip(crate::ui::tooltip(tr("Remove from Drop Stack")))
            // Not a press on the row, which could start a drag.
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                let which = which.clone();
                window.dispatch_action(Box::new(act::RemoveFromDropStack { which }), cx);
            })
    }

    fn file_row(
        &self,
        group: u64,
        ix: usize,
        item: &StackItem,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        // Margins, icon, gaps and ✕.
        let room = self.width - 97.;
        let name = fit_name(display_name(&item.path), room, 12., window);
        let theme = cx.theme().clone();
        let which = Which::Item(item.path.clone());
        let there = store::away(cx, &item.path).is_none();
        let row_id = SharedString::from(format!("drop-stack-file-{group}-{ix}"));
        let remove = self.remove_button(
            SharedString::from(format!("{row_id}-remove")).into(),
            which.clone(),
            cx,
        );
        let image = icon(item, there, cx);
        let home = nf_core::places::home_dir();
        let row = div()
            .id(ElementId::Name(row_id.clone()))
            .group(row_id.clone())
            .flex()
            .items_center()
            .gap(px(6.))
            .min_w_0()
            .ml(px(29.))
            .mr(px(8.))
            .pl(px(4.))
            .pr(px(7.))
            .py(px(2.))
            .rounded(px(5.))
            .text_size(px(12.))
            .line_height(px(17.))
            .text_color(theme.text_muted)
            .hover(move |s| s.bg(theme.sidebar_hover).text_color(theme.text))
            .children(image.map(|i| {
                img(i)
                    .size(px(14.))
                    .flex_none()
                    .when(!there, |i| i.opacity(0.45))
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .when(!there, |d| d.line_through().text_color(theme.error))
                    .child(name),
            )
            .child(
                div()
                    .opacity(0.)
                    .group_hover(row_id, |s| s.opacity(1.))
                    .child(remove),
            )
            .tooltip(crate::ui::tooltip(nf_core::places::abbreviate_home(
                &item.path, &home,
            )));
        self.movable(row, which, item.path.parent(), cx)
    }

    /// What group and file rows have in common: dragging, a menu, and how
    /// they look on the way.
    fn movable(
        &self,
        row: Stateful<Div>,
        which: Which,
        folder: Option<&Path>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let dragged = store::drag(cx).is_some_and(|drag| drag.which == which);
        let paths = store::stack_of(cx).paths(&which);
        let delivering = paths.iter().any(|path| store::is_on_the_way(cx, path));
        let folder = folder.map(Path::to_path_buf);
        let place = self.place;
        let panel = cx.weak_entity();
        let pressed = which.clone();
        row.when(dragged || delivering, |d| d.opacity(0.4))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, _, _| {
                    this.press = Some((pressed.clone(), event.position));
                }),
            )
            .on_mouse_down(MouseButton::Right, move |event, window, cx| {
                cx.stop_propagation();
                let entries = menu(&which, folder.as_deref(), &paths, window, cx);
                let at = event.position;
                // The popover gives way to the menu.
                let show = move |window: &mut Window, cx: &mut App| {
                    if let Some(ws) = window.root::<Workspace>().flatten() {
                        ws.update(cx, |ws, cx| ws.show_menu(entries, at, window, cx));
                    }
                };
                match place {
                    Place::Popover => window.defer(cx, show),
                    _ => show(window, cx),
                }
                // The panel beside the folded section stays for it.
                panel.update(cx, |_, cx| cx.emit(MenuOpened)).ok();
            })
    }
}

/// All its folders, and how many files, for the tooltip.
fn tooltip_text(group: &Group, home: &Path) -> String {
    let place = match group.folder() {
        Some(folder) => nf_core::places::abbreviate_home(folder, home),
        None => group.origin(home),
    };
    tf!("{} from {place}", items(group.items.len()))
}

/// The menu of a group or file: deliver it to the current folder, show
/// where it is, take it off.
fn menu(
    which: &Which,
    folder: Option<&Path>,
    paths: &[std::path::PathBuf],
    window: &Window,
    cx: &App,
) -> Vec<MenuEntry> {
    let ready = !store::ready(cx, which).is_empty();
    let deliver = destination(window, cx).map(|dest| {
        let name = display_name(&dest);
        let entry = |label: String, mode| {
            MenuItem::new(
                label,
                act::DeliverFromDropStack {
                    which: which.clone(),
                    dest: dest.clone(),
                    mode,
                },
            )
            .enabled(ready)
            .into()
        };
        [
            entry(tf!("Move to “{name}”"), Mode::Move),
            entry(tf!("Copy to “{name}”"), Mode::Copy),
        ]
    });
    let mut entries: Vec<MenuEntry> = deliver.into_iter().flatten().collect();
    entries.push(MenuEntry::Separator);
    if let Some(folder) = folder {
        let there = paths.iter().find(|path| store::away(cx, path).is_none());
        let reveal = there.and_then(|path| path.file_name());
        entries.push(
            MenuItem::new(
                tf!("Open “{}” in New Tab", folder_name(folder)),
                crate::actions::tabs::OpenInNewTab {
                    path: folder.to_path_buf(),
                    reveal: reveal.map(|name| name.to_string_lossy().into_owned()),
                },
            )
            .into(),
        );
        entries.push(MenuEntry::Separator);
    }
    entries.push(MenuEntry::item(
        tr("Remove from Drop Stack"),
        act::RemoveFromDropStack {
            which: which.clone(),
        },
    ));
    entries
}

fn folder_name(folder: &Path) -> String {
    folder_label(folder, &nf_core::places::home_dir())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_said_about_files_that_are_away() {
        let away = |first: &Presence, n| describe_away(first, n, 4, "Receipts");
        assert_eq!(away(&Presence::Missing, 4), "Missing · was in Receipts");
        assert_eq!(away(&Presence::Missing, 1), "1 of 4 missing · Receipts");
        let backup = Presence::NotConnected("Backup".into());
        assert_eq!(away(&backup, 4), "“Backup” isn't connected");
    }

    #[test]
    fn tooltips_name_the_folder() {
        let group = Group {
            id: 0,
            items: ["/Users/anna/Desktop/a", "/Users/anna/Desktop/b"]
                .iter()
                .map(|path| StackItem {
                    path: path.into(),
                    folder: false,
                })
                .collect(),
        };
        assert_eq!(
            tooltip_text(&group, Path::new("/Users/anna")),
            "2 items from ~/Desktop"
        );
    }
}
