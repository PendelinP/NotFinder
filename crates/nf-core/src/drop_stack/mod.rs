//! The Drop Stack (docs/specs/43-drop-stack.md): files collected from many
//! folders, to be delivered to one. The stack only remembers paths, so
//! nothing here touches a file; [`delivery`] plans and runs a delivery with
//! the transfer engine of [`crate::ops`], [`presence`] tells which files
//! are still where they were.
//!
//! Every selection added is a [`Group`]. A path is on the stack once at
//! most, whatever group it is in.

pub mod delivery;
mod labels;
pub mod presence;
mod summary;

use std::cmp::Ordering;
use std::collections::HashSet;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::entry::display_name;
use crate::natural::natural_cmp;

pub use labels::folder_label;
pub use summary::Summary;

/// A file or folder on the stack.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StackItem {
    pub path: PathBuf,
    /// A folder when it was added, for its icon.
    #[serde(default)]
    pub folder: bool,
}

impl StackItem {
    /// What is at `path` now (blocks). Not something that is gone, and no
    /// drive: that can't be moved.
    pub fn at(path: &Path) -> Option<StackItem> {
        let meta = std::fs::symlink_metadata(path).ok()?;
        let parent = std::fs::metadata(path.parent()?).ok()?;
        if !can_hold(path) || (meta.is_dir() && meta.dev() != parent.dev()) {
            return None;
        }
        let name = path.file_name()?.to_string_lossy();
        Some(StackItem {
            path: path.to_path_buf(),
            folder: meta.is_dir() && !crate::package::is_package_dir(path, &name),
        })
    }
}

/// One selection, in the order of its folder and names.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Group {
    pub id: u64,
    pub items: Vec<StackItem>,
}

/// The stack as saved in `drop_stack.json`: its groups, oldest first.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DropStack {
    groups: Vec<Group>,
    /// Ids are never used twice, so that undoing an old delivery can't mix
    /// its files into a newer group.
    next_id: u64,
}

/// Which files of the stack.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Which {
    All,
    Group(u64),
    /// One file of an expanded group.
    Item(PathBuf),
}

/// What [`DropStack::add`] did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Added {
    pub added: usize,
    /// Left out, because they were on the stack already.
    pub already: usize,
}

fn item_order(a: &StackItem, b: &StackItem) -> Ordering {
    let folder = |item: &StackItem| {
        let parent = item.path.parent().unwrap_or(Path::new(""));
        parent.to_string_lossy().into_owned()
    };
    natural_cmp(&folder(a), &folder(b))
        .then_with(|| natural_cmp(&display_name(&a.path), &display_name(&b.path)))
}

impl Group {
    pub fn paths(&self) -> impl Iterator<Item = &PathBuf> {
        self.items.iter().map(|item| &item.path)
    }

    /// The folder the files are in, if they share one.
    pub fn folder(&self) -> Option<&Path> {
        let first = self.items.first()?.path.parent()?;
        self.items
            .iter()
            .all(|item| item.path.parent() == Some(first))
            .then_some(first)
    }
}

impl DropStack {
    pub const EMPTY: DropStack = DropStack {
        groups: Vec::new(),
        next_id: 0,
    };

    /// The groups, oldest first.
    pub fn groups(&self) -> &[Group] {
        &self.groups
    }

    pub fn group(&self, id: u64) -> Option<&Group> {
        self.groups.iter().find(|group| group.id == id)
    }

    pub fn is_empty(&self) -> bool {
        self.groups.is_empty()
    }

    /// How many files are on the stack.
    pub fn count(&self) -> usize {
        self.groups.iter().map(|group| group.items.len()).sum()
    }

    pub fn paths(&self, which: &Which) -> Vec<PathBuf> {
        match which {
            Which::All => self.groups.iter().flat_map(Group::paths).cloned().collect(),
            Which::Group(id) => self
                .group(*id)
                .map(|group| group.paths().cloned().collect())
                .unwrap_or_default(),
            Which::Item(path) => self
                .groups
                .iter()
                .flat_map(Group::paths)
                .filter(|p| *p == path)
                .cloned()
                .collect(),
        }
    }

    /// Whose turn it is when the groups are delivered one by one: the first
    /// from the top with a file that can go. When none has, the first, so
    /// that its delivery says what is wrong.
    pub fn next_group(&self, can_go: impl Fn(&Path) -> bool) -> Option<u64> {
        let has_one = |group: &&Group| group.paths().any(|path| can_go(path));
        let next = self.groups.iter().find(has_one).or(self.groups.first());
        next.map(|group| group.id)
    }

    fn known(&self) -> HashSet<PathBuf> {
        self.groups.iter().flat_map(Group::paths).cloned().collect()
    }

    /// Add a selection as a new group. Files that are on the stack already
    /// stay in the group they are in, so adding the same selection again
    /// changes nothing.
    pub fn add(&mut self, items: Vec<StackItem>) -> Added {
        let mut known = self.known();
        let mut already = 0;
        let mut fresh = Vec::with_capacity(items.len());
        for item in items {
            if known.insert(item.path.clone()) {
                fresh.push(item);
            } else {
                already += 1;
            }
        }
        let added = fresh.len();
        if added > 0 {
            fresh.sort_by(item_order);
            self.groups.push(Group {
                id: self.next_id,
                items: fresh,
            });
            self.next_id += 1;
        }
        Added { added, already }
    }

    /// Take a group off. The files themselves are never touched, here and
    /// below.
    pub fn remove_group(&mut self, id: u64) -> bool {
        let before = self.groups.len();
        self.groups.retain(|group| group.id != id);
        self.groups.len() != before
    }

    pub fn clear(&mut self) -> bool {
        let had_any = !self.groups.is_empty();
        self.groups.clear();
        had_any
    }

    /// Take `paths` off, and return them in their groups for
    /// [`Self::put_back`]. A group that is left empty goes.
    pub fn take<'a>(&mut self, paths: impl IntoIterator<Item = &'a PathBuf>) -> Vec<Group> {
        let paths: HashSet<&PathBuf> = paths.into_iter().collect();
        let mut taken = Vec::new();
        for group in &mut self.groups {
            let (gone, kept) = std::mem::take(&mut group.items)
                .into_iter()
                .partition::<Vec<_>, _>(|item| paths.contains(&item.path));
            group.items = kept;
            if !gone.is_empty() {
                taken.push(Group {
                    id: group.id,
                    items: gone,
                });
            }
        }
        self.groups.retain(|group| !group.items.is_empty());
        taken
    }

    /// Put files back into the groups they were taken from. A group that is
    /// gone comes back in its old place. Files that were added again
    /// meanwhile stay where they are now.
    pub fn put_back(&mut self, groups: &[Group]) -> bool {
        let mut known = self.known();
        let mut changed = false;
        for group in groups {
            let items: Vec<StackItem> = group
                .items
                .iter()
                .filter(|item| known.insert(item.path.clone()))
                .cloned()
                .collect();
            if items.is_empty() {
                continue;
            }
            changed = true;
            let at = self.groups.partition_point(|g| g.id < group.id);
            match self.groups.get_mut(at).filter(|g| g.id == group.id) {
                Some(existing) => {
                    existing.items.extend(items);
                    existing.items.sort_by(item_order);
                }
                None => self.groups.insert(
                    at,
                    Group {
                        id: group.id,
                        items,
                    },
                ),
            }
            self.next_id = self.next_id.max(group.id + 1);
        }
        changed
    }

    /// Make sense of whatever a file held: no empty groups, no path twice,
    /// nothing that isn't a full path, ids in order.
    pub fn tidy(&mut self) {
        let mut known = HashSet::new();
        for group in &mut self.groups {
            group
                .items
                .retain(|item| can_hold(&item.path) && known.insert(item.path.clone()));
            group.items.sort_by(item_order);
        }
        self.groups.retain(|group| !group.items.is_empty());
        if !self.groups.is_sorted_by(|a, b| a.id < b.id) {
            for (id, group) in self.groups.iter_mut().enumerate() {
                group.id = id as u64;
            }
        }
        let after_last = self.groups.last().map_or(0, |g| g.id.saturating_add(1));
        self.next_id = self.next_id.max(after_last);
    }
}

/// Whether `path` can be on the stack: a full path with a name, so not `/`.
fn can_hold(path: &Path) -> bool {
    path.is_absolute() && path.file_name().is_some()
}

/// Of the files an undone delivery had taken off the stack, those that are
/// back in their place (blocks). They go back on the stack.
pub fn undone(taken: &[Group]) -> Vec<Group> {
    keep(taken, crate::ops::sys::exists)
}

/// Of the files an undone delivery had put back, those a redo delivered
/// again (blocks). `complete` is a redo without problems; after any other,
/// only files that left their place count, so none leaves the stack without
/// having been delivered.
pub fn redone(taken: &[Group], complete: bool) -> Vec<Group> {
    keep(taken, |path| complete || !crate::ops::sys::exists(path))
}

fn keep(groups: &[Group], wanted: impl Fn(&Path) -> bool) -> Vec<Group> {
    groups
        .iter()
        .map(|group| Group {
            id: group.id,
            items: group
                .items
                .iter()
                .filter(|item| wanted(&item.path))
                .cloned()
                .collect(),
        })
        .filter(|group| !group.items.is_empty())
        .collect()
}

#[cfg(test)]
mod tests;
