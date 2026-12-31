//! The folder picker's tree (spec 40 F31): its root, which folders are
//! expanded, what the listed folders hold, what is selected, and the rows
//! that makes. Moves follow the Explorer tree of the sidebar (F01). No disk
//! access here: `mod.rs` reads folders in the background and hands their
//! lists in.
//!
//! Two kinds of reads: an expanded folder needs its full list; every other
//! folder row only needs to know whether it holds anything, for its
//! triangle (one level ahead, as in F01).

use std::collections::{HashMap, HashSet};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use super::folders::Item;
use super::Pick;

/// One row of the tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    /// The folder or file; for a note, the folder it stands under.
    pub path: PathBuf,
    pub depth: usize,
    pub kind: RowKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RowKind {
    Folder {
        name: String,
        /// Shown expanded (its rows follow).
        expanded: bool,
        /// Whether it lists anything; `None` until known (no triangle yet).
        has_items: Option<bool>,
    },
    File {
        name: String,
    },
    /// A line of text below an expanded folder.
    Note(Note),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Note {
    /// Its list is still being read.
    Reading,
    /// The root lists nothing.
    Empty,
}

impl Row {
    pub fn is_note(&self) -> bool {
        matches!(self.kind, RowKind::Note(_))
    }
}

/// The folder the tree starts at to show `target`: home for anything in
/// it, the volume for anything on another volume, else the disk root.
pub fn root_for(target: &Path, home: &Path) -> PathBuf {
    if target.starts_with(home) {
        return home.to_path_buf();
    }
    let mut parts = target.components();
    if let (Some(Component::RootDir), Some(Component::Normal(volumes)), Some(name)) =
        (parts.next(), parts.next(), parts.next())
    {
        if volumes == "Volumes" {
            if let Component::Normal(name) = name {
                return Path::new("/Volumes").join(name);
            }
        }
    }
    PathBuf::from("/")
}

pub struct Tree {
    pub root: PathBuf,
    pub selected: Option<PathBuf>,
    expanded: HashSet<PathBuf>,
    /// Full lists of folders; `None` while reading.
    lists: HashMap<PathBuf, Option<Arc<Vec<Item>>>>,
    /// Whether a folder holds anything; `None` while reading.
    peeks: HashMap<PathBuf, Option<bool>>,
}

impl Tree {
    pub fn new(root: PathBuf) -> Self {
        Tree {
            root,
            selected: None,
            expanded: HashSet::new(),
            lists: HashMap::new(),
            peeks: HashMap::new(),
        }
    }

    /// Show `target` in context: root the tree for it, expand the root and
    /// the folders down to it (and `target` itself with `open`), select it.
    pub fn reveal(&mut self, target: PathBuf, open: bool, home: &Path) {
        self.root = root_for(&target, home);
        self.expanded.insert(self.root.clone());
        let mut dir = target.parent();
        while let Some(d) = dir.filter(|d| d.starts_with(&self.root)) {
            self.expanded.insert(d.to_path_buf());
            dir = d.parent();
        }
        if open {
            self.expanded.insert(target.clone());
        }
        self.selected = Some(target);
    }

    /// Once the folders down to the selection are read: if it isn't listed
    /// (gone, hidden, a package), select the nearest folder that is.
    pub fn settle(&mut self) {
        let Some(selected) = self.selected.clone() else {
            return;
        };
        let Ok(rest) = selected.strip_prefix(&self.root) else {
            return;
        };
        let mut dir = self.root.clone();
        for part in rest.components() {
            let Some(list) = self.list(&dir) else {
                return;
            };
            let name = part.as_os_str().to_string_lossy();
            if !list.iter().any(|item| item.name == name) {
                self.selected = Some(dir);
                return;
            }
            dir.push(part);
        }
    }

    /// Start the tree one folder higher, the old root expanded in it.
    pub fn up(&mut self) -> bool {
        let Some(parent) = self.root.parent().map(Path::to_path_buf) else {
            return false;
        };
        self.expanded.insert(self.root.clone());
        self.expanded.insert(parent.clone());
        self.root = parent;
        true
    }

    pub fn list(&self, dir: &Path) -> Option<&Arc<Vec<Item>>> {
        self.lists.get(dir)?.as_ref()
    }

    pub fn has_items(&self, dir: &Path) -> Option<bool> {
        match self.lists.get(dir) {
            Some(Some(list)) => Some(!list.is_empty()),
            _ => self.peeks.get(dir).copied().flatten(),
        }
    }

    /// Expanded, and not known to be empty.
    pub fn shows_expanded(&self, dir: &Path) -> bool {
        self.expanded.contains(dir) && self.has_items(dir) != Some(false)
    }

    pub fn expand(&mut self, dir: &Path) {
        if self.has_items(dir) != Some(false) {
            self.expanded.insert(dir.to_path_buf());
        }
    }

    /// Collapse `dir`; a selection inside it moves to it.
    pub fn collapse(&mut self, dir: &Path) {
        self.expanded.remove(dir);
        if self
            .selected
            .as_ref()
            .is_some_and(|s| s != dir && s.starts_with(dir))
        {
            self.selected = Some(dir.to_path_buf());
        }
    }

    pub fn toggle(&mut self, dir: &Path) {
        if self.shows_expanded(dir) {
            self.collapse(dir);
        } else {
            self.expand(dir);
        }
    }

    /// What to read next: the full lists of expanded folders, and whether
    /// the other folder rows hold anything. Marks them as being read.
    pub fn take_wanted(&mut self) -> (Vec<PathBuf>, Vec<PathBuf>) {
        let lists: Vec<PathBuf> = self
            .expanded
            .iter()
            .filter(|dir| dir.starts_with(&self.root) && !self.lists.contains_key(*dir))
            .cloned()
            .collect();
        let peeks: Vec<PathBuf> = self
            .rows()
            .into_iter()
            .filter(|row| matches!(row.kind, RowKind::Folder { .. }))
            .map(|row| row.path)
            .filter(|dir| {
                !self.expanded.contains(dir)
                    && !self.lists.contains_key(dir)
                    && !self.peeks.contains_key(dir)
            })
            .collect();
        for dir in &lists {
            self.lists.insert(dir.clone(), None);
        }
        for dir in &peeks {
            self.peeks.insert(dir.clone(), None);
        }
        (lists, peeks)
    }

    pub fn set_list(&mut self, dir: PathBuf, items: Vec<Item>) {
        self.lists.insert(dir, Some(Arc::new(items)));
    }

    pub fn set_peek(&mut self, dir: PathBuf, has_items: bool) {
        self.peeks.insert(dir, Some(has_items));
    }

    /// The rows from the root down through the expanded folders.
    pub fn rows(&self) -> Vec<Row> {
        let mut out = Vec::new();
        let name = self
            .root
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "/".into());
        self.push_folder(self.root.clone(), name, 0, &mut out);
        out
    }

    fn push_folder(&self, path: PathBuf, name: String, depth: usize, out: &mut Vec<Row>) {
        let has_items = self.has_items(&path);
        let expanded = self.expanded.contains(&path);
        out.push(Row {
            path: path.clone(),
            depth,
            kind: RowKind::Folder {
                name,
                expanded: expanded && has_items != Some(false),
                has_items,
            },
        });
        if !expanded {
            return;
        }
        let note = |note| Row {
            path: path.clone(),
            depth: depth + 1,
            kind: RowKind::Note(note),
        };
        match self.list(&path) {
            None => out.push(note(Note::Reading)),
            Some(list) if list.is_empty() => {
                if depth == 0 {
                    out.push(note(Note::Empty));
                }
            }
            Some(list) => {
                for item in list.iter() {
                    let child = path.join(&item.name);
                    if item.is_dir {
                        self.push_folder(child, item.name.clone(), depth + 1, out);
                    } else {
                        out.push(Row {
                            path: child,
                            depth: depth + 1,
                            kind: RowKind::File {
                                name: item.name.clone(),
                            },
                        });
                    }
                }
            }
        }
    }

    /// Where the selection is among `rows`.
    pub fn selected_index(&self, rows: &[Row]) -> Option<usize> {
        let selected = self.selected.as_ref()?;
        rows.iter()
            .position(|row| !row.is_note() && &row.path == selected)
    }

    /// ↑ / ↓: the previous or next row (the last or first with none).
    pub fn step(&mut self, by: isize) {
        let rows: Vec<Row> = self.rows().into_iter().filter(|r| !r.is_note()).collect();
        let Some(last) = rows.len().checked_sub(1) else {
            return;
        };
        let ix = match self.selected_index(&rows) {
            None if by > 0 => 0,
            None => last,
            Some(ix) => ix.saturating_add_signed(by).min(last),
        };
        self.selected = Some(rows[ix].path.clone());
    }

    /// →: expand the selected folder, or go to its first row if it is.
    pub fn right(&mut self) {
        let rows = self.rows();
        let Some(ix) = self.selected_index(&rows) else {
            return;
        };
        let row = &rows[ix];
        if !matches!(row.kind, RowKind::Folder { .. }) {
            return;
        }
        if !self.shows_expanded(&row.path) {
            self.expand(&row.path);
        } else if let Some(next) = rows
            .get(ix + 1)
            .filter(|next| !next.is_note() && next.depth > row.depth)
        {
            self.selected = Some(next.path.clone());
        }
    }

    /// ←: collapse the selected folder, or go to the folder it is in.
    /// False at the root (nothing left to do in the tree: go up).
    pub fn left(&mut self) -> bool {
        let Some(selected) = self.selected.clone() else {
            return false;
        };
        if self.shows_expanded(&selected) {
            self.collapse(&selected);
        } else if selected != self.root {
            self.selected = selected.parent().map(Path::to_path_buf);
        } else {
            return false;
        }
        true
    }

    /// Whether `path` is listed as a file.
    pub fn is_file(&self, path: &Path) -> bool {
        let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else {
            return false;
        };
        let name = name.to_string_lossy();
        self.list(dir)
            .is_some_and(|list| list.iter().any(|i| !i.is_dir && i.name == name))
    }

    /// What Choose would pick: in folder mode the selected folder (the
    /// root with none), in file mode the selected file.
    pub fn choice(&self, pick: Pick) -> Option<PathBuf> {
        match pick {
            Pick::Folder => Some(self.selected.clone().unwrap_or_else(|| self.root.clone())),
            Pick::File(_) => self.selected.clone().filter(|path| self.is_file(path)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> Item {
        Item {
            name: name.into(),
            is_dir: true,
        }
    }

    fn file(name: &str) -> Item {
        Item {
            name: name.into(),
            is_dir: false,
        }
    }

    fn p(path: &str) -> PathBuf {
        PathBuf::from(path)
    }

    const HOME: &str = "/Users/me";

    /// Answer every read the tree asks for from `disk` (missing = empty).
    fn read_all(tree: &mut Tree, disk: &[(&str, Vec<Item>)]) {
        let lookup = |dir: &Path| {
            disk.iter()
                .find(|(d, _)| Path::new(d) == dir)
                .map(|(_, items)| items.clone())
                .unwrap_or_default()
        };
        loop {
            let (lists, peeks) = tree.take_wanted();
            if lists.is_empty() && peeks.is_empty() {
                break;
            }
            for dir in lists {
                let items = lookup(&dir);
                tree.set_list(dir, items);
            }
            for dir in peeks {
                let has = !lookup(&dir).is_empty();
                tree.set_peek(dir, has);
            }
        }
        tree.settle();
    }

    fn disk() -> Vec<(&'static str, Vec<Item>)> {
        vec![
            (
                HOME,
                vec![folder("Desktop"), folder("Documents"), folder("Pictures")],
            ),
            (
                "/Users/me/Documents",
                vec![folder("Invoices"), folder("Taxes")],
            ),
            (
                "/Users/me/Documents/Invoices",
                vec![folder("2025"), folder("2026")],
            ),
            ("/Users/me/Documents/Taxes", vec![folder("2024")]),
            (
                "/Users/me/Pictures",
                vec![folder("Wallpapers"), file("a.png")],
            ),
            ("/", vec![folder("Users"), folder("Volumes")]),
            ("/Users", vec![folder("me")]),
        ]
    }

    fn shown(tree: &Tree) -> Vec<String> {
        tree.rows()
            .iter()
            .map(|row| {
                let pad = "  ".repeat(row.depth);
                let text = match &row.kind {
                    RowKind::Folder {
                        name,
                        expanded,
                        has_items,
                    } => {
                        let mark = match (has_items, expanded) {
                            (Some(true), true) => "▾ ",
                            (Some(true), false) => "▸ ",
                            _ => "  ",
                        };
                        format!("{mark}{name}")
                    }
                    RowKind::File { name } => format!("  {name}"),
                    RowKind::Note(note) => format!("({note:?})"),
                };
                let sel = if tree.selected.as_ref() == Some(&row.path) && !row.is_note() {
                    " *"
                } else {
                    ""
                };
                format!("{pad}{text}{sel}")
            })
            .collect()
    }

    #[test]
    fn roots_at_home_the_volume_or_the_disk() {
        let home = p(HOME);
        assert_eq!(root_for(&p("/Users/me/Documents"), &home), home);
        assert_eq!(root_for(&home, &home), home);
        assert_eq!(
            root_for(&p("/Volumes/Backup/Photos"), &home),
            p("/Volumes/Backup")
        );
        assert_eq!(root_for(&p("/Volumes"), &home), p("/"));
        assert_eq!(root_for(&p("/Applications"), &home), p("/"));
        assert_eq!(root_for(&p("/Users/meier"), &home), p("/"));
    }

    #[test]
    fn reveal_expands_down_to_the_folder_and_selects_it() {
        let mut tree = Tree::new(p("/"));
        tree.reveal(
            p("/Users/me/Documents/Invoices/2026"),
            false,
            Path::new(HOME),
        );
        read_all(&mut tree, &disk());
        assert_eq!(
            shown(&tree),
            [
                "▾ me",
                "    Desktop",
                "  ▾ Documents",
                "    ▾ Invoices",
                "        2025",
                "        2026 *",
                "    ▸ Taxes",
                "  ▸ Pictures",
            ]
        );
    }

    #[test]
    fn rows_show_triangles_only_for_folders_with_items() {
        let mut tree = Tree::new(p(HOME));
        tree.reveal(p(HOME), false, Path::new(HOME));
        read_all(&mut tree, &disk());
        assert_eq!(
            shown(&tree),
            ["▾ me *", "    Desktop", "  ▸ Documents", "  ▸ Pictures"]
        );
    }

    #[test]
    fn a_missing_folder_selects_the_nearest_listed_one() {
        let mut tree = Tree::new(p(HOME));
        tree.reveal(p("/Users/me/Documents/Gone/Deeper"), false, Path::new(HOME));
        read_all(&mut tree, &disk());
        assert_eq!(tree.selected, Some(p("/Users/me/Documents")));
    }

    #[test]
    fn a_folder_being_read_shows_a_note_and_an_empty_root_says_so() {
        let mut tree = Tree::new(p(HOME));
        tree.reveal(p(HOME), false, Path::new(HOME));
        assert_eq!(shown(&tree), ["  me *", "  (Reading)"]);
        read_all(&mut tree, &[]);
        assert_eq!(shown(&tree), ["  me *", "  (Empty)"]);
    }

    #[test]
    fn collapsing_moves_a_selection_inside_to_the_folder() {
        let mut tree = Tree::new(p(HOME));
        tree.reveal(
            p("/Users/me/Documents/Invoices/2026"),
            false,
            Path::new(HOME),
        );
        read_all(&mut tree, &disk());
        tree.toggle(&p("/Users/me/Documents"));
        assert_eq!(tree.selected, Some(p("/Users/me/Documents")));
        assert_eq!(
            shown(&tree),
            ["▾ me", "    Desktop", "  ▸ Documents *", "  ▸ Pictures"]
        );
        tree.toggle(&p("/Users/me/Documents"));
        assert_eq!(shown(&tree).len(), 8, "Invoices stays expanded inside");
    }

    #[test]
    fn arrows_move_expand_and_collapse() {
        let mut tree = Tree::new(p(HOME));
        tree.reveal(p(HOME), false, Path::new(HOME));
        read_all(&mut tree, &disk());
        tree.step(1);
        tree.step(1);
        assert_eq!(tree.selected, Some(p("/Users/me/Documents")));
        tree.right();
        read_all(&mut tree, &disk());
        assert!(tree.shows_expanded(&p("/Users/me/Documents")));
        tree.right();
        assert_eq!(tree.selected, Some(p("/Users/me/Documents/Invoices")));
        assert!(tree.left(), "goes to the enclosing folder");
        assert_eq!(tree.selected, Some(p("/Users/me/Documents")));
        assert!(tree.left(), "collapses it");
        assert!(!tree.shows_expanded(&p("/Users/me/Documents")));
        tree.step(-5);
        assert_eq!(tree.selected, Some(p(HOME)));
        assert!(tree.left(), "collapses the root");
        assert!(!tree.left(), "then nothing is left but going up");
        tree.step(1);
        assert_eq!(tree.selected, Some(p(HOME)), "the root is the only row");
    }

    #[test]
    fn a_folder_known_empty_does_not_expand() {
        let mut tree = Tree::new(p(HOME));
        tree.reveal(p("/Users/me/Desktop"), false, Path::new(HOME));
        read_all(&mut tree, &disk());
        tree.right();
        assert!(!tree.shows_expanded(&p("/Users/me/Desktop")));
    }

    #[test]
    fn up_starts_higher_with_the_old_root_expanded() {
        let mut tree = Tree::new(p(HOME));
        tree.reveal(p("/Users/me/Documents"), false, Path::new(HOME));
        read_all(&mut tree, &disk());
        assert!(tree.up());
        assert!(tree.up());
        read_all(&mut tree, &disk());
        assert_eq!(tree.root, p("/"));
        assert_eq!(tree.selected, Some(p("/Users/me/Documents")));
        assert_eq!(
            shown(&tree)[..4],
            ["▾ /", "  ▾ Users", "    ▾ me", "        Desktop"]
        );
        assert!(!tree.up(), "nothing above /");
    }

    #[test]
    fn choice_follows_the_mode() {
        let mut tree = Tree::new(p(HOME));
        tree.reveal(p("/Users/me/Pictures"), true, Path::new(HOME));
        read_all(&mut tree, &disk());
        assert_eq!(tree.choice(Pick::Folder), Some(p("/Users/me/Pictures")));
        assert_eq!(tree.choice(Pick::File(&["png"])), None);
        tree.selected = Some(p("/Users/me/Pictures/a.png"));
        assert_eq!(
            tree.choice(Pick::File(&["png"])),
            Some(p("/Users/me/Pictures/a.png"))
        );
        tree.selected = None;
        assert_eq!(tree.choice(Pick::Folder), Some(p(HOME)));
    }

    #[test]
    fn peeks_only_folders_not_expanded() {
        let mut tree = Tree::new(p(HOME));
        tree.reveal(p(HOME), false, Path::new(HOME));
        let (lists, peeks) = tree.take_wanted();
        assert_eq!(lists, [p(HOME)]);
        assert!(peeks.is_empty(), "the root is expanded: its list, no peek");
        tree.set_list(p(HOME), vec![folder("Desktop"), folder("Documents")]);
        let (lists, mut peeks) = tree.take_wanted();
        peeks.sort();
        assert!(lists.is_empty());
        assert_eq!(peeks, [p("/Users/me/Desktop"), p("/Users/me/Documents")]);
        assert_eq!(tree.take_wanted(), (vec![], vec![]), "asked once");
    }
}
