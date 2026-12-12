//! Which tiles the disk usage map shows for a folder (F28 "The map"): its
//! subfolders and files as a squarified treemap, and inside every folder
//! tile big enough for it a header band and that folder's own contents,
//! down to [`MAX_DEPTH`] levels.
//!
//! Small files a folder doesn't keep become one "N smaller files" tile;
//! past [`MAX_ITEMS`] items per folder the rest become one "N more items"
//! tile; a volume's root gets a "System and other" tile for the space the
//! scan can't see (other volumes of the container, snapshots, unreadable
//! folders).

use std::cmp::Reverse;

use super::category::Category;
use super::tree::{DirId, Item, Tree};
use super::treemap::{squarify, Rect};

/// Levels of nesting drawn below the shown folder.
pub const MAX_DEPTH: u8 = 2;
/// Items laid out per folder; the rest share one tile.
pub const MAX_ITEMS: usize = 300;
/// Tiles drawn at most.
pub const MAX_TILES: usize = 5000;
/// Height of a folder tile's header band.
pub const HEADER: f32 = 16.0;
/// Space between a folder tile's edge and its contents.
pub const PADDING: f32 = 2.0;
/// A folder tile shows its contents when it is at least this big.
pub const MIN_FRAME_W: f32 = 64.0;
pub const MIN_FRAME_H: f32 = 44.0;

/// What a tile stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TileKind {
    Item(Item),
    /// The files of `dir` that aren't kept one by one.
    Smaller {
        dir: DirId,
        count: u64,
    },
    /// Items of `dir` beyond [`MAX_ITEMS`].
    More {
        dir: DirId,
        count: u64,
    },
    /// Space on the volume outside the scan.
    System,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tile {
    pub rect: Rect,
    pub kind: TileKind,
    pub bytes: u64,
    pub category: Category,
    /// 0 for the shown folder's own items.
    pub depth: u8,
    /// A folder tile drawn with a header and its contents inside.
    pub framed: bool,
}

impl Tile {
    pub fn item(&self) -> Option<Item> {
        match self.kind {
            TileKind::Item(item) => Some(item),
            _ => None,
        }
    }
}

/// The tiles for folder `dir` of `tree` in `area`, parents before their
/// children. `system` is the space outside the scan to show next to it.
pub fn layout(tree: &Tree, dir: DirId, area: Rect, system: u64) -> Vec<Tile> {
    let mut out = Vec::new();
    place(tree, dir, area, 0, system, &mut out);
    out
}

fn place(tree: &Tree, dir: DirId, area: Rect, depth: u8, system: u64, out: &mut Vec<Tile>) {
    let mut items = contents(tree, dir);
    if system > 0 {
        items.push((system, TileKind::System, Category::Other));
        items.sort_by_key(|(bytes, _, _)| Reverse(*bytes));
    }
    let sizes: Vec<u64> = items.iter().map(|(b, _, _)| *b).collect();
    let rects = squarify(&sizes, area);
    let first = out.len();
    for ((bytes, kind, category), rect) in items.iter().zip(&rects) {
        if out.len() >= MAX_TILES {
            return;
        }
        if rect.w < 1.0 || rect.h < 1.0 {
            continue;
        }
        let frameable = match kind {
            TileKind::Item(Item::Dir(id)) => !tree.dir(*id).is_package(),
            _ => false,
        };
        let framed =
            frameable && depth < MAX_DEPTH && rect.w >= MIN_FRAME_W && rect.h >= MIN_FRAME_H;
        out.push(Tile {
            rect: *rect,
            kind: *kind,
            bytes: *bytes,
            category: *category,
            depth,
            framed,
        });
    }
    let placed: Vec<(usize, Tile)> = out[first..]
        .iter()
        .enumerate()
        .filter(|(_, t)| t.framed)
        .map(|(i, t)| (i, *t))
        .collect();
    for (_, tile) in placed {
        if let TileKind::Item(Item::Dir(child)) = tile.kind {
            let inner = tile.rect.inset(PADDING, HEADER, PADDING, PADDING);
            place(tree, child, inner, depth + 1, 0, out);
        }
    }
}

/// A folder's items, largest first: subfolders and packages, kept files,
/// the smaller files, and past [`MAX_ITEMS`] one tile for the rest.
pub fn contents(tree: &Tree, dir: DirId) -> Vec<(u64, TileKind, Category)> {
    let d = tree.dir(dir);
    let mut items: Vec<(u64, TileKind, Category)> = Vec::new();
    for &child in &d.dirs {
        let c = tree.dir(child);
        if !c.removed && c.bytes > 0 {
            items.push((c.bytes, TileKind::Item(Item::Dir(child)), c.main_category()));
        }
    }
    for (index, file) in d.files.iter().enumerate() {
        if file.bytes > 0 {
            let item = Item::File {
                dir,
                index: index as u32,
            };
            items.push((file.bytes, TileKind::Item(item), file.category));
        }
    }
    if d.rest_bytes > 0 && !d.is_package() {
        let kind = TileKind::Smaller {
            dir,
            count: d.rest_count,
        };
        items.push((d.rest_bytes, kind, Category::Other));
    }
    items.sort_by_key(|(bytes, _, _)| Reverse(*bytes));
    if items.len() > MAX_ITEMS {
        let tail = items.split_off(MAX_ITEMS - 1);
        let bytes = tail.iter().map(|(b, _, _)| b).sum();
        let count = tail.len() as u64;
        items.push((bytes, TileKind::More { dir, count }, Category::Other));
    }
    items
}

/// The deepest tile at `(x, y)` (tiles come parents first).
pub fn hit(tiles: &[Tile], x: f32, y: f32) -> Option<usize> {
    tiles.iter().rposition(|t| t.rect.contains(x, y))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::disk_usage::tree::{Dir, File, Subtree};
    use std::path::PathBuf;

    fn folder(name: &str, files: &[(&str, u64)], children: Vec<Subtree>) -> Subtree {
        let mut dir = Dir {
            name: name.into(),
            ..Dir::default()
        };
        let files: Vec<File> = files
            .iter()
            .map(|(n, b)| File {
                name: (*n).into(),
                bytes: *b,
                modified: 0,
                accessed: 0,
                category: Category::Other,
            })
            .collect();
        for f in &files {
            dir.add_file_totals(f.bytes, f.category);
        }
        for c in &children {
            dir.bytes += c.dir.bytes;
            dir.file_count += c.dir.file_count;
        }
        dir.keep_files(files);
        Subtree { dir, children }
    }

    fn tree() -> Tree {
        let mut tree = Tree::new(PathBuf::from("/r"), folder("r", &[("a", 100)], vec![]).dir);
        tree.attach(
            Tree::ROOT,
            folder(
                "big",
                &[("x", 500), ("y", 300)],
                vec![folder("deep", &[("z", 200)], vec![])],
            ),
        );
        tree
    }

    #[test]
    fn folders_frame_their_contents() {
        let tree = tree();
        let tiles = layout(&tree, Tree::ROOT, Rect::new(0.0, 0.0, 600.0, 400.0), 0);
        let big = tiles
            .iter()
            .find(|t| t.kind == TileKind::Item(Item::Dir(1)))
            .unwrap();
        assert!(big.framed);
        assert_eq!(big.bytes, 1000);
        // x, y and deep are drawn inside big, below its header.
        let inside: Vec<_> = tiles.iter().filter(|t| t.depth == 1).collect();
        assert_eq!(inside.len(), 3);
        for t in &inside {
            assert!(t.rect.y >= big.rect.y + HEADER - 0.01);
            assert!(t.rect.x >= big.rect.x);
        }
        // deep is framed too (depth 1 < MAX_DEPTH) and holds z.
        assert!(tiles.iter().any(|t| t.depth == 2));
        // The deepest tile wins a hit.
        let z = tiles.iter().position(|t| t.depth == 2).unwrap();
        let r = tiles[z].rect;
        assert_eq!(hit(&tiles, r.x + 1.0, r.y + 1.0), Some(z));
    }

    #[test]
    fn small_areas_dont_frame() {
        let tree = tree();
        let tiles = layout(&tree, Tree::ROOT, Rect::new(0.0, 0.0, 60.0, 40.0), 0);
        assert!(tiles.iter().all(|t| !t.framed && t.depth == 0));
    }

    #[test]
    fn system_space_gets_its_own_tile() {
        let tree = tree();
        let tiles = layout(&tree, Tree::ROOT, Rect::new(0.0, 0.0, 300.0, 200.0), 5000);
        assert_eq!(tiles[0].kind, TileKind::System);
        assert_eq!(tiles[0].bytes, 5000);
    }

    #[test]
    fn long_folders_are_cut_off() {
        let files: Vec<(String, u64)> = (0..400).map(|i| (format!("f{i}"), 1000 + i)).collect();
        let refs: Vec<(&str, u64)> = files.iter().map(|(n, b)| (n.as_str(), *b)).collect();
        // Every file is above the keep threshold so all 400 are kept.
        let refs: Vec<(&str, u64)> = refs
            .into_iter()
            .map(|(n, b)| (n, b + crate::disk_usage::tree::KEEP_ABOVE))
            .collect();
        let tree = Tree::new(PathBuf::from("/r"), folder("r", &refs, vec![]).dir);
        let items = contents(&tree, Tree::ROOT);
        assert_eq!(items.len(), MAX_ITEMS);
        assert!(matches!(
            items.last().unwrap().1,
            TileKind::More { count: 101, .. }
        ));
    }
}
