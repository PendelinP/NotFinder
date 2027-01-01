//! What a tab shows. Every tab has exactly one [`TabLocation`].
//!
//! To add a kind of location: add a variant here, give it a title in
//! [`TabLocation::title`], and create its content in `pane/content.rs`.

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use nf_core::vfs::Vfs;
use nf_i18n::{tf, tr};

#[derive(Clone)]
#[allow(dead_code)] // Remote, SearchResults and Settings are created by their areas
pub enum TabLocation {
    /// A folder on this Mac.
    Local(PathBuf),
    /// A folder on a server or phone, behind the `Vfs` trait.
    Remote(RemoteLocation),
    /// A search results tab (palette, spec 30).
    SearchResults(SearchQuery),
    /// The files opened lately, as Finder's Recents (spec 40 F27).
    Recents,
    /// Everything in the Trash, of every drive (spec 40 F33).
    Trash,
    /// What one of Finder's Smart Folders finds, by its `.savedSearch` file
    /// (spec 40 F43).
    SmartFolder(PathBuf),
    /// Settings shown as a tab (spec 34 §2).
    Settings,
    /// What takes up the space below a folder (spec 40 F28).
    DiskUsage(UsagePlace),
    /// The duplicate files below a folder (spec 40 F29).
    Duplicates(PathBuf),
}

/// A folder in the disk usage view: the scan of `root`, zoomed into `path`
/// (`root` itself or a folder below it).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsagePlace {
    pub root: PathBuf,
    pub path: PathBuf,
}

impl UsagePlace {
    /// The scan of `root`, showing `root`.
    pub fn of(root: impl Into<PathBuf>) -> Self {
        let root = root.into();
        UsagePlace {
            path: root.clone(),
            root,
        }
    }

    /// The folder's name in the breadcrumb: "Macintosh HD" for `/`.
    pub fn name(&self, boot_volume_name: &str) -> String {
        if self.path == Path::new("/") {
            boot_volume_name.to_string()
        } else {
            nf_core::entry::display_name(&self.path)
        }
    }
}

/// A remote folder: the connection and an absolute `/`-separated path.
#[derive(Clone)]
pub struct RemoteLocation {
    pub vfs: Arc<dyn Vfs>,
    pub path: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchQuery {
    pub text: String,
    /// Folder the search is limited to, if any.
    pub scope: Option<PathBuf>,
    /// A Find Files search (spec 40 F32) instead of a palette query.
    pub find: Option<crate::find::FindHandle>,
}

impl TabLocation {
    pub fn local(path: impl Into<PathBuf>) -> Self {
        TabLocation::Local(path.into())
    }

    /// This place as tabs show it: the Trash folder itself (`~/.Trash`, a
    /// drive's `.Trashes/501`) is the Trash (spec 40 F33).
    pub fn canonical(self) -> Self {
        match self {
            TabLocation::Local(path)
                if nf_core::trash::is_trash_folder(&path, &nf_core::places::home_dir()) =>
            {
                TabLocation::Trash
            }
            other => other,
        }
    }

    /// This place as a tab goes there: [`canonical`](Self::canonical), and
    /// without the detour over the startup disk's link in `/Volumes`
    /// (spec 25 "Go to Computer").
    pub fn resolved(self, cx: &gpui::App) -> Self {
        let direct = |path: &Path| crate::sidebar::direct_path(path, cx).into_owned();
        match self {
            TabLocation::Local(path) => TabLocation::Local(direct(&path)).canonical(),
            TabLocation::DiskUsage(place) => TabLocation::DiskUsage(UsagePlace {
                root: direct(&place.root),
                path: direct(&place.path),
            }),
            TabLocation::Duplicates(root) => TabLocation::Duplicates(direct(&root)),
            other => other,
        }
    }

    /// The Trash, or a folder in it (spec 40 F33).
    pub fn is_in_trash(&self) -> bool {
        match self {
            TabLocation::Trash => true,
            TabLocation::Local(path) => {
                nf_core::trash::is_in_trash(path, &nf_core::places::home_dir())
            }
            _ => false,
        }
    }

    /// The disk usage of `root` (spec 40 F28).
    pub fn disk_usage(root: impl Into<PathBuf>) -> Self {
        TabLocation::DiskUsage(UsagePlace::of(root))
    }

    /// The duplicates below `root` (spec 40 F29).
    pub fn duplicates(root: impl Into<PathBuf>) -> Self {
        TabLocation::Duplicates(root.into())
    }

    pub fn local_path(&self) -> Option<&Path> {
        match self {
            TabLocation::Local(path) => Some(path),
            _ => None,
        }
    }

    /// True for locations that list a folder (local or remote).
    pub fn is_folder(&self) -> bool {
        matches!(self, TabLocation::Local(_) | TabLocation::Remote(_))
    }

    /// True for lists of Mac files from many folders that are not a folder
    /// themselves: search results (F19), Recents (F27), the Trash (F33) and
    /// Smart Folders (F43). Nothing can be pasted or created in them.
    pub fn is_results(&self) -> bool {
        matches!(
            self,
            TabLocation::SearchResults(_)
                | TabLocation::Recents
                | TabLocation::Trash
                | TabLocation::SmartFolder(_)
        )
    }

    /// True when the listed items are files on this Mac with their real
    /// paths: local folders and [results](Self::is_results).
    pub fn has_mac_items(&self) -> bool {
        matches!(self, TabLocation::Local(_)) || self.is_results()
    }

    /// The tab chip title (spec 11): the folder name, "Macintosh HD" for the
    /// disk root, the server name at a remote root. To show it, use
    /// [`TabLocation::title_in`].
    pub fn title(&self, boot_volume_name: &str) -> String {
        match self {
            TabLocation::Local(path) if path == Path::new("/") => boot_volume_name.to_string(),
            TabLocation::Local(path) => nf_core::entry::display_name(path),
            TabLocation::Remote(remote) if remote.path == "/" || remote.path.is_empty() => {
                remote.vfs.display_name()
            }
            TabLocation::Remote(remote) => nf_core::vfs::file_name(&remote.path).to_string(),
            TabLocation::SearchResults(query) if query.find.is_some() => {
                tr("Find Files").to_string()
            }
            TabLocation::SearchResults(query) => tf!("Search: {}", query.text),
            TabLocation::Recents => tr("Recents").to_string(),
            TabLocation::Trash => tr(nf_core::trash::TRASH_LABEL).to_string(),
            TabLocation::SmartFolder(path) => nf_search::smart_folders::name(path),
            TabLocation::Settings => tr("⚙ Settings").to_string(),
            TabLocation::DiskUsage(place) => {
                tf!("Disk Usage: {}", place.name(boot_volume_name))
            }
            TabLocation::Duplicates(root) => {
                tf!("Duplicates: {}", folder_name(root, boot_volume_name))
            }
        }
    }

    /// The title with the user's names for saved searches (spec 40 F14).
    pub fn title_in(&self, cx: &gpui::App) -> String {
        crate::search::saved::name_of(self, cx)
            .unwrap_or_else(|| self.title(&crate::sidebar::boot_volume_name(cx)))
    }

    /// The enclosing folder, if there is one (the Trash for a folder that
    /// was put there).
    pub fn parent(&self) -> Option<TabLocation> {
        match self {
            TabLocation::Local(path) => path
                .parent()
                .map(|p| TabLocation::Local(p.to_path_buf()).canonical()),
            TabLocation::Remote(remote) if remote.path != "/" && !remote.path.is_empty() => {
                Some(TabLocation::Remote(RemoteLocation {
                    vfs: remote.vfs.clone(),
                    path: nf_core::vfs::parent(&remote.path).to_string(),
                }))
            }
            TabLocation::DiskUsage(place) if place.path != place.root => {
                let parent = place.path.parent()?;
                parent.starts_with(&place.root).then(|| {
                    TabLocation::DiskUsage(UsagePlace {
                        root: place.root.clone(),
                        path: parent.to_path_buf(),
                    })
                })
            }
            _ => None,
        }
    }

    /// The name of this location inside its parent (for "select the folder
    /// you came from").
    pub fn name_in_parent(&self) -> Option<String> {
        match self {
            TabLocation::Local(path) => path.file_name().map(|n| n.to_string_lossy().into_owned()),
            TabLocation::Remote(remote) => {
                Some(nf_core::vfs::file_name(&remote.path).to_string()).filter(|n| !n.is_empty())
            }
            TabLocation::DiskUsage(place) => place
                .path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned()),
            _ => None,
        }
    }

    /// A child folder of this location.
    pub fn child(&self, name: &str) -> Option<TabLocation> {
        match self {
            TabLocation::Local(path) => Some(TabLocation::Local(path.join(name))),
            TabLocation::Remote(remote) => Some(TabLocation::Remote(RemoteLocation {
                vfs: remote.vfs.clone(),
                path: nf_core::vfs::join(&remote.path, name),
            })),
            TabLocation::DiskUsage(place) => Some(TabLocation::DiskUsage(UsagePlace {
                root: place.root.clone(),
                path: place.path.join(name),
            })),
            _ => None,
        }
    }
}

impl PartialEq for TabLocation {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (TabLocation::Local(a), TabLocation::Local(b)) => a == b,
            (TabLocation::Remote(a), TabLocation::Remote(b)) => {
                Arc::ptr_eq(&a.vfs, &b.vfs) && a.path == b.path
            }
            (TabLocation::SearchResults(a), TabLocation::SearchResults(b)) => a == b,
            (TabLocation::Recents, TabLocation::Recents) => true,
            (TabLocation::Trash, TabLocation::Trash) => true,
            (TabLocation::SmartFolder(a), TabLocation::SmartFolder(b)) => a == b,
            (TabLocation::Settings, TabLocation::Settings) => true,
            (TabLocation::DiskUsage(a), TabLocation::DiskUsage(b)) => a == b,
            (TabLocation::Duplicates(a), TabLocation::Duplicates(b)) => a == b,
            _ => false,
        }
    }
}

impl fmt::Debug for TabLocation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TabLocation::Local(path) => write!(f, "Local({})", path.display()),
            TabLocation::Remote(remote) => {
                write!(f, "Remote({})", remote.vfs.display_url(&remote.path))
            }
            TabLocation::SearchResults(query) => write!(f, "SearchResults({:?})", query.text),
            TabLocation::Recents => write!(f, "Recents"),
            TabLocation::Trash => write!(f, "Trash"),
            TabLocation::SmartFolder(path) => write!(f, "SmartFolder({})", path.display()),
            TabLocation::Settings => write!(f, "Settings"),
            TabLocation::DiskUsage(place) => {
                write!(
                    f,
                    "DiskUsage({} in {})",
                    place.path.display(),
                    place.root.display()
                )
            }
            TabLocation::Duplicates(root) => write!(f, "Duplicates({})", root.display()),
        }
    }
}

/// A folder's name as tabs show it: "Macintosh HD" for `/`.
pub fn folder_name(path: &Path, boot_volume_name: &str) -> String {
    if path == Path::new("/") {
        boot_volume_name.to_string()
    } else {
        nf_core::entry::display_name(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles() {
        assert_eq!(
            TabLocation::local("/").title("Macintosh HD"),
            "Macintosh HD"
        );
        assert_eq!(
            TabLocation::local("/Users/me/Documents").title("HD"),
            "Documents"
        );
        assert_eq!(TabLocation::Settings.title("HD"), "⚙ Settings");
        assert_eq!(TabLocation::Recents.title("HD"), "Recents");
    }

    #[test]
    fn the_trash_is_one_place_and_the_parent_of_what_is_in_it() {
        let trash = nf_core::places::home_dir().join(".Trash");
        assert_eq!(
            TabLocation::local(trash.clone()).canonical(),
            TabLocation::Trash
        );
        assert_eq!(
            TabLocation::local("/Volumes/USB/.Trashes/501").canonical(),
            TabLocation::Trash
        );
        assert_eq!(
            TabLocation::local("/Volumes/USB").canonical(),
            TabLocation::local("/Volumes/USB")
        );
        let old = TabLocation::local(trash.join("Old Website"));
        assert_eq!(old.parent(), Some(TabLocation::Trash));
        assert_eq!(old.child("img").unwrap().parent(), Some(old.clone()));
        assert!(old.is_in_trash() && TabLocation::Trash.is_in_trash());
        assert!(!TabLocation::local("/Users").is_in_trash());
        assert!(TabLocation::Trash.is_results() && TabLocation::Trash.has_mac_items());
        assert!(!TabLocation::Trash.is_folder());
        assert_eq!(TabLocation::Trash.parent(), None);
        assert_eq!(TabLocation::Trash.title("HD"), "Trash");
    }

    #[test]
    fn recents_is_a_list_of_mac_files_but_not_a_folder() {
        assert!(TabLocation::Recents.is_results());
        assert!(TabLocation::Recents.has_mac_items());
        assert!(!TabLocation::Recents.is_folder());
        assert_eq!(TabLocation::Recents.parent(), None);
        assert_eq!(TabLocation::Recents.child("a"), None);
        assert!(TabLocation::local("/").has_mac_items());
        assert!(!TabLocation::local("/").is_results());
        assert!(!TabLocation::Settings.has_mac_items());
    }

    #[test]
    fn a_smart_folder_is_a_list_and_not_the_file_it_comes_from() {
        let path = "/Users/me/Library/Saved Searches/Tax receipts.savedSearch";
        let smart = TabLocation::SmartFolder(path.into());
        assert_eq!(smart.title("HD"), "Tax receipts");
        assert!(smart.is_results() && smart.has_mac_items() && !smart.is_folder());
        assert_eq!((smart.parent(), smart.child("a")), (None, None));
        assert_eq!(smart.local_path(), None);
        assert_ne!(smart, TabLocation::local(path));
        assert_eq!(smart, TabLocation::SmartFolder(path.into()));
    }

    #[test]
    fn disk_usage_stays_inside_its_scan() {
        let home = TabLocation::disk_usage("/Users/me");
        assert_eq!(home.parent(), None);
        assert_eq!(home.title("HD"), "Disk Usage: me");
        assert_eq!(TabLocation::disk_usage("/").title("HD"), "Disk Usage: HD");
        let lib = home.child("Library").unwrap();
        assert_eq!(lib.parent(), Some(home.clone()));
        assert_eq!(lib.name_in_parent().as_deref(), Some("Library"));
        assert!(!lib.is_folder() && !lib.is_results() && !lib.has_mac_items());
        assert_eq!(lib.local_path(), None);
        assert_ne!(lib, TabLocation::local("/Users/me/Library"));
    }

    #[test]
    fn duplicates_is_a_tab_of_its_own() {
        let dups = TabLocation::duplicates("/Users/me/Pictures");
        assert_eq!(dups.title("HD"), "Duplicates: Pictures");
        assert_eq!(TabLocation::duplicates("/").title("HD"), "Duplicates: HD");
        assert_eq!(dups.parent(), None);
        assert_eq!(dups.child("x"), None);
        assert!(!dups.is_folder() && !dups.is_results() && !dups.has_mac_items());
        assert_eq!(dups.local_path(), None);
        assert_ne!(dups, TabLocation::local("/Users/me/Pictures"));
        assert_eq!(dups, TabLocation::duplicates("/Users/me/Pictures"));
    }

    #[test]
    fn parents_and_children() {
        let docs = TabLocation::local("/Users/me/Documents");
        assert_eq!(docs.parent(), Some(TabLocation::local("/Users/me")));
        assert_eq!(docs.name_in_parent().as_deref(), Some("Documents"));
        assert_eq!(TabLocation::local("/").parent(), None);
        assert_eq!(
            TabLocation::local("/Users").child("me"),
            Some(TabLocation::local("/Users/me"))
        );
        assert_eq!(TabLocation::Settings.parent(), None);
    }
}
