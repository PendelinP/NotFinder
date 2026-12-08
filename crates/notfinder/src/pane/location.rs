//! What a tab shows. Every tab has exactly one [`TabLocation`].
//!
//! To add a kind of location: add a variant here, give it a title in
//! [`TabLocation::title`], and create its content in `pane/content.rs`.

use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use nf_core::vfs::Vfs;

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
    /// Settings shown as a tab (spec 34 §2).
    Settings,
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
}

impl TabLocation {
    pub fn local(path: impl Into<PathBuf>) -> Self {
        TabLocation::Local(path.into())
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
    /// themselves: search results (F19) and Recents (F27). Nothing can be
    /// pasted or created in them.
    pub fn is_results(&self) -> bool {
        matches!(self, TabLocation::SearchResults(_) | TabLocation::Recents)
    }

    /// True when the listed items are files on this Mac with their real
    /// paths: local folders, search results and Recents.
    pub fn has_mac_items(&self) -> bool {
        matches!(self, TabLocation::Local(_)) || self.is_results()
    }

    /// The tab chip title (spec 11): the folder name, "Macintosh HD" for the
    /// disk root, the server name at a remote root.
    pub fn title(&self, boot_volume_name: &str) -> String {
        match self {
            TabLocation::Local(path) if path == Path::new("/") => boot_volume_name.to_string(),
            TabLocation::Local(path) => nf_core::entry::display_name(path),
            TabLocation::Remote(remote) if remote.path == "/" || remote.path.is_empty() => {
                remote.vfs.display_name()
            }
            TabLocation::Remote(remote) => nf_core::vfs::file_name(&remote.path).to_string(),
            TabLocation::SearchResults(query) => format!("Search: {}", query.text),
            TabLocation::Recents => "Recents".to_string(),
            TabLocation::Settings => "⚙ Settings".to_string(),
        }
    }

    /// The enclosing folder, if there is one.
    pub fn parent(&self) -> Option<TabLocation> {
        match self {
            TabLocation::Local(path) => path.parent().map(|p| TabLocation::Local(p.to_path_buf())),
            TabLocation::Remote(remote) if remote.path != "/" && !remote.path.is_empty() => {
                Some(TabLocation::Remote(RemoteLocation {
                    vfs: remote.vfs.clone(),
                    path: nf_core::vfs::parent(&remote.path).to_string(),
                }))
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
            (TabLocation::Settings, TabLocation::Settings) => true,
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
            TabLocation::Settings => write!(f, "Settings"),
        }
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
