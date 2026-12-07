//! Recently visited local folders (spec 13 "Recents"), newest first,
//! persisted as `recents.json`. Pure: no disk access here.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// How many folders are remembered (the sidebar shows the first N).
pub const MAX_RECENTS: usize = 12;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Recents {
    pub folders: Vec<PathBuf>,
}

impl Recents {
    /// Move `folder` to the top (no duplicates, at most 12). Returns
    /// whether the list changed.
    pub fn visit(&mut self, folder: &Path) -> bool {
        if self.folders.first().is_some_and(|f| f == folder) {
            return false;
        }
        self.folders.retain(|f| f != folder);
        self.folders.insert(0, folder.to_path_buf());
        self.folders.truncate(MAX_RECENTS);
        true
    }

    /// Drop folders that no longer exist (done at startup).
    pub fn retain_existing(&mut self, exists: impl Fn(&Path) -> bool) -> bool {
        let before = self.folders.len();
        self.folders.retain(|f| exists(f));
        self.folders.truncate(MAX_RECENTS);
        self.folders.len() != before
    }

    /// The first `n` folders.
    pub fn shown(&self, n: usize) -> &[PathBuf] {
        &self.folders[..n.min(self.folders.len())]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newest_first_without_duplicates() {
        let mut r = Recents::default();
        assert!(r.visit(Path::new("/a")));
        assert!(r.visit(Path::new("/b")));
        assert!(!r.visit(Path::new("/b")));
        assert!(r.visit(Path::new("/a")));
        assert_eq!(r.folders, vec![PathBuf::from("/a"), PathBuf::from("/b")]);
        assert_eq!(r.shown(1), &[PathBuf::from("/a")]);
        assert_eq!(r.shown(5).len(), 2);
        assert!(r.shown(0).is_empty());
    }

    #[test]
    fn capped_at_twelve() {
        let mut r = Recents::default();
        for i in 0..20 {
            r.visit(&PathBuf::from(format!("/f{i}")));
        }
        assert_eq!(r.folders.len(), MAX_RECENTS);
        assert_eq!(r.folders[0], PathBuf::from("/f19"));
    }

    #[test]
    fn prune_missing() {
        let mut r = Recents {
            folders: vec!["/a".into(), "/gone".into()],
        };
        assert!(r.retain_existing(|p| p != Path::new("/gone")));
        assert_eq!(r.folders, vec![PathBuf::from("/a")]);
    }
}
