//! Disk usage (docs/specs/40-extended-features.md F28): what takes up the
//! space below a folder, for the treemap view and its list of the largest
//! files.
//!
//! macOS keeps no folder totals (APFS doesn't, Spotlight skips much of
//! `~/Library` and knows no folder sizes), so a [`Scan`] walks the folder
//! itself, fast and in parallel, and keeps the result in memory as a
//! [`Tree`]. Nothing is written to disk.
//!
//! * `bulk.rs`: reading a folder with `getattrlistbulk`.
//! * `scan.rs`: the parallel walk ([`Scan`]).
//! * `tree.rs`: the result ([`Tree`]), lookups, largest items, removals.
//! * `category.rs`: what kind of data a file is (the map's colours).
//! * `treemap.rs`: the squarified layout; `tiles.rs`: the map's tiles.

pub mod bulk;
pub mod category;
pub mod scan;
pub mod tiles;
pub mod tree;
pub mod treemap;

pub use category::Category;
pub use scan::{Phase, Progress, Scan};
pub use tiles::{Tile, TileKind};
pub use tree::{Dir, DirId, File, Item, Removal, Tree};
pub use treemap::{squarify, Rect};
