//! The result of a disk usage scan: every folder below the scanned one with
//! its total, and the larger files of each (F28 "What a scan keeps").
//!
//! Folders live in one arena ([`Tree::dirs`]) and point at their parent
//! and subfolders by index. A folder keeps its [`KEEP_PER_DIR`] largest
//! files and every file of at least [`KEEP_ABOVE`] bytes; the others are
//! summed into `rest_bytes`. That keeps a scan of a million files in a few
//! MB, and the largest files of any folder are still exact as long as they
//! are big enough to matter. Packages (apps, Photos libraries) count as one
//! item: their contents are summed, not kept.

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::path::{Path, PathBuf};

use super::category::Category;

pub type DirId = u32;

/// Files kept per folder no matter how small.
pub const KEEP_PER_DIR: usize = 24;
/// Files this large are always kept (8 MiB).
pub const KEEP_ABOVE: u64 = 8 << 20;

/// A file kept individually.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    pub name: Box<str>,
    /// Bytes allocated on disk.
    pub bytes: u64,
    /// Modification time, seconds since 1970.
    pub modified: i64,
    /// Last access, seconds since 1970.
    pub accessed: i64,
    pub category: Category,
}

/// A folder (or a package, shown as one item).
#[derive(Clone, Debug, Default)]
pub struct Dir {
    pub name: Box<str>,
    pub parent: Option<DirId>,
    /// Subfolders and packages.
    pub dirs: Vec<DirId>,
    /// The kept files directly inside, largest first.
    pub files: Vec<File>,
    /// Files directly inside that aren't kept: their bytes and number.
    pub rest_bytes: u64,
    pub rest_count: u64,
    /// Bytes of everything below (files of all subfolders included).
    pub bytes: u64,
    /// Files below, all subfolders included.
    pub file_count: u64,
    /// `bytes` split by category.
    pub by_category: [u64; Category::COUNT],
    /// Modification time, seconds since 1970.
    pub modified: i64,
    /// For a package: what its contents are. Packages have no kept files
    /// or subfolders.
    pub package: Option<Category>,
    /// The folder couldn't be read (no permission).
    pub unreadable: bool,
    /// Folders below (this one included) that couldn't be read.
    pub unreadable_count: u32,
    /// Moved to the Trash since the scan (no longer listed by its parent).
    pub removed: bool,
}

impl Dir {
    /// The category most of the bytes below belong to.
    pub fn main_category(&self) -> Category {
        if let Some(category) = self.package {
            return category;
        }
        let (index, _) = self
            .by_category
            .iter()
            .enumerate()
            .max_by_key(|(i, b)| (**b, Reverse(*i)))
            .unwrap_or((Category::Other.index(), &0));
        Category::ALL[index]
    }

    pub fn is_package(&self) -> bool {
        self.package.is_some()
    }

    /// Add `file` directly inside this folder (totals included; ancestors
    /// are the caller's business).
    pub(crate) fn add_file_totals(&mut self, bytes: u64, category: Category) {
        self.bytes += bytes;
        self.file_count += 1;
        self.by_category[category.index()] += bytes;
    }

    /// Keep the largest of `files` (sorted here) and sum up the rest.
    pub(crate) fn keep_files(&mut self, mut files: Vec<File>) {
        files.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.name.cmp(&b.name)));
        let keep = files
            .iter()
            .enumerate()
            .take_while(|(i, f)| *i < KEEP_PER_DIR || f.bytes >= KEEP_ABOVE)
            .count();
        for file in files.drain(keep..) {
            self.rest_bytes += file.bytes;
            self.rest_count += 1;
        }
        self.files = files;
    }
}

/// A folder as the walk returns it, before it joins the arena.
#[derive(Debug, Default)]
pub(crate) struct Subtree {
    pub dir: Dir,
    pub children: Vec<Subtree>,
}

/// An item of a folder: a subfolder (or package) or a kept file.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Item {
    Dir(DirId),
    File { dir: DirId, index: u32 },
}

/// What [`Tree::remove`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Removal {
    /// The item and this many bytes are gone from the totals.
    Removed(u64),
    /// The tree doesn't know the item (outside the scan, or a small file
    /// that was only counted): the totals may be off now.
    Unknown,
}

#[derive(Debug)]
pub struct Tree {
    root_path: PathBuf,
    dirs: Vec<Dir>,
}

impl Tree {
    /// A tree of just its root folder.
    pub(crate) fn new(root_path: PathBuf, mut root: Dir) -> Tree {
        root.parent = None;
        Tree {
            root_path,
            dirs: vec![root],
        }
    }

    pub fn root_path(&self) -> &Path {
        &self.root_path
    }

    pub const ROOT: DirId = 0;

    pub fn dir(&self, id: DirId) -> &Dir {
        &self.dirs[id as usize]
    }

    pub(crate) fn root_mut(&mut self) -> &mut Dir {
        &mut self.dirs[Self::ROOT as usize]
    }

    pub fn file(&self, dir: DirId, index: u32) -> &File {
        &self.dir(dir).files[index as usize]
    }

    /// Add `subtree` as a subfolder of `parent`, adding its totals to
    /// `parent` and every folder above it.
    pub(crate) fn attach(&mut self, parent: DirId, subtree: Subtree) -> DirId {
        let id = self.insert(parent, subtree);
        let child = &self.dirs[id as usize];
        let (bytes, files, unreadable, by_category) = (
            child.bytes,
            child.file_count,
            child.unreadable_count,
            child.by_category,
        );
        let mut at = Some(parent);
        while let Some(p) = at {
            let dir = &mut self.dirs[p as usize];
            dir.bytes += bytes;
            dir.file_count += files;
            dir.unreadable_count += unreadable;
            for (total, add) in dir.by_category.iter_mut().zip(by_category) {
                *total += add;
            }
            at = dir.parent;
        }
        id
    }

    /// Push `subtree` into the arena under `parent` (totals of `parent`
    /// untouched).
    fn insert(&mut self, parent: DirId, subtree: Subtree) -> DirId {
        let Subtree { mut dir, children } = subtree;
        let id = self.dirs.len() as DirId;
        dir.parent = Some(parent);
        dir.dirs = Vec::with_capacity(children.len());
        self.dirs.push(dir);
        self.dirs[parent as usize].dirs.push(id);
        for child in children {
            self.insert(id, child);
        }
        id
    }

    /// The folder at `path` (the root or below), if the scan has it.
    pub fn find(&self, path: &Path) -> Option<DirId> {
        let rel = path.strip_prefix(&self.root_path).ok()?;
        let mut at = Self::ROOT;
        for part in rel.components() {
            let name = part.as_os_str().to_str()?;
            at = *self
                .dir(at)
                .dirs
                .iter()
                .find(|&&d| !self.dir(d).removed && &*self.dir(d).name == name)?;
        }
        Some(at)
    }

    pub fn path_of(&self, id: DirId) -> PathBuf {
        let mut names = Vec::new();
        let mut at = id;
        while let Some(parent) = self.dir(at).parent {
            names.push(&*self.dir(at).name);
            at = parent;
        }
        let mut path = self.root_path.clone();
        path.extend(names.into_iter().rev());
        path
    }

    pub fn item_path(&self, item: Item) -> PathBuf {
        match item {
            Item::Dir(id) => self.path_of(id),
            Item::File { dir, index } => self.path_of(dir).join(&*self.file(dir, index).name),
        }
    }

    pub fn item_bytes(&self, item: Item) -> u64 {
        match item {
            Item::Dir(id) => self.dir(id).bytes,
            Item::File { dir, index } => self.file(dir, index).bytes,
        }
    }

    /// The item at `path`: a folder, or a kept file.
    pub fn find_item(&self, path: &Path) -> Option<Item> {
        if let Some(id) = self.find(path) {
            return Some(Item::Dir(id));
        }
        let dir = self.find(path.parent()?)?;
        let name = path.file_name()?.to_str()?;
        let index = self.dir(dir).files.iter().position(|f| &*f.name == name)?;
        Some(Item::File {
            dir,
            index: index as u32,
        })
    }

    /// Whether `ancestor` is `id` or one of the folders above it.
    pub fn is_within(&self, id: DirId, ancestor: DirId) -> bool {
        let mut at = Some(id);
        while let Some(d) = at {
            if d == ancestor {
                return true;
            }
            at = self.dir(d).parent;
        }
        false
    }

    /// Subfolders of `id` that are still there, largest first.
    pub fn subdirs_by_size(&self, id: DirId) -> Vec<DirId> {
        let mut dirs: Vec<DirId> = self
            .dir(id)
            .dirs
            .iter()
            .copied()
            .filter(|&d| !self.dir(d).removed)
            .collect();
        dirs.sort_by_key(|&d| Reverse(self.dir(d).bytes));
        dirs
    }

    /// Every folder below `id` (not `id` itself) that is still there,
    /// packages included.
    fn descendants(&self, id: DirId) -> impl Iterator<Item = DirId> + '_ {
        let mut stack: Vec<DirId> = self.dir(id).dirs.clone();
        std::iter::from_fn(move || loop {
            let next = stack.pop()?;
            let dir = self.dir(next);
            if dir.removed {
                continue;
            }
            stack.extend(dir.dirs.iter().copied());
            return Some(next);
        })
    }

    /// The `limit` largest files below `id`, largest first. Packages count
    /// as files (they are one item in Finder too); empty files and links
    /// don't count.
    pub fn largest_files(&self, id: DirId, limit: usize) -> Vec<Item> {
        if limit == 0 {
            return Vec::new();
        }
        let mut heap: BinaryHeap<Reverse<(u64, Item)>> = BinaryHeap::new();
        let mut offer = |bytes: u64, item: Item| {
            if bytes == 0 {
                return;
            }
            if heap.len() < limit {
                heap.push(Reverse((bytes, item)));
            } else if heap.peek().is_some_and(|Reverse((min, _))| bytes > *min) {
                heap.pop();
                heap.push(Reverse((bytes, item)));
            }
        };
        for dir_id in std::iter::once(id).chain(self.descendants(id)) {
            let dir = self.dir(dir_id);
            if dir.is_package() {
                if dir_id != id {
                    offer(dir.bytes, Item::Dir(dir_id));
                }
                continue;
            }
            for (index, file) in dir.files.iter().enumerate() {
                offer(
                    file.bytes,
                    Item::File {
                        dir: dir_id,
                        index: index as u32,
                    },
                );
            }
        }
        let mut out: Vec<(u64, Item)> = heap.into_iter().map(|Reverse(x)| x).collect();
        out.sort_by_key(|(bytes, _)| Reverse(*bytes));
        out.into_iter().map(|(_, item)| item).collect()
    }

    /// The `limit` largest folders below `id`, largest first. A folder that
    /// is mostly (≥ 80 %) one subfolder is left out in favour of that
    /// subfolder, so chains like `a/b/c/big` show up once.
    pub fn largest_folders(&self, id: DirId, limit: usize) -> Vec<DirId> {
        let mut folders: Vec<DirId> = self
            .descendants(id)
            .filter(|&d| {
                let dir = self.dir(d);
                if dir.is_package() || dir.bytes == 0 {
                    return false;
                }
                let largest_child = dir
                    .dirs
                    .iter()
                    .map(|&c| self.dir(c))
                    .filter(|c| !c.removed && !c.is_package())
                    .map(|c| c.bytes)
                    .max()
                    .unwrap_or(0);
                largest_child * 5 < dir.bytes * 4
            })
            .collect();
        folders.sort_by_key(|&d| Reverse(self.dir(d).bytes));
        folders.truncate(limit);
        folders
    }

    /// Take the item at `path` out of the totals (it went to the Trash).
    pub fn remove(&mut self, path: &Path) -> Removal {
        match self.find_item(path) {
            Some(Item::Dir(id)) if id != Self::ROOT => {
                let dir = self.dir(id);
                let (parent, bytes, files, unreadable, by_category) = (
                    dir.parent,
                    dir.bytes,
                    dir.file_count,
                    dir.unreadable_count,
                    dir.by_category,
                );
                self.subtract(parent, bytes, files, unreadable, |by| {
                    for (total, sub) in by.iter_mut().zip(by_category) {
                        *total = total.saturating_sub(sub);
                    }
                });
                if let Some(parent) = parent {
                    self.dirs[parent as usize].dirs.retain(|&d| d != id);
                }
                self.dirs[id as usize].removed = true;
                Removal::Removed(bytes)
            }
            Some(Item::File { dir, index }) => {
                let file = self.dirs[dir as usize].files.remove(index as usize);
                let category = file.category.index();
                self.subtract(Some(dir), file.bytes, 1, 0, |by| {
                    by[category] = by[category].saturating_sub(file.bytes);
                });
                Removal::Removed(file.bytes)
            }
            _ => Removal::Unknown,
        }
    }

    /// Subtract from `from` and every folder above it.
    fn subtract(
        &mut self,
        from: Option<DirId>,
        bytes: u64,
        files: u64,
        unreadable: u32,
        by_category: impl Fn(&mut [u64; Category::COUNT]),
    ) {
        let mut at = from;
        while let Some(d) = at {
            let dir = &mut self.dirs[d as usize];
            dir.bytes = dir.bytes.saturating_sub(bytes);
            dir.file_count = dir.file_count.saturating_sub(files);
            dir.unreadable_count = dir.unreadable_count.saturating_sub(unreadable);
            by_category(&mut dir.by_category);
            at = dir.parent;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str, bytes: u64, category: Category) -> File {
        File {
            name: name.into(),
            bytes,
            modified: 0,
            accessed: 0,
            category,
        }
    }

    /// A folder holding `files`, with its totals filled in.
    fn folder(name: &str, files: Vec<File>, children: Vec<Subtree>) -> Subtree {
        let mut dir = Dir {
            name: name.into(),
            ..Dir::default()
        };
        for f in &files {
            dir.add_file_totals(f.bytes, f.category);
        }
        for c in &children {
            dir.bytes += c.dir.bytes;
            dir.file_count += c.dir.file_count;
            for (t, a) in dir.by_category.iter_mut().zip(c.dir.by_category) {
                *t += a;
            }
        }
        dir.keep_files(files);
        Subtree { dir, children }
    }

    fn sample() -> Tree {
        let mut tree = Tree::new(
            PathBuf::from("/home"),
            folder(
                "home",
                vec![file("notes.txt", 10, Category::Document)],
                vec![],
            )
            .dir,
        );
        let movies = folder(
            "Movies",
            vec![
                file("a.mov", 500, Category::Video),
                file("b.mov", 300, Category::Video),
            ],
            vec![],
        );
        let code = folder(
            "Code",
            vec![],
            vec![folder(
                "app",
                vec![],
                vec![folder(
                    "node_modules",
                    vec![file("x.js", 400, Category::Developer)],
                    vec![],
                )],
            )],
        );
        tree.attach(Tree::ROOT, movies);
        tree.attach(Tree::ROOT, code);
        tree
    }

    #[test]
    fn totals_add_up_to_the_root() {
        let tree = sample();
        let root = tree.dir(Tree::ROOT);
        assert_eq!(root.bytes, 1210);
        assert_eq!(root.file_count, 4);
        assert_eq!(root.by_category[Category::Video.index()], 800);
        assert_eq!(root.main_category(), Category::Video);
    }

    #[test]
    fn finds_folders_and_files_by_path() {
        let tree = sample();
        let nm = tree.find(Path::new("/home/Code/app/node_modules")).unwrap();
        assert_eq!(
            tree.path_of(nm),
            PathBuf::from("/home/Code/app/node_modules")
        );
        assert_eq!(tree.find(Path::new("/home")), Some(Tree::ROOT));
        assert_eq!(tree.find(Path::new("/elsewhere")), None);
        let item = tree.find_item(Path::new("/home/Movies/b.mov")).unwrap();
        assert_eq!(tree.item_bytes(item), 300);
        assert_eq!(tree.item_path(item), PathBuf::from("/home/Movies/b.mov"));
        assert!(tree.is_within(nm, Tree::ROOT));
    }

    #[test]
    fn largest_files_across_folders() {
        let tree = sample();
        let names: Vec<_> = tree
            .largest_files(Tree::ROOT, 3)
            .into_iter()
            .map(|i| tree.item_path(i))
            .collect();
        assert_eq!(
            names,
            vec![
                PathBuf::from("/home/Movies/a.mov"),
                PathBuf::from("/home/Code/app/node_modules/x.js"),
                PathBuf::from("/home/Movies/b.mov"),
            ]
        );
    }

    #[test]
    fn largest_folders_skip_wrappers() {
        let tree = sample();
        let names: Vec<_> = tree
            .largest_folders(Tree::ROOT, 10)
            .into_iter()
            .map(|d| tree.dir(d).name.to_string())
            .collect();
        // Code and app are just wrappers around node_modules.
        assert_eq!(names, vec!["Movies", "node_modules"]);
    }

    #[test]
    fn removing_updates_every_total() {
        let mut tree = sample();
        assert_eq!(
            tree.remove(Path::new("/home/Code/app/node_modules")),
            Removal::Removed(400)
        );
        assert_eq!(tree.dir(Tree::ROOT).bytes, 810);
        assert_eq!(tree.find(Path::new("/home/Code/app/node_modules")), None);
        let code = tree.find(Path::new("/home/Code")).unwrap();
        assert_eq!(tree.dir(code).bytes, 0);
        assert_eq!(
            tree.remove(Path::new("/home/Movies/a.mov")),
            Removal::Removed(500)
        );
        assert_eq!(tree.dir(Tree::ROOT).bytes, 310);
        assert_eq!(
            tree.dir(Tree::ROOT).by_category[Category::Video.index()],
            300
        );
        assert_eq!(tree.remove(Path::new("/home/nothing")), Removal::Unknown);
        assert_eq!(tree.remove(Path::new("/home")), Removal::Unknown);
    }

    #[test]
    fn small_files_are_summed() {
        let files: Vec<File> = (0..30)
            .map(|i| file(&format!("f{i}"), 100 + i, Category::Other))
            .chain(std::iter::once(file("huge", KEEP_ABOVE, Category::Other)))
            .collect();
        let mut dir = Dir::default();
        dir.keep_files(files);
        assert_eq!(dir.files.len(), KEEP_PER_DIR);
        assert_eq!(&*dir.files[0].name, "huge");
        assert_eq!(dir.rest_count, 31 - KEEP_PER_DIR as u64);
        // The smallest ones went into the rest.
        assert_eq!(dir.rest_bytes, (100..107).sum::<u64>());
    }

    #[test]
    fn large_files_are_always_kept() {
        let files: Vec<File> = (0..40)
            .map(|i| file(&format!("f{i}"), KEEP_ABOVE + i, Category::Video))
            .collect();
        let mut dir = Dir::default();
        dir.keep_files(files);
        assert_eq!(dir.files.len(), 40);
        assert_eq!(dir.rest_count, 0);
    }
}
