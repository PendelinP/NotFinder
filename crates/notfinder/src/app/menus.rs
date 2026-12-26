//! The menu bar (spec 35 §10). Each menu is built by its own function;
//! an area adds its items to the menu it belongs in. Shortcuts shown next
//! to items come from the current keymap and update when it changes
//! (`keymap::apply` re-installs the menus).

use gpui::{App, Menu, MenuItem, OsAction, SystemMenuType};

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
}

fn app_menu() -> Menu {
    Menu {
        name: "NotFinder".into(),
        items: vec![
            MenuItem::action("About NotFinder", app::About),
            MenuItem::separator(),
            MenuItem::action("Settings…", app::OpenSettings),
            MenuItem::separator(),
            MenuItem::os_submenu("Services", SystemMenuType::Services),
            MenuItem::separator(),
            MenuItem::action("Hide NotFinder", app::Hide),
            MenuItem::action("Hide Others", app::HideOthers),
            MenuItem::action("Show All", app::ShowAll),
            MenuItem::separator(),
            MenuItem::action("Quit NotFinder", app::Quit),
        ],
    }
}

fn file_menu() -> Menu {
    Menu {
        name: "File".into(),
        items: vec![
            MenuItem::action("New Tab", tabs::NewTab),
            MenuItem::action("New Folder", file_ops::NewFolder),
            MenuItem::action("New File", file_ops::NewFile),
            MenuItem::separator(),
            MenuItem::action("Open", nav::Open),
            MenuItem::action("Open in New Tab", tabs::OpenFolderInNewTab),
            MenuItem::separator(),
            MenuItem::action("Rename", file_ops::Rename),
            MenuItem::action("Rename Selected Items…", file_ops::BatchRename),
            MenuItem::action("Duplicate", file_ops::Duplicate),
            MenuItem::action("Make Alias", file_ops::MakeAlias),
            MenuItem::action("Make Symlink", file_ops::MakeSymlink),
            MenuItem::action("Compress", file_ops::Compress),
            MenuItem::action("Edit Tags…", file_ops::EditTags),
            MenuItem::action("Share…", file_ops::Share),
            MenuItem::action("Reveal in Finder", file_ops::RevealInFinder),
            MenuItem::separator(),
            MenuItem::action("Get Info", crate::actions::preview::GetInfo),
            MenuItem::action("Quick Look", crate::actions::preview::QuickLook),
            MenuItem::separator(),
            MenuItem::action("Close Tab", tabs::CloseTab),
            MenuItem::action("Move to Trash", file_ops::MoveToTrash),
            MenuItem::action("Delete Immediately…", file_ops::DeleteImmediately),
            MenuItem::action("Empty Trash…", file_ops::EmptyTrash),
        ],
    }
}

fn edit_menu() -> Menu {
    Menu {
        name: "Edit".into(),
        items: vec![
            MenuItem::os_action("Undo", file_ops::Undo, OsAction::Undo),
            MenuItem::os_action("Redo", file_ops::Redo, OsAction::Redo),
            MenuItem::separator(),
            MenuItem::os_action("Cut", file_ops::CutFiles, OsAction::Cut),
            MenuItem::os_action("Copy", file_ops::CopyFiles, OsAction::Copy),
            MenuItem::os_action("Paste", file_ops::PasteFiles, OsAction::Paste),
            MenuItem::action("Move Item Here", file_ops::MovePastedFilesHere),
            MenuItem::action("Copy Path", file_ops::CopyPath),
            MenuItem::separator(),
            MenuItem::action("Add to Drop Stack", drop_stack::AddToDropStack),
            MenuItem::action("Move Drop Stack Here", drop_stack::MoveDropStackHere),
            MenuItem::action("Copy Drop Stack Here", drop_stack::CopyDropStackHere),
            MenuItem::action("Clear Drop Stack", drop_stack::ClearDropStack),
            MenuItem::separator(),
            MenuItem::os_action("Select All", sel::SelectAll, OsAction::SelectAll),
        ],
    }
}

fn view_menu() -> Menu {
    Menu {
        name: "View".into(),
        items: vec![
            MenuItem::action("as List", view::ViewAsList),
            MenuItem::action("as Icons", view::ViewAsIcons),
            MenuItem::action("as Columns", view::ViewAsColumns),
            MenuItem::action("as Gallery", view::ViewAsGallery),
            MenuItem::separator(),
            MenuItem::submenu(Menu {
                name: "Sort By".into(),
                items: vec![
                    MenuItem::action("None", view::SortByNone),
                    MenuItem::action("Name", view::SortByName),
                    MenuItem::action("Kind", view::SortByKind),
                    MenuItem::action("Date Modified", view::SortByDateModified),
                    MenuItem::action("Date Created", view::SortByDateCreated),
                    MenuItem::action("Size", view::SortBySize),
                    MenuItem::separator(),
                    MenuItem::action("Keep Folders on Top", view::ToggleFoldersFirst),
                    MenuItem::action("Group by Kind", listing::ToggleGroupByKind),
                ],
            }),
            MenuItem::separator(),
            MenuItem::action("Search…", crate::actions::search::Search),
            MenuItem::action("Command Palette", crate::actions::search::TogglePalette),
            MenuItem::action("Filter Current Folder", crate::actions::search::OpenFilter),
            MenuItem::separator(),
            MenuItem::action("Show/Hide Hidden Files", view::ToggleHiddenFiles),
            MenuItem::action("Hide/Show Sidebar", view::ToggleSidebar),
            MenuItem::action("Show/Hide Preview", crate::actions::preview::TogglePreview),
            MenuItem::action(
                "Show/Hide Information",
                crate::actions::preview::ToggleInformation,
            ),
            MenuItem::action(
                "Show/Hide Terminal Bar",
                crate::actions::chrome::ToggleTerminalBar,
            ),
            MenuItem::separator(),
            MenuItem::action("Refresh", nav::Refresh),
        ],
    }
}

fn go_menu() -> Menu {
    Menu {
        name: "Go".into(),
        items: vec![
            MenuItem::action("Back", nav::GoBack),
            MenuItem::action("Forward", nav::GoForward),
            MenuItem::action("Enclosing Folder", nav::GoToParent),
            MenuItem::separator(),
            MenuItem::action("Disk Usage", nav::GoDiskUsage),
            MenuItem::action("Duplicates", nav::GoDuplicates),
            MenuItem::action("Find Files…", crate::actions::search::FindFiles),
            MenuItem::action("Recents", nav::GoRecents),
            MenuItem::action("Home", nav::GoHome),
            MenuItem::action("Desktop", nav::GoDesktop),
            MenuItem::action("Documents", nav::GoDocuments),
            MenuItem::action("Downloads", nav::GoDownloads),
            MenuItem::action("Applications", nav::GoApplications),
            MenuItem::action("Computer", nav::GoComputer),
            MenuItem::action("Trash", nav::GoTrash),
            MenuItem::separator(),
            MenuItem::action("Go to Folder…", nav::GoToFolder),
        ],
    }
}

fn window_menu() -> Menu {
    Menu {
        name: "Window".into(),
        items: vec![
            MenuItem::action("Minimize", app::Minimize),
            MenuItem::action("Zoom", app::Zoom),
            MenuItem::separator(),
            MenuItem::action("Show Next Tab", tabs::NextTab),
            MenuItem::action("Show Previous Tab", tabs::PreviousTab),
            MenuItem::action("Move Tab to Split View", tabs::SplitRight),
        ],
    }
}
