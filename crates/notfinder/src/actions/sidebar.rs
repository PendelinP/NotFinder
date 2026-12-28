//! Sidebar commands (spec 13, spec 21 "Sidebar menus", spec 25, spec 40
//! F25). Most are dispatched by the sidebar's right-click menus
//! (`sidebar::menus`) and the listing's item menu (Add to Bookmarks, Add to
//! Group). Handlers: `sidebar/actions.rs`. None has a default shortcut.

use std::path::PathBuf;

use gpui::{actions, Action};

actions!(
    sidebar,
    [
        /// Pin the active tab's folder to Bookmarks (the header's +).
        PinCurrentFolder,
        /// Ask for a name and create a sidebar group.
        NewGroup,
        /// Open the Connect to Server dialog (spec 24).
        ConnectToServer,
    ]
);

/// Open a sidebar location in the active pane (Favorites, volumes).
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = sidebar, no_json)]
pub struct OpenSidebarLocation {
    pub path: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = sidebar, no_json)]
pub struct AddBookmark {
    pub path: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = sidebar, no_json)]
pub struct RemoveBookmark {
    pub path: PathBuf,
}

/// Move Up (`delta` −1) / Move Down (`delta` 1).
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = sidebar, no_json)]
pub struct MoveBookmark {
    pub path: PathBuf,
    pub delta: isize,
}

/// Ask for a name of the bookmark's own (its folder keeps its name).
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = sidebar, no_json)]
pub struct RenameBookmark {
    pub path: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = sidebar, no_json)]
pub struct DeleteGroup {
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = sidebar, no_json)]
pub struct AddToGroup {
    pub group: String,
    pub path: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = sidebar, no_json)]
pub struct RemoveFromGroup {
    pub group: String,
    pub path: PathBuf,
}

/// Eject a volume (spec 25): panes leave it, then the system ejects it.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = sidebar, no_json)]
pub struct EjectVolume {
    pub name: String,
    pub path: PathBuf,
}

/// Remove a default Favorite (F25); `id` is a `DEFAULT_FAVORITES` id.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = sidebar, no_json)]
pub struct HideFavorite {
    pub id: String,
}

/// Bring a removed default Favorite back (Settings › General › Sidebar).
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = sidebar, no_json)]
pub struct ShowFavorite {
    pub id: String,
}
