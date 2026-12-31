//! The folder a listing is in, as an item: the inspector shows it while no
//! item is focused (spec 32 §1). A folder on this Mac is read together with
//! its contents (`load.rs`), so its details are as fresh as they are. While it
//! is compared, the comparison reads the contents, and only the folder itself
//! is read here.

use std::path::Path;

use gpui::Context;
use nf_core::Entry;

use super::{Listing, ListingEvent, LoadState};
use crate::pane::TabLocation;

impl Listing {
    /// The folder this listing is in. `None` where that is no folder (search
    /// results, Recents, the Trash) and when it can't be listed.
    pub fn own_folder(&self) -> Option<Entry> {
        match &self.state {
            LoadState::Failed(_) => None,
            _ => own_folder(&self.location, self.folder.as_ref()),
        }
    }

    /// Read the folder itself again, but not what is in it: something else
    /// did that.
    pub(super) fn reread_own_folder(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.location.local_path().map(Path::to_path_buf) else {
            return;
        };
        let read = cx
            .background_executor()
            .spawn(async move { nf_core::listing::stat_entry(&path).ok() });
        self.folder_read = Some(cx.spawn(async move |this, cx| {
            let Some(read) = read.await else { return };
            this.update(cx, |this, cx| {
                if is_news(&this.location, this.folder.as_ref(), &read) {
                    this.folder = Some(read);
                    cx.emit(ListingEvent::Changed);
                    cx.notify();
                }
            })
            .ok();
        }));
    }
}

/// Whether `read` says something about the folder at `location` that isn't
/// `known`: the listing may be elsewhere by now.
fn is_news(location: &TabLocation, known: Option<&Entry>, read: &Entry) -> bool {
    location.local_path() == Some(read.path.as_path()) && known != Some(read)
}

/// The folder at `location`, `read` with its contents. Until then, and on
/// servers and phones, it is known by name only.
fn own_folder(location: &TabLocation, read: Option<&Entry>) -> Option<Entry> {
    match location {
        TabLocation::Local(path) => Some(match read {
            Some(folder) => folder.clone(),
            None => named(&nf_core::entry::display_name(path), path),
        }),
        TabLocation::Remote(remote) => Some(remote_folder(&location.title(""), &remote.path)),
        _ => None,
    }
}

/// The remote folder at `path`, which tabs call `title`: at the top that is
/// the server's name.
fn remote_folder(title: &str, path: &str) -> Entry {
    let (parent, name) = (nf_core::vfs::parent(path), nf_core::vfs::file_name(path));
    // Never a Mac file (remote/guard.rs).
    named(title, &crate::remote::guard::entry_path(parent, name))
}

fn named(name: &str, path: &Path) -> Entry {
    Entry {
        path: path.to_path_buf(),
        ..Entry::synthetic(name, true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pane::location::SearchQuery;

    #[test]
    fn a_folder_read_later_counts_only_while_the_listing_is_in_it() {
        let garden = named("Garden", Path::new("/Users/me/Garden"));
        let changed = Entry {
            modified: Some(std::time::SystemTime::now()),
            ..garden.clone()
        };
        let here = TabLocation::local("/Users/me/Garden");
        // A comparison can have its results before the folder was ever read.
        assert!(is_news(&here, None, &garden));
        assert!(is_news(&here, Some(&garden), &changed));
        assert!(!is_news(&here, Some(&garden), &garden));
        let elsewhere = TabLocation::local("/Users/me/Kitchen");
        assert!(!is_news(&elsewhere, None, &changed));
        assert!(!is_news(&TabLocation::Trash, None, &changed));
    }

    #[test]
    fn a_mac_folder_is_known_by_name_until_it_is_read() {
        let here = TabLocation::local("/Users/me/Garden");
        let folder = own_folder(&here, None).unwrap();
        assert_eq!(
            (folder.name.as_str(), folder.path.as_path()),
            ("Garden", Path::new("/Users/me/Garden"))
        );
        assert!(folder.is_navigable_dir());
        assert_eq!((folder.size, folder.modified), (None, None));

        let mut read = folder.clone();
        read.modified = Some(std::time::UNIX_EPOCH);
        assert_eq!(own_folder(&here, Some(&read)), Some(read));
    }

    #[test]
    fn places_that_are_no_folder_have_none() {
        let results = TabLocation::SearchResults(SearchQuery {
            text: "plan".into(),
            scope: Some("/Users/me/Garden".into()),
            find: None,
        });
        let smart = TabLocation::SmartFolder("/Work/Tax.savedSearch".into());
        for place in [results, TabLocation::Recents, TabLocation::Trash, smart] {
            assert_eq!(own_folder(&place, None), None, "{place:?}");
        }
    }

    #[test]
    fn a_server_s_folder_is_never_a_mac_path() {
        let top = remote_folder("me@example.com", "/");
        let below = remote_folder("www", "/srv/www");
        assert_eq!(
            (top.name.as_str(), below.name.as_str()),
            ("me@example.com", "www")
        );
        assert_eq!(
            crate::remote::guard::remote_path(&below.path).as_deref(),
            Some("/srv/www")
        );
        for folder in [top, below] {
            assert!(crate::remote::guard::is_remote_entry(&folder.path));
            assert!(folder.is_navigable_dir());
        }
    }
}
