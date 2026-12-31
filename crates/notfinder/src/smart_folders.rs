//! Finder's Smart Folders (spec 40 F43): the ones in the sidebar, and the
//! commands for one. `nf_search::smart_folders` reads and runs them,
//! `listing/smart_folder.rs` lists what they find. NotFinder never writes
//! their files.

use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui::{prelude::*, App, Context, Div, Global, Stateful, Task};
use nf_i18n::{tf, tr};
use nf_search::smart_folders::{self as files, Place};

use crate::actions::smart_folders as act;
use crate::pane::TabLocation;
use crate::ui::MenuEntry;
use crate::workspace::Workspace;

/// How often to look whether Finder saved or removed one. The folder may
/// not exist yet, so there is nothing to watch.
const POLL: Duration = Duration::from_secs(2);
const FINDER: &str = "/System/Library/CoreServices/Finder.app";

/// The Smart Folders Finder saved in its usual place, by name.
struct SmartFolders {
    folders: Vec<PathBuf>,
    _poll: Task<()>,
}

impl Global for SmartFolders {}

/// Start looking for them. Only the first call has an effect.
pub fn init(cx: &mut App) {
    if cx.has_global::<SmartFolders>() {
        return;
    }
    let folder = files::default_folder(&nf_core::places::home_dir());
    let poll = cx.spawn(async move |cx| {
        let mut last = None;
        loop {
            let folder = folder.clone();
            let read = cx.background_executor().spawn(async move {
                let changed = nf_core::subfolders::folder_mtime(&folder);
                (changed != last).then(|| (changed, files::list(&folder)))
            });
            if let Some((changed, folders)) = read.await {
                last = changed;
                if cx.update(|cx| set(folders, cx)).is_err() {
                    break;
                }
            }
            cx.background_executor().timer(POLL).await;
        }
    });
    cx.set_global(SmartFolders {
        folders: Vec::new(),
        _poll: poll,
    });
}

fn set(folders: Vec<PathBuf>, cx: &mut App) {
    if all(cx) != folders {
        cx.global_mut::<SmartFolders>().folders = folders;
    }
}

/// The Smart Folders for the sidebar, by name.
pub fn all(cx: &App) -> &[PathBuf] {
    cx.try_global::<SmartFolders>()
        .map_or(&[], |smart| &smart.folders)
}

/// Call `changed` whenever there are others.
pub fn observe<T: 'static>(
    cx: &mut Context<T>,
    mut changed: impl FnMut(&mut T, &mut Context<T>) + 'static,
) -> gpui::Subscription {
    cx.observe_global::<SmartFolders>(move |this, cx| changed(this, cx))
}

/// Where opening the file at `path` leads, if it is a Smart Folder.
pub fn location(path: &Path) -> Option<TabLocation> {
    files::is_smart_folder(path).then(|| TabLocation::SmartFolder(path.to_path_buf()))
}

/// "Smart Folder, searches Documents and Downloads": what the path bar says
/// about one that looks in `places`; `None` as long as they aren't known.
pub fn describe(places: Option<&[Place]>, boot_volume_name: &str) -> String {
    let name = |place: &Place| match place {
        Place::Folder(path) => Some(crate::pane::location::folder_name(path, boot_volume_name)),
        _ => None,
    };
    let places = places.unwrap_or_default();
    if places.contains(&Place::ThisMac) {
        return tr("Smart Folder, searches this Mac").into();
    }
    if places == [Place::Home] {
        return tr("Smart Folder, searches your home folder").into();
    }
    match places
        .iter()
        .map(name)
        .collect::<Option<Vec<_>>>()
        .as_deref()
    {
        Some([folder]) => tf!("Smart Folder, searches {folder}"),
        Some([first, second]) => tf!("Smart Folder, searches {first} and {second}"),
        Some([first, rest @ ..]) if !rest.is_empty() => {
            tf!(
                "Smart Folder, searches {first} and {} more folders",
                rest.len()
            )
        }
        _ => tr("Smart Folder").into(),
    }
}

/// The right-click menu of one in the sidebar.
pub fn menu_entries(path: &Path) -> Vec<MenuEntry> {
    let path = path.to_path_buf();
    vec![
        MenuEntry::item(
            tr("Open in New Tab"),
            act::OpenSmartFolderInNewTab { path: path.clone() },
        ),
        MenuEntry::Separator,
        edit_entry(&path),
        MenuEntry::item(tr("Reveal in Finder"), act::RevealSmartFolder { path }),
    ]
}

/// "Edit in Finder…" for a menu.
pub fn edit_entry(path: &Path) -> MenuEntry {
    let path = path.to_path_buf();
    MenuEntry::item(tr("Edit in Finder…"), act::EditSmartFolder { path })
}

pub fn register(element: Stateful<Div>, cx: &mut Context<Workspace>) -> Stateful<Div> {
    element
        .on_action(
            cx.listener(|ws, a: &act::OpenSmartFolderInNewTab, window, cx| {
                let location = TabLocation::SmartFolder(a.path.clone());
                ws.open_in_new_tab(location, None, window, cx);
            }),
        )
        .on_action(|a: &act::EditSmartFolder, _, cx| edit(a.path.clone(), cx))
        .on_action(|a: &act::RevealSmartFolder, _, cx| {
            let path = a.path.clone();
            cx.background_executor()
                .spawn(async move { nf_macos::reveal_in_finder(&[path]) })
                .detach();
        })
        .on_action(cx.listener(|ws, a: &act::FindFilesIn, window, cx| {
            crate::search::find_files_in(ws, a.folder.clone(), window, cx)
        }))
}

/// Open the Smart Folder at `path` in Finder and say how to go on there.
pub fn edit(path: PathBuf, cx: &mut App) {
    let name = files::name(&path);
    let open = cx.background_executor().spawn(async move {
        let exists = path.is_file();
        if exists {
            nf_macos::open_with::open_with(&[path], Path::new(FINDER));
        }
        exists
    });
    cx.spawn(async move |cx| {
        let text = match open.await {
            true => tf!(
                "“{name}” is open in Finder. To change what it searches for, choose \
                 Show Search Criteria in the ⋯ menu there."
            ),
            false => tf!("The Smart Folder “{name}” is gone"),
        };
        cx.update(|cx| crate::notices::show(cx, text)).ok();
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_path_bar_says_where_it_looks() {
        let describe = |places: &[Place]| describe(Some(places), "Macintosh HD");
        let folder = |path: &str| Place::Folder(path.into());
        let (docs, loads) = (
            folder("/Users/anna/Documents"),
            folder("/Users/anna/Downloads"),
        );
        let drive = folder("/Volumes/Photo Drive");
        assert_eq!(
            describe(std::slice::from_ref(&drive)),
            "Smart Folder, searches Photo Drive"
        );
        let two = [docs.clone(), loads.clone()];
        assert_eq!(
            describe(&two),
            "Smart Folder, searches Documents and Downloads"
        );
        let three = [docs.clone(), loads, drive];
        assert_eq!(
            describe(&three),
            "Smart Folder, searches Documents and 2 more folders"
        );
        assert_eq!(
            describe(&[Place::Home]),
            "Smart Folder, searches your home folder"
        );
        // This Mac has them all.
        assert_eq!(
            describe(&[docs.clone(), Place::ThisMac]),
            "Smart Folder, searches this Mac"
        );
        // Nothing is said that isn't known.
        let other = Place::Other("kMDQueryScopeNetwork".into());
        assert_eq!(describe(&[docs, other]), "Smart Folder");
        assert_eq!(super::describe(None, "Macintosh HD"), "Smart Folder");
    }

    #[test]
    fn only_smart_folders_open_as_one() {
        let path = Path::new("/Work/Unpaid invoices.savedSearch");
        assert_eq!(location(path), Some(TabLocation::SmartFolder(path.into())));
        assert_eq!(location(Path::new("/Work/savedSearch")), None);
        assert_eq!(location(Path::new("/Work/notes.txt")), None);
    }

    #[test]
    fn the_menu_changes_nothing_itself() {
        let labels: Vec<_> = menu_entries(Path::new("/Work/A.savedSearch"))
            .iter()
            .map(|entry| match entry {
                MenuEntry::Item(item) => item.label.to_string(),
                _ => "-".into(),
            })
            .collect();
        let expected = [
            "Open in New Tab",
            "-",
            "Edit in Finder…",
            "Reveal in Finder",
        ];
        assert_eq!(labels, expected);
    }
}
