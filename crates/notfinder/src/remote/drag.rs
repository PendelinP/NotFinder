//! Drag and drop between the Mac and servers or phones (spec 41 §7).
//!
//! * Items dragged out of a remote tab are an in-app drag ([`RemoteDrag`]),
//!   never a Mac file drag: their paths don't exist on the Mac. Dropped on
//!   a Mac pane (its background, or a folder row) they are downloaded
//!   there; dropped on a remote pane they are refused with a notice. They
//!   can't leave NotFinder (Finder would only find missing files).
//! * Mac files dropped on a remote pane (from a Mac pane or another app)
//!   are uploaded into its folder, or into the folder row under the
//!   pointer.
//!
//! The listing calls [`name_cell`] for each name cell, [`body`] for its
//! scrolling body and [`drop_mac_files`] for file drops on remote panes.

use std::path::PathBuf;

use gpui::{
    div, prelude::*, px, App, Context, Div, ExternalPaths, IntoElement, Render, Stateful, Window,
};
use nf_core::vfs;
use nf_i18n::tr;

use super::transfer::{self, RemoteItems};
use crate::listing::Listing;
use crate::ops::Contents;
use crate::pane::location::RemoteLocation;
use crate::pane::TabLocation;
use crate::theme::ActiveTheme;
use crate::workspace::Workspace;

/// Items being dragged out of a server or phone tab.
#[derive(Clone)]
pub struct RemoteDrag {
    pub items: RemoteItems,
    label: String,
}

/// What follows the pointer while remote items are dragged.
struct DragPreview {
    label: String,
}

impl Render for DragPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .px(px(8.))
            .py(px(3.))
            .rounded(px(6.))
            .bg(theme.surface)
            .border_1()
            .border_color(theme.accent)
            .shadow_md()
            .text_size(px(12.))
            .text_color(theme.text)
            .child(self.label.clone())
    }
}

fn drag_label(names: &[String]) -> String {
    match names {
        [one] => one.clone(),
        many => nf_core::ops::journal::items(many.len()),
    }
}

/// A name cell: remote rows can be dragged (and remote folder rows take
/// Mac files); Mac folder rows take remote items.
pub fn name_cell(listing: &Listing, ix: usize, mut cell: Div, cx: &mut Context<Listing>) -> Div {
    let Some(entry) = listing.entry(ix) else {
        return cell;
    };
    match listing.location() {
        TabLocation::Remote(remote) => {
            let names: Vec<String> = if listing.selection().is_selected(ix) {
                listing
                    .selected_entries()
                    .iter()
                    .map(|e| e.name.clone())
                    .collect()
            } else {
                vec![entry.name.clone()]
            };
            let drag = RemoteDrag {
                label: drag_label(&names),
                items: RemoteItems {
                    vfs: remote.vfs.clone(),
                    paths: names.iter().map(|n| vfs::join(&remote.path, n)).collect(),
                },
            };
            // A drag needs an element id; the name cell is a plain div.
            cell.interactivity().element_id = Some(("remote-drag", ix).into());
            cell.interactivity().on_drag(drag, |drag, _, _, cx| {
                cx.new(|_| DragPreview {
                    label: drag.label.clone(),
                })
            });
            if !entry.is_dir {
                return cell;
            }
            let dest = RemoteLocation {
                vfs: remote.vfs.clone(),
                path: vfs::join(&remote.path, &entry.name),
            };
            let highlight = cx.theme().row_selected;
            cell.drag_over::<ExternalPaths>(move |s, _, _, _| s.bg(highlight).rounded(px(4.)))
                .on_drop::<ExternalPaths>(move |paths, window, cx| {
                    upload(paths.paths().to_vec(), dest.clone(), window, cx)
                })
                .on_drop::<RemoteDrag>(|_, _, cx| transfer::refuse_remote_to_remote(cx))
        }
        TabLocation::Local(_) if entry.is_navigable_dir() => {
            let folder = entry.path.clone();
            let highlight = cx.theme().row_selected;
            cell.drag_over::<RemoteDrag>(move |s, _, _, _| s.bg(highlight).rounded(px(4.)))
                .on_drop::<RemoteDrag>(move |drag, window, cx| {
                    download(drag, folder.clone(), window, cx)
                })
        }
        _ => cell,
    }
}

/// The listing body: remote items dropped on a Mac pane are downloaded
/// into its folder; on a remote pane they are refused. Remote panes are
/// tinted while Mac files hover them.
pub fn body(listing: &Listing, body: Stateful<Div>, cx: &mut Context<Listing>) -> Stateful<Div> {
    let tint = cx.theme().accent.opacity(0.13);
    match listing.location() {
        TabLocation::Local(folder) => {
            let folder = folder.clone();
            body.drag_over::<RemoteDrag>(move |s, _, _, _| s.bg(tint))
                .on_drop::<RemoteDrag>(move |drag, window, cx| {
                    download(drag, folder.clone(), window, cx)
                })
        }
        TabLocation::Remote(_) => body
            .drag_over::<ExternalPaths>(move |s, _, _, _| s.bg(tint))
            .on_drop::<RemoteDrag>(|_, _, cx| transfer::refuse_remote_to_remote(cx)),
        _ => body,
    }
}

/// Mac files dropped on a remote pane (its background, or its ".." row):
/// upload them into `target`'s folder.
pub fn drop_mac_files(
    target: Option<TabLocation>,
    paths: Vec<PathBuf>,
    window: &mut Window,
    cx: &mut App,
) {
    match target {
        Some(TabLocation::Remote(dest)) => upload(paths, dest, window, cx),
        _ => crate::notices::show(cx, tr("Files can\u{2019}t be dropped here.")),
    }
}

fn workspace(window: &Window) -> Option<gpui::WeakEntity<Workspace>> {
    window
        .root::<Workspace>()
        .flatten()
        .map(|ws| ws.downgrade())
}

fn upload(paths: Vec<PathBuf>, dest: RemoteLocation, window: &mut Window, cx: &mut App) {
    if paths.is_empty() || crate::listing::refuse_promised(cx) {
        return;
    }
    if crate::drop_stack::store::drag(cx).is_some() {
        crate::notices::show(cx, tr(crate::drop_stack::NOT_TO_REMOTE));
        return;
    }
    if transfer::is_phone_root(&dest) {
        crate::notices::show(cx, tr(transfer::PHONE_ROOT));
        return;
    }
    // Never a remote item's stand-in path (those are dragged in-app).
    if paths.iter().any(|p| super::guard::is_remote_entry(p)) {
        transfer::refuse_remote_to_remote(cx);
        return;
    }
    if let Some(ws) = workspace(window) {
        super::paste::upload_into(ws, paths, Contents::OnDisk, dest, cx);
    }
}

fn download(drag: &RemoteDrag, folder: PathBuf, window: &mut Window, cx: &mut App) {
    if let Some(ws) = workspace(window) {
        super::paste::download_into(ws, drag.items.clone(), folder, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drag_labels() {
        assert_eq!(drag_label(&["a.jpg".into()]), "a.jpg");
        assert_eq!(drag_label(&["a".into(), "b".into()]), "2 items");
    }
}
