//! What a Smart Folder finds (spec 40 F43), newest first. Spotlight is asked
//! when the tab opens or comes back to the front, on Refresh, and when the
//! Smart Folder's own file changes. It isn't asked again and again like for
//! Recents: a Smart Folder can search the whole Mac.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;

use nf_core::{SortDirection, SortKey, SortSpec};
use nf_search::smart_folders::{Place, SmartFolder};

use super::load::ListResult;
use super::Listing;
use crate::pane::TabLocation;

const INITIAL_SORT: SortSpec = SortSpec {
    key: SortKey::DateModified,
    direction: SortDirection::Descending,
};

/// The sort the tab came to a Smart Folder with. The next folder gets it
/// back: Date Modified is a sort for folders too, so it would stay there.
#[derive(Default)]
pub(super) struct SortBefore(Option<SortSpec>);

impl SortBefore {
    /// The tab comes to a Smart Folder or, not `smart`, to another place
    /// with `sort`. Returns the sort to show; `default` is the one of the
    /// default view, for a tab that began with the Smart Folder.
    pub(super) fn arrive(&mut self, smart: bool, sort: SortSpec, default: SortSpec) -> SortSpec {
        if smart {
            self.0.get_or_insert(sort);
            return INITIAL_SORT;
        }
        match self.0.take() {
            Some(before) if before == SortSpec::default() => default,
            Some(before) => before,
            None => sort,
        }
    }
}

/// Where the Smart Folder shown looks, once its file was read.
#[derive(Clone, Default)]
pub(super) struct Places(Arc<Mutex<Option<Vec<Place>>>>);

impl Places {
    fn set(&self, places: Option<Vec<Place>>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = places;
    }

    fn get(&self) -> Option<Vec<Place>> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

/// The blocking read, for a background thread.
fn read(path: &Path, places: &Places) -> ListResult {
    let folder = SmartFolder::read(path);
    places.set(folder.as_ref().ok().map(|folder| folder.places.clone()));
    folder?.entries()
}

/// When the file at `path` changed last. Blocks.
pub(super) fn changed(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

impl Listing {
    /// The file of the Smart Folder shown.
    pub fn smart_folder(&self) -> Option<&Path> {
        match &self.location {
            TabLocation::SmartFolder(path) => Some(path),
            _ => None,
        }
    }

    /// Where the Smart Folder shown looks, as far as it is known yet.
    pub fn smart_folder_places(&self) -> Option<Vec<Place>> {
        self.smart_folder_places.get()
    }

    pub(super) fn smart_folder_reader(&self) -> Option<super::results::Reader> {
        let path = self.smart_folder()?.to_path_buf();
        let places = self.smart_folder_places.clone();
        Some(Box::new(move || read(&path, &places)))
    }

    /// The Smart Folder's file and the folder to watch for changes to it.
    pub(super) fn smart_folder_watched(&self) -> Option<(PathBuf, PathBuf)> {
        let path = self.smart_folder()?;
        Some((path.to_path_buf(), path.parent()?.to_path_buf()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nf_core::smart_folder::SmartFolderProblem as Problem;
    use nf_core::ListError;

    #[test]
    fn a_folder_after_a_smart_folder_keeps_its_sort() {
        let by = |key| SortSpec {
            key,
            ..Default::default()
        };
        let (size, name) = (by(SortKey::Size), by(SortKey::Name));
        let mut before = SortBefore::default();
        assert_eq!(before.arrive(false, size, name), size);
        assert_eq!(before.arrive(true, size, name), INITIAL_SORT);
        // From one Smart Folder to the next, sorted by name meanwhile.
        assert_eq!(before.arrive(true, name, name), INITIAL_SORT);
        assert_eq!(before.arrive(false, name, name), size);
        assert_eq!(before.arrive(false, INITIAL_SORT, name), INITIAL_SORT);
        // A tab that began with a Smart Folder has no sort of its own yet.
        before.arrive(true, SortSpec::default(), name);
        assert_eq!(before.arrive(false, INITIAL_SORT, name), name);
    }

    #[test]
    fn places_are_known_once_the_file_was_read() {
        let dir = crate::scripts::testdir::TestDir::new("smart-folder");
        let path = dir.path().join("Everything.savedSearch");
        // Without criteria, so that Spotlight isn't asked.
        let file = "<plist version=\"1.0\"><dict><key>RawQuery</key><string>true</string>\
                    </dict></plist>";
        std::fs::write(&path, file).unwrap();
        let places = Places::default();
        assert_eq!(places.get(), None);
        assert_eq!(read(&path, &places), Ok(Vec::new()));
        assert_eq!(places.get(), Some(vec![Place::ThisMac]));
        // Broken since: where it looked before is no longer true.
        std::fs::write(&path, "").unwrap();
        let broken = ListError::SmartFolder(Problem::NoSearch);
        assert_eq!(read(&path, &places), Err(broken));
        assert_eq!(places.get(), None);
    }
}
