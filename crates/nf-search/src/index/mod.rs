//! The in-memory file index of the home folder (spec 30 §1).
//!
//! Paths are stored home-relative in two string arenas (original and
//! folded) so a million entries cost two allocations instead of two
//! million. [`build::build`] walks the disk; [`Index::from_entries`] builds
//! an index from a list (tests, benchmarks).

pub mod build;

use std::path::{Path, PathBuf};
use std::time::Duration;

use rayon::prelude::*;

use crate::fold::fold;

/// One indexed file or folder (offsets into the index's arenas).
#[derive(Clone, Copy, Debug)]
struct Slot {
    orig: u32,
    orig_len: u16,
    orig_name: u16,
    folded: u32,
    folded_len: u16,
    folded_name: u16,
    depth: u16,
    is_dir: bool,
}

pub struct Index {
    home: PathBuf,
    orig: String,
    folded: String,
    slots: Vec<Slot>,
    partial: bool,
    build_time: Duration,
}

impl std::fmt::Debug for Index {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Index")
            .field("home", &self.home)
            .field("entries", &self.slots.len())
            .field("partial", &self.partial)
            .finish()
    }
}

impl Index {
    /// An index of home-relative paths (`Documents/plan.pdf`) and whether
    /// each is a folder, in this order.
    pub fn from_entries<S: AsRef<str> + Sync>(home: &Path, entries: &[(S, bool)]) -> Index {
        let folded: Vec<String> = entries
            .par_iter()
            .map(|(rel, _)| fold(rel.as_ref()))
            .collect();
        let total_orig: usize = entries.iter().map(|(r, _)| r.as_ref().len()).sum();
        let total_folded: usize = folded.iter().map(String::len).sum();
        let mut index = Index {
            home: home.to_path_buf(),
            orig: String::with_capacity(total_orig),
            folded: String::with_capacity(total_folded),
            slots: Vec::with_capacity(entries.len()),
            partial: false,
            build_time: Duration::ZERO,
        };
        for ((rel, is_dir), folded) in entries.iter().zip(folded) {
            let rel = rel.as_ref();
            if rel.is_empty() || rel.len() > u16::MAX as usize || folded.len() > u16::MAX as usize {
                continue;
            }
            let name_start = |s: &str| s.rfind('/').map(|i| i + 1).unwrap_or(0) as u16;
            let slot = Slot {
                orig: index.orig.len() as u32,
                orig_len: rel.len() as u16,
                orig_name: name_start(rel),
                folded: index.folded.len() as u32,
                folded_len: folded.len() as u16,
                folded_name: name_start(&folded),
                depth: rel.split('/').count() as u16,
                is_dir: *is_dir,
            };
            if index.orig.len() + rel.len() > u32::MAX as usize {
                break;
            }
            index.orig.push_str(rel);
            index.folded.push_str(&folded);
            index.slots.push(slot);
        }
        index
    }

    pub fn home(&self) -> &Path {
        &self.home
    }

    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    /// The last build stopped at a limit (entries or time).
    pub fn is_partial(&self) -> bool {
        self.partial
    }

    /// How long the walk that produced this index took.
    pub fn build_time(&self) -> Duration {
        self.build_time
    }

    pub(crate) fn set_build_info(&mut self, partial: bool, build_time: Duration) {
        self.partial = partial;
        self.build_time = build_time;
    }

    /// Home-relative path as stored on disk.
    pub fn rel(&self, ix: usize) -> &str {
        let s = &self.slots[ix];
        &self.orig[s.orig as usize..s.orig as usize + s.orig_len as usize]
    }

    /// The basename.
    pub fn name(&self, ix: usize) -> &str {
        let s = &self.slots[ix];
        &self.rel(ix)[s.orig_name as usize..]
    }

    /// Byte offset of the basename inside [`Index::rel`].
    pub fn name_start(&self, ix: usize) -> usize {
        self.slots[ix].orig_name as usize
    }

    /// Folded home-relative path.
    pub fn folded(&self, ix: usize) -> &str {
        let s = &self.slots[ix];
        &self.folded[s.folded as usize..s.folded as usize + s.folded_len as usize]
    }

    /// Folded basename.
    pub fn folded_name(&self, ix: usize) -> &str {
        let s = &self.slots[ix];
        &self.folded(ix)[s.folded_name as usize..]
    }

    /// Byte offset of the basename inside [`Index::folded`].
    pub fn folded_name_start(&self, ix: usize) -> usize {
        self.slots[ix].folded_name as usize
    }

    pub fn depth(&self, ix: usize) -> usize {
        self.slots[ix].depth as usize
    }

    pub fn is_dir(&self, ix: usize) -> bool {
        self.slots[ix].is_dir
    }

    pub fn abs_path(&self, ix: usize) -> PathBuf {
        self.home.join(self.rel(ix))
    }
}

/// The parent of a home-relative path ("" for items directly in home).
pub fn rel_parent(rel: &str) -> &str {
    rel.rfind('/').map(|i| &rel[..i]).unwrap_or("")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stores_paths_names_and_depths() {
        let index = Index::from_entries(
            Path::new("/Users/me"),
            &[("Docs", true), ("Docs/Cafe\u{301}.txt", false)],
        );
        assert_eq!(index.len(), 2);
        assert_eq!(index.rel(1), "Docs/Cafe\u{301}.txt");
        assert_eq!(index.name(1), "Cafe\u{301}.txt");
        assert_eq!(index.folded(1), "docs/caf\u{e9}.txt");
        assert_eq!(index.folded_name(1), "caf\u{e9}.txt");
        assert_eq!(index.depth(0), 1);
        assert_eq!(index.depth(1), 2);
        assert!(index.is_dir(0) && !index.is_dir(1));
        assert_eq!(
            index.abs_path(1),
            PathBuf::from("/Users/me/Docs/Cafe\u{301}.txt")
        );
    }

    #[test]
    fn parents() {
        assert_eq!(rel_parent("a/b/c.txt"), "a/b");
        assert_eq!(rel_parent("c.txt"), "");
    }
}
