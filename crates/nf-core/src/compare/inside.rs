//! What is in the folders that are on both sides, and what follows from it:
//! the result of each folder, or one list with the items of all subfolders.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::names::folded;
use super::pairs::{match_items, Comparison, Options, Pair, Summary};
use super::side::Side;
use super::status::Status;
use super::walk::Found;
use crate::entry::Entry;

/// What was read of the folders that are on both sides, at any depth. The
/// two compared folders themselves aren't in it.
///
/// A folder that changed is *stale* until it was read again: its old result
/// can still be shown, but it doesn't count as read ([`Inside::fresh`]).
#[derive(Clone, Debug, Default)]
pub struct Inside {
    /// Left and right.
    sides: [Known; 2],
}

/// The folders of one side.
#[derive(Clone, Debug, Default)]
struct Known {
    folders: HashMap<Arc<Path>, Folder>,
    /// The same ones by their [`folded`] path: on FAT and exFAT, macOS
    /// reports a change with another spelling than the folder has.
    spelled: HashMap<Arc<str>, Vec<Arc<Path>>>,
}

#[derive(Clone, Debug)]
struct Folder {
    read: Arc<Side>,
    /// Its counterpart on the other side.
    other: Arc<Path>,
    /// It has to be read again.
    stale: bool,
}

impl Inside {
    /// What was read of `folder` on `side` (0 is left, 1 is right), even if
    /// it is stale.
    pub fn get(&self, side: usize, folder: &Path) -> Option<&Arc<Side>> {
        let folder = self.sides[side].folders.get(folder)?;
        Some(&folder.read)
    }

    /// What was read of `folder`, unless it has to be read again.
    pub fn fresh(&self, side: usize, folder: &Path) -> Option<&Arc<Side>> {
        let folder = self.sides[side].folders.get(folder)?;
        (!folder.stale).then_some(&folder.read)
    }

    /// The folder that `folder` on `side` is compared with.
    pub fn counterpart(&self, side: usize, folder: &Path) -> Option<&Arc<Path>> {
        let folder = self.sides[side].folders.get(folder)?;
        Some(&folder.other)
    }

    /// Whether `folder` was read, however it is spelled.
    pub fn knows(&self, side: usize, folder: &Path) -> bool {
        !self.sides[side].spellings(folder).is_empty()
    }

    pub fn is_empty(&self) -> bool {
        self.sides.iter().all(|side| side.folders.is_empty())
    }

    /// The number of items that were read.
    pub fn len(&self) -> usize {
        let folders = self.sides.iter().flat_map(|side| side.folders.values());
        folders.map(|folder| folder.read.entries.len()).sum()
    }

    /// Keep what was read of these folders. What is known about subfolders
    /// that aren't in them any more is forgotten.
    pub fn put_all(&mut self, folders: impl IntoIterator<Item = Found>) {
        let mut gone = [Vec::new(), Vec::new()];
        for folder in folders {
            let Found {
                side,
                folder,
                other,
                read,
            } = folder;
            let known = &mut self.sides[side];
            let entry = Folder {
                read: read.clone(),
                other,
                stale: false,
            };
            match known.folders.insert(folder.clone(), entry) {
                Some(before) => gone[side].extend(gone_folders(&before.read, &read)),
                None => {
                    let spelling = folded(&folder.to_string_lossy());
                    known
                        .spelled
                        .entry(spelling.into())
                        .or_default()
                        .push(folder);
                }
            }
        }
        for (side, gone) in gone.iter().enumerate() {
            self.forget(side, gone.iter().map(PathBuf::as_path));
        }
    }

    /// The compared folder of `side` was read once more. A subfolder that
    /// isn't there any more is forgotten: one that comes back can be another
    /// one. Returns whether anything was.
    pub fn follow(&mut self, side: usize, before: &Side, now: &Side) -> bool {
        let gone = gone_folders(before, now);
        self.forget(side, gone.iter().map(PathBuf::as_path))
    }

    /// Other folders are at these paths now: forget what was read of them
    /// and everything below them. Returns whether there was anything.
    pub fn forget<'a>(&mut self, side: usize, folders: impl IntoIterator<Item = &'a Path>) -> bool {
        let known = &mut self.sides[side];
        let folders = folders.into_iter();
        let gone: HashSet<Arc<Path>> = folders.flat_map(|path| known.spellings(path)).collect();
        if !gone.is_empty() {
            known.retain(|path, _| !path.ancestors().any(|above| gone.contains(above)));
        }
        !gone.is_empty()
    }

    /// These folders changed: they have to be read again. Those that nobody
    /// has looked into don't matter.
    pub fn mark<'a>(&mut self, side: usize, folders: impl IntoIterator<Item = &'a Path>) {
        let known = &mut self.sides[side];
        for path in folders {
            for path in known.spellings(path) {
                if let Some(folder) = known.folders.get_mut(&path) {
                    folder.stale = true;
                }
            }
        }
    }

    /// Everything on `side` has to be read again.
    pub fn mark_all(&mut self, side: usize) {
        for folder in self.sides[side].folders.values_mut() {
            folder.stale = true;
        }
    }

    /// Read the folders again that have something that couldn't be read. One
    /// that couldn't be opened at all may be gone: the folder it is in knows.
    pub fn mark_unread(&mut self) {
        for side in 0..2 {
            let mut above = Vec::new();
            for (path, folder) in &mut self.sides[side].folders {
                folder.stale |= folder.read.has_unread();
                if folder.read.unfinished.is_some() {
                    above.extend(path.parent().map(Path::to_path_buf));
                }
            }
            self.mark(side, above.iter().map(PathBuf::as_path));
        }
    }

    pub fn has_stale(&self) -> bool {
        let mut folders = self.sides.iter().flat_map(|side| side.folders.values());
        folders.any(|folder| folder.stale)
    }

    /// Nobody reads the stale folders again: then nobody knows what is in
    /// them. Returns whether there were any.
    pub fn forget_stale(&mut self) -> bool {
        let any = self.has_stale();
        if any {
            for side in &mut self.sides {
                side.retain(|_, folder| !folder.stale);
            }
        }
        any
    }

    /// The left side becomes the right one.
    pub fn swap(&mut self) {
        self.sides.swap(0, 1);
    }
}

impl Known {
    /// The known folders that `path` can stand for: the one with exactly
    /// this path, or else those that are only spelled differently.
    fn spellings(&self, path: &Path) -> Vec<Arc<Path>> {
        if let Some((path, _)) = self.folders.get_key_value(path) {
            return vec![path.clone()];
        }
        let spelling = folded(&path.to_string_lossy());
        self.spelled.get(&*spelling).cloned().unwrap_or_default()
    }

    fn retain(&mut self, keep: impl Fn(&Path, &Folder) -> bool) {
        self.folders.retain(|path, folder| keep(path, folder));
        self.spelled.retain(|_, paths| {
            paths.retain(|path| self.folders.contains_key(path));
            !paths.is_empty()
        });
    }
}

/// The folders that were in `before` and aren't there `now`.
fn gone_folders(before: &Side, now: &Side) -> Vec<PathBuf> {
    fn folders(side: &Side) -> impl Iterator<Item = &Path> {
        let entries = side.entries.iter().filter(|entry| can_enter(entry));
        entries.map(|entry| entry.path.as_path())
    }
    let there: HashSet<&Path> = folders(now).collect();
    let gone = folders(before).filter(|path| !there.contains(path));
    gone.map(Path::to_path_buf).collect()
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
    /// Nobody has looked into some of the folders that are on both sides.
    pub unread: bool,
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
        unread: false,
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
            unread: rows.unread,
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
        unread: rows.unread,
    }
}

/// Where the items of a subfolder are in the list.
#[derive(Default)]
struct Place {
    /// The path of the folder on both sides, with a slash at the end.
    paths: [String; 2],
    /// Items in a hidden folder are hidden, too. A folder that is hidden on
    /// one side only is in the list, and so are the items in it.
    hidden: bool,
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
    options: &'a Options<'a>,
    entries: [Vec<Entry>; 2],
    pairs: Vec<Pair>,
    incomplete: bool,
    unread: bool,
}

impl Rows<'_> {
    /// What was read of the two folders of `pair`, if they are folders and
    /// someone has looked into both.
    fn opened(&mut self, pair: &Pair, left: &Side, right: &Side) -> Option<[Arc<Side>; 2]> {
        if !is_folder_pair(pair, left, right) {
            return None;
        }
        let l = self.inside.get(0, &left.entries[pair.left?].path);
        let r = self.inside.get(1, &right.entries[pair.right?].path);
        let both = l.zip(r).map(|(l, r)| [l.clone(), r.clone()]);
        self.unread |= both.is_none();
        both
    }

    fn tally(&mut self, left: &Side, right: &Side) -> Tally {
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
                entry.is_hidden |= place.hidden;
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
        let path = |side: usize| match folders[side] {
            Some(folder) => format!("{}{}/", self.paths[side], folder.name),
            None => String::new(),
        };
        let is_hidden = |folder: &Option<&Entry>| folder.is_some_and(|folder| folder.is_hidden);
        Place {
            paths: [0, 1].map(path),
            hidden: self.hidden || folders.iter().all(is_hidden),
        }
    }
}

#[cfg(test)]
#[path = "inside_tests.rs"]
mod tests;
