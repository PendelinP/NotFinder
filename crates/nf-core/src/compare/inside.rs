//! What is in the folders that are on both sides, and what follows from it:
//! the result of each folder, or one list with the items of all subfolders.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

use super::pairs::{match_items, Comparison, Options, Pair, Summary};
use super::side::Side;
use super::status::Status;
use crate::entry::Entry;

/// What was read of the folders that are on both sides, at any depth. The
/// two compared folders themselves aren't in it.
#[derive(Clone, Debug, Default)]
pub struct Inside {
    /// Left and right, by the folder's path.
    sides: [HashMap<Arc<Path>, Folder>; 2],
}

#[derive(Clone, Debug)]
struct Folder {
    read: Arc<Side>,
    /// Its counterpart on the other side.
    other: Arc<Path>,
}

impl Inside {
    /// What was read of `folder` on `side` (0 is left, 1 is right).
    pub fn get(&self, side: usize, folder: &Path) -> Option<&Arc<Side>> {
        self.sides[side].get(folder).map(|folder| &folder.read)
    }

    /// The folder that `folder` on `side` is compared with.
    pub fn counterpart(&self, side: usize, folder: &Path) -> Option<&Arc<Path>> {
        self.sides[side].get(folder).map(|folder| &folder.other)
    }

    pub fn is_empty(&self) -> bool {
        self.sides.iter().all(HashMap::is_empty)
    }

    /// The number of items that were read.
    pub fn len(&self) -> usize {
        let folders = self.sides.iter().flat_map(HashMap::values);
        folders.map(|folder| folder.read.entries.len()).sum()
    }

    /// Keep what was read of `folder`, which belongs to `other`.
    pub fn put(&mut self, side: usize, folder: Arc<Path>, other: Arc<Path>, read: Arc<Side>) {
        if let Some(before) = self.get(side, &folder).cloned() {
            self.follow(side, &before, &read);
        }
        self.sides[side].insert(folder, Folder { read, other });
    }

    /// A folder was read once more. What is known about its subfolders that
    /// aren't there any more is forgotten: one that comes back can be
    /// another one.
    pub fn follow(&mut self, side: usize, before: &Side, now: &Side) {
        let there: HashSet<&Path> = subfolders(now).collect();
        for folder in subfolders(before).filter(|folder| !there.contains(folder)) {
            self.forget(side, folder);
        }
    }

    /// Another folder is at `folder` now: forget what was read of it and
    /// everything below it.
    pub fn forget(&mut self, side: usize, folder: &Path) {
        if self.sides[side].contains_key(folder) {
            self.sides[side].retain(|path, _| !path.starts_with(folder));
        }
    }

    /// The left side becomes the right one.
    pub fn swap(&mut self) {
        self.sides.swap(0, 1);
    }

    /// The folders of `side` with something that couldn't be read.
    pub fn unread(&self, side: usize) -> impl Iterator<Item = &Arc<Path>> {
        let folders = self.sides[side].iter();
        folders.filter_map(|(path, folder)| folder.read.has_unread().then_some(path))
    }
}

fn subfolders(side: &Side) -> impl Iterator<Item = &Path> {
    let entries = side.entries.iter().filter(|entry| can_enter(entry));
    entries.map(|entry| entry.path.as_path())
}

/// Links aren't followed: they can lead in circles, or out of the folder.
pub(super) fn can_enter(entry: &Entry) -> bool {
    entry.is_dir && !entry.is_symlink
}

/// Whether to look into the two items of `pair`.
pub(super) fn is_folder_pair(pair: &Pair, left: &Side, right: &Side) -> bool {
    pair.status == Status::NotChecked
        && pair.left.is_some_and(|ix| can_enter(&left.entries[ix]))
        && pair.right.is_some_and(|ix| can_enter(&right.entries[ix]))
}

/// The rows of a comparison and the items they stand for.
#[derive(Clone, Debug)]
pub struct Layout {
    /// The items of the compared folders. With subfolders also those inside,
    /// each named by its path below the compared folder ("Videos/a.mov").
    pub sides: [Side; 2],
    /// In no order yet ([`Comparison::sort`]).
    pub comparison: Comparison,
}

/// Compare two folders, with what was read of the folders inside.
///
/// Without `subfolders` each folder on both sides has one row, and its
/// result says whether everything inside is the same. With `subfolders` the
/// items inside take its place. These keep a row of their own:
/// * a folder on one side only: it is copied as a whole,
/// * a folder nobody has looked into yet, or that couldn't be opened,
/// * packages such as apps, which are one item to the user.
///
/// Can take a moment for large folders: call it off the UI thread then.
pub fn lay_out(
    left: &Side,
    right: &Side,
    inside: &Inside,
    subfolders: bool,
    options: &Options,
) -> Layout {
    let mut rows = Rows {
        inside,
        options,
        entries: Default::default(),
        pairs: Vec::new(),
        incomplete: left.unfinished.is_some() || right.unfinished.is_some(),
    };
    if subfolders {
        rows.add_items(left, right, &Place::default());
        let [on_left, on_right] = rows.entries;
        let with = |side: &Side, entries| Side {
            entries: Arc::new(entries),
            unfinished: side.unfinished.clone(),
            ..*side
        };
        return Layout {
            sides: [with(left, on_left), with(right, on_right)],
            comparison: Comparison {
                pairs: rows.pairs,
                incomplete: rows.incomplete,
            },
        };
    }
    let mut pairs = match_items(left, right, options);
    for pair in &mut pairs {
        if let Some([l, r]) = rows.opened(pair, left, right) {
            rows.tally(&l, &r).tell(pair);
        }
    }
    Layout {
        sides: [left.clone(), right.clone()],
        comparison: Comparison {
            pairs,
            incomplete: rows.incomplete,
        },
    }
}

/// Where the items of a subfolder are in the list.
#[derive(Default)]
struct Place {
    /// The path of the folder on both sides, with a slash at the end.
    paths: [String; 2],
    /// Items in a hidden folder are hidden, too.
    hidden: [bool; 2],
}

/// What is in a folder.
#[derive(Default)]
struct Tally {
    /// Of the items directly in it.
    summary: Summary,
    /// The items at any depth that are different or only on one side.
    differences: usize,
}

impl Tally {
    fn add(&mut self, pair: &Pair) {
        self.summary.add(pair.status);
        self.differences += match pair.inside {
            0 => usize::from(pair.status.is_difference()),
            inside => inside,
        };
    }

    /// Give the folder's row its result.
    fn tell(&self, folder: &mut Pair) {
        folder.status = self.summary.folder_status();
        folder.inside = self.differences;
    }
}

struct Rows<'a> {
    inside: &'a Inside,
    options: &'a Options,
    entries: [Vec<Entry>; 2],
    pairs: Vec<Pair>,
    incomplete: bool,
}

impl Rows<'_> {
    /// What was read of the two folders of `pair`, if they are folders and
    /// someone has looked into both.
    fn opened(&self, pair: &Pair, left: &Side, right: &Side) -> Option<[Arc<Side>; 2]> {
        if !is_folder_pair(pair, left, right) {
            return None;
        }
        let l = self.inside.get(0, &left.entries[pair.left?].path)?;
        let r = self.inside.get(1, &right.entries[pair.right?].path)?;
        Some([l.clone(), r.clone()])
    }

    fn tally(&self, left: &Side, right: &Side) -> Tally {
        let mut tally = Tally::default();
        tally.summary.incomplete = left.unfinished.is_some() || right.unfinished.is_some();
        for mut pair in match_items(left, right, self.options) {
            if let Some([l, r]) = self.opened(&pair, left, right) {
                self.tally(&l, &r).tell(&mut pair);
            }
            tally.add(&pair);
        }
        tally
    }

    /// Add the rows of two folders, and of those in them.
    fn add_items(&mut self, left: &Side, right: &Side, place: &Place) {
        for mut pair in match_items(left, right, self.options) {
            if pair.status == Status::Ignored {
                continue;
            }
            let items = [
                pair.left.map(|ix| &left.entries[ix]),
                pair.right.map(|ix| &right.entries[ix]),
            ];
            if let Some([l, r]) = self.opened(&pair, left, right) {
                let is_package = items.iter().flatten().any(|entry| entry.is_package);
                if !is_package && was_opened(&l) && was_opened(&r) {
                    self.incomplete |= l.unfinished.is_some() || r.unfinished.is_some();
                    self.add_items(&l, &r, &place.inside(items));
                    continue;
                }
                self.tally(&l, &r).tell(&mut pair);
            }
            let [l, r] = [0, 1].map(|side| {
                let mut entry = items[side]?.clone();
                entry.name.insert_str(0, &place.paths[side]);
                entry.is_hidden |= place.hidden[side];
                self.entries[side].push(entry);
                Some(self.entries[side].len() - 1)
            });
            (pair.left, pair.right) = (l, r);
            self.pairs.push(pair);
        }
    }
}

/// At least some of the folder could be read.
fn was_opened(side: &Side) -> bool {
    side.unfinished.is_none() || !side.entries.is_empty()
}

impl Place {
    /// The place of the items in the folder `folders`, given on both sides.
    fn inside(&self, folders: [Option<&Entry>; 2]) -> Place {
        let of = |side: usize| match folders[side] {
            Some(folder) => (
                format!("{}{}/", self.paths[side], folder.name),
                self.hidden[side] || folder.is_hidden,
            ),
            None => Default::default(),
        };
        let [(left, hidden_left), (right, hidden_right)] = [0, 1].map(of);
        Place {
            paths: [left, right],
            hidden: [hidden_left, hidden_right],
        }
    }
}

#[cfg(test)]
#[path = "inside_tests.rs"]
mod tests;
