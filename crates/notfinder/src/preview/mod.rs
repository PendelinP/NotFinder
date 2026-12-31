//! Previews of files and folders (docs/specs/32-preview-and-inspector.md):
//! choosing the preview type, building content off the main thread, and
//! drawing it. The inspector (`crate::inspector`) hosts the preview pane;
//! the Gallery view (`listing/gallery_view.rs`) and Get Info
//! (`dialogs/get_info.rs`) reuse pieces.
//!
//! Files:
//! * `choose.rs` — which preview a path gets (pure rules)
//! * `content.rs` — the built content and the background builder
//! * `pane.rs` — debounce, cache, loading state, view dispatch
//! * `text.rs`, `markdown.rs`, `table.rs`, `listings.rs`, `image.rs`,
//!   `media.rs`, `pdf.rs` — one preview type each
//! * `info.rs` — the Information section (shared data with Get Info),
//!   `info_rows.rs` — how its rows look, `file_tags.rs` — an item's tags
//! * `remote.rs` — server / phone items (download, then preview)
//! * `quicklook.rs` — the system Quick Look panel
//! * `actions.rs` — keyboard commands (Space, ⇧⌘P, ⌥↑/↓, ⌘=/−/0, ⌘I)
//! * `cache.rs` — the LRU used by the preview and PDF page caches

pub mod actions;
pub mod cache;
pub mod choose;
pub mod content;
pub mod file_tags;
pub mod image;
pub mod info;
pub mod info_rows;
pub mod listings;
pub mod markdown;
pub mod media;
pub mod pane;
pub mod pdf;
pub mod quicklook;
pub mod remote;
pub mod table;
pub mod text;

use gpui::App;

/// Load the syntax highlighting data in the background before the first
/// text preview needs it.
pub fn warm_up(cx: &mut App) {
    cx.background_executor()
        .spawn(async { text::warm_up() })
        .detach();
}
