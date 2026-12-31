//! The menu bar and the Dock menu (spec 35 §10). Each menu is built by its own function;
//! an area adds its items to the menu it belongs in. Shortcuts shown next
//! to items come from the current keymap and update when it changes
//! (`keymap::apply` re-installs the menus).

use gpui::{App, Menu, MenuItem, OsAction, SystemMenuType};
use nf_i18n::tr;

use crate::actions::{
    app, drop_stack, file_ops, listing, navigation as nav, selection as sel, tabs, view,
};

pub fn install(cx: &mut App) {
    cx.set_menus(vec![
        app_menu(),
        file_menu(),
        edit_menu(),
        view_menu(),
        go_menu(),
        window_menu(),
        crate::settings::shortcuts::help_menu(),
    ]);
    // GPUI knows the Window menu only by its English title.
    nf_macos::menus::mark_window_and_help_menu(tr("Window"), tr("Help"));
    nf_macos::menus::show_with_option(tr("File"), &[tr("Close Other Tabs"), tr("Close All")]);
    cx.set_dock_menu(dock_menu());
}

/// The right-click menu of the Dock icon. macOS adds the open windows above
/// it and its own items below.
fn dock_menu() -> Vec<MenuItem> {
    vec![MenuItem::action(tr("New Window"), tabs::NewWindow)]
}

fn app_menu() -> Menu {
    Menu {
        name: tr("NotFinder").into(),
        items: vec![
            MenuItem::action(tr("About NotFinder"), app::About),
            MenuItem::separator(),
            MenuItem::action(tr("Settings…"), app::OpenSettings),
            MenuItem::separator(),
            MenuItem::os_submenu(tr("Services"), SystemMenuType::Services),
            MenuItem::separator(),
            MenuItem::action(tr("Hide NotFinder"), app::Hide),
            MenuItem::action(tr("Hide Others"), app::HideOthers),
            MenuItem::action(tr("Show All"), app::ShowAll),
            MenuItem::separator(),
            MenuItem::action(tr("Quit NotFinder"), app::Quit),
        ],
    }
}

fn file_menu() -> Menu {
    Menu {
        name: tr("File").into(),
        items: vec![
            MenuItem::action(tr("New Window"), tabs::NewWindow),
            MenuItem::action(tr("New Tab"), tabs::NewTab),
            MenuItem::action(tr("New Folder"), file_ops::NewFolder),
            MenuItem::action(tr("New File"), file_ops::NewFile),
            MenuItem::separator(),
            MenuItem::action(tr("Open"), nav::Open),
            MenuItem::action(tr("Open in New Tab"), tabs::OpenFolderInNewTab),
            MenuItem::action(tr("Open in New Window"), tabs::OpenFolderInNewWindow),
            MenuItem::separator(),
            MenuItem::action(tr("Rename"), file_ops::Rename),
            MenuItem::action(tr("Rename Selected Items…"), file_ops::BatchRename),
            MenuItem::action(tr("Duplicate"), file_ops::Duplicate),
            MenuItem::action(tr("Make Alias"), file_ops::MakeAlias),
            MenuItem::action(tr("Make Symlink"), file_ops::MakeSymlink),
            MenuItem::action(tr("Compress"), file_ops::Compress),
            MenuItem::action(tr("Edit Tags…"), file_ops::EditTags),
            MenuItem::action(tr("Share…"), file_ops::Share),
            MenuItem::action(tr("Reveal in Finder"), file_ops::RevealInFinder),
            MenuItem::separator(),
            MenuItem::action(tr("Get Info"), crate::actions::preview::GetInfo),
            MenuItem::action(tr("Quick Look"), crate::actions::preview::QuickLook),
            MenuItem::separator(),
            MenuItem::action(tr("Close Tab"), tabs::CloseTab),
            MenuItem::action(tr("Close Other Tabs"), tabs::CloseOtherTabs),
            MenuItem::action(tr("Close Window"), tabs::CloseWindow),
            MenuItem::action(tr("Close All"), tabs::CloseAll),
            MenuItem::action(tr("Move to Trash"), file_ops::MoveToTrash),
            MenuItem::action(tr("Delete Immediately…"), file_ops::DeleteImmediately),
            MenuItem::action(tr("Empty Trash…"), file_ops::EmptyTrash),
        ],
    }
}

fn edit_menu() -> Menu {
    Menu {
        name: tr("Edit").into(),
        items: vec![
            MenuItem::os_action(tr("Undo"), file_ops::Undo, OsAction::Undo),
            MenuItem::os_action(tr("Redo"), file_ops::Redo, OsAction::Redo),
            MenuItem::separator(),
            MenuItem::os_action(tr("Cut"), file_ops::CutFiles, OsAction::Cut),
            MenuItem::os_action(tr("Copy"), file_ops::CopyFiles, OsAction::Copy),
            MenuItem::os_action(tr("Paste"), file_ops::PasteFiles, OsAction::Paste),
            MenuItem::action(tr("Move Item Here"), file_ops::MovePastedFilesHere),
            MenuItem::action(tr("Copy Path"), file_ops::CopyPath),
            MenuItem::separator(),
            MenuItem::action(tr("Add to Drop Stack"), drop_stack::AddToDropStack),
            MenuItem::submenu(Menu {
                name: tr("Drop Stack").into(),
                items: vec![
                    MenuItem::action(tr("Move Next Group Here"), drop_stack::MoveNextGroupHere),
                    MenuItem::action(tr("Copy Next Group Here"), drop_stack::CopyNextGroupHere),
                    MenuItem::separator(),
                    MenuItem::action(tr("Move Everything Here"), drop_stack::MoveDropStackHere),
                    MenuItem::action(tr("Copy Everything Here"), drop_stack::CopyDropStackHere),
                    MenuItem::separator(),
                    MenuItem::action(tr("Clear Drop Stack"), drop_stack::ClearDropStack),
                ],
            }),
            MenuItem::separator(),
            MenuItem::os_action(tr("Select All"), sel::SelectAll, OsAction::SelectAll),
        ],
    }
}

fn view_menu() -> Menu {
    Menu {
        name: tr("View").into(),
        items: vec![
            MenuItem::action(tr("as Icons"), view::ViewAsIcons),
            MenuItem::action(tr("as List"), view::ViewAsList),
            MenuItem::action(tr("as Columns"), view::ViewAsColumns),
            MenuItem::action(tr("as Gallery"), view::ViewAsGallery),
            MenuItem::separator(),
            MenuItem::action(tr("Zoom In"), crate::actions::preview::ZoomPreviewIn),
            MenuItem::action(tr("Zoom Out"), crate::actions::preview::ZoomPreviewOut),
            MenuItem::action(tr("Reset Zoom"), crate::actions::preview::ZoomPreviewFit),
            MenuItem::separator(),
            MenuItem::submenu(Menu {
                name: tr("Sort By").into(),
                items: vec![
                    MenuItem::action(tr("None"), view::SortByNone),
                    MenuItem::action(tr("Name"), view::SortByName),
                    MenuItem::action(tr("Kind"), view::SortByKind),
                    MenuItem::action(tr("Date Modified"), view::SortByDateModified),
                    MenuItem::action(tr("Date Created"), view::SortByDateCreated),
                    MenuItem::action(tr("Date Added"), view::SortByDateAdded),
                    MenuItem::action(tr("Size"), view::SortBySize),
                    MenuItem::separator(),
                    MenuItem::action(tr("Keep Folders on Top"), view::ToggleFoldersFirst),
                    MenuItem::action(tr("Group by Kind"), listing::ToggleGroupByKind),
                ],
            }),
            MenuItem::action(
                tr("Remember/Forget This Folder's View"),
                view::ToggleFolderView,
            ),
            MenuItem::separator(),
            MenuItem::action(
                tr("Compare Folders"),
                crate::actions::compare::CompareFolders,
            ),
            MenuItem::separator(),
            MenuItem::action(tr("Search…"), crate::actions::search::Search),
            MenuItem::action(tr("Command Palette"), crate::actions::search::TogglePalette),
            MenuItem::action(
                tr("Filter Current Folder"),
                crate::actions::search::OpenFilter,
            ),
            MenuItem::separator(),
            MenuItem::action(tr("Show/Hide Hidden Files"), view::ToggleHiddenFiles),
            MenuItem::action(tr("Hide/Show Sidebar"), view::ToggleSidebar),
            MenuItem::action(
                tr("Show/Hide Preview"),
                crate::actions::preview::TogglePreview,
            ),
            MenuItem::action(
                tr("Show/Hide Information"),
                crate::actions::preview::ToggleInformation,
            ),
            MenuItem::action(
                tr("Show/Hide Terminal Bar"),
                crate::actions::chrome::ToggleTerminalBar,
            ),
            MenuItem::separator(),
            MenuItem::action(tr("Refresh"), nav::Refresh),
        ],
    }
}

fn go_menu() -> Menu {
    Menu {
        name: tr("Go").into(),
        items: vec![
            MenuItem::action(tr("Back"), nav::GoBack),
            MenuItem::action(tr("Forward"), nav::GoForward),
            MenuItem::action(tr("Enclosing Folder"), nav::GoToParent),
            MenuItem::separator(),
            MenuItem::action(tr("Disk Usage"), nav::GoDiskUsage),
            MenuItem::action(tr("Duplicates"), nav::GoDuplicates),
            MenuItem::action(tr("Find Files…"), crate::actions::search::FindFiles),
            MenuItem::action(tr("Recents"), nav::GoRecents),
            MenuItem::action(tr("Home"), nav::GoHome),
            MenuItem::action(tr("Desktop"), nav::GoDesktop),
            MenuItem::action(tr("Documents"), nav::GoDocuments),
            MenuItem::action(tr("Downloads"), nav::GoDownloads),
            MenuItem::action(tr("Applications"), nav::GoApplications),
            MenuItem::action(tr("Computer"), nav::GoComputer),
            MenuItem::action(tr("Trash"), nav::GoTrash),
            MenuItem::separator(),
            MenuItem::action(tr("Go to Folder…"), nav::GoToFolder),
        ],
    }
}

fn window_menu() -> Menu {
    Menu {
        name: tr("Window").into(),
        items: vec![
            MenuItem::action(tr("Minimize"), app::Minimize),
            MenuItem::action(tr("Zoom"), app::Zoom),
            MenuItem::separator(),
            MenuItem::action(tr("Show Next Tab"), tabs::NextTab),
            MenuItem::action(tr("Show Previous Tab"), tabs::PreviousTab),
            MenuItem::action(tr("Move Tab to Split View"), tabs::SplitRight),
        ],
    }
}
