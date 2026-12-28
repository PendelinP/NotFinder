//! Real macOS file icons, rendered off the main thread and cached
//! (spec 12 "Icons and badges").
//!
//! Icons are keyed by [`nf_core::icon_key::IconKey`]: one image per file
//! extension, one for plain folders, and per path for items with their own
//! icon (apps, special folders, custom icons). Until an icon is ready the
//! generic folder or document icon is shown; those two are rendered at
//! startup so the first frame never shows a gap.

mod large;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use gpui::{App, Global, RenderImage};
use image::{Frame, RgbaImage};
use nf_core::icon_key::{icon_key, IconKey};
use nf_core::Entry;
use smallvec::SmallVec;

/// Icons are rendered at 2× their point size for Retina displays.
const SCALE: u32 = 2;
/// List and sidebar icon size in points.
pub const SMALL: u32 = 16;
/// The sizes in points Icon view's icons are rendered at. Those between are
/// drawn from the next larger one, so that the slider doesn't render every
/// icon for each of its steps. 52 is the default size: always exact.
const GRID_SIZES: [u32; 5] = [32, 52, 72, 96, 128];

enum Slot {
    Loading,
    Ready(Arc<RenderImage>),
    Failed,
}

type SlotKey = (IconKey, u32);

pub struct IconCache {
    /// The 16 pt icons, kept for good.
    slots: HashMap<SlotKey, Slot>,
    large: large::LargeIcons<SlotKey, Slot>,
    home: PathBuf,
}

impl IconCache {
    fn slot(&mut self, key: &SlotKey) -> Option<&Slot> {
        match key.1 {
            SMALL => self.slots.get(key),
            _ => self.large.get(key, Instant::now()),
        }
    }

    /// Returns the icons that made room for it.
    fn insert(&mut self, key: SlotKey, slot: Slot) -> Vec<Slot> {
        if key.1 == SMALL {
            return self.slots.insert(key, slot).into_iter().collect();
        }
        let bytes = match &slot {
            Slot::Ready(image) => image.as_bytes(0).map_or(0, <[u8]>::len),
            Slot::Loading | Slot::Failed => 0,
        };
        self.large.insert(key, slot, bytes, Instant::now())
    }

    fn ready(&mut self, key: &IconKey, points: u32) -> Option<Arc<RenderImage>> {
        match self.slot(&(key.clone(), points)) {
            Some(Slot::Ready(image)) => Some(image.clone()),
            _ => None,
        }
    }

    /// The best image of `key` to show at `points` while that size renders:
    /// the next larger one, or else the largest.
    fn stand_in(&mut self, key: &IconKey, points: u32) -> Option<Arc<RenderImage>> {
        let larger = GRID_SIZES.into_iter().filter(|&s| s > points);
        let smaller = GRID_SIZES.into_iter().rev().filter(|&s| s < points);
        larger
            .chain(smaller)
            .chain([SMALL])
            .find_map(|size| self.ready(key, size))
    }
}

impl Global for IconCache {}

pub fn init(cx: &mut App) {
    let mut cache = IconCache {
        slots: HashMap::new(),
        large: large::LargeIcons::new(large::BUDGET),
        home: nf_core::places::home_dir(),
    };
    // A plain system folder and a missing file give the generic icons.
    for (key, path) in [
        (IconKey::Folder, Path::new("/usr")),
        (IconKey::Document, Path::new("/.notfinder-generic-document")),
    ] {
        let pack = crate::theme::icon_pack::current(cx);
        let slot = pack_or_render(pack, &key, &cache.home, path, SMALL)
            .map(Slot::Ready)
            .unwrap_or(Slot::Failed);
        cache.slots.insert((key, SMALL), slot);
    }
    cx.set_global(cache);
}

/// Drop every cached icon and render them again (the icon pack changed).
pub fn clear_cache(cx: &mut App) {
    init(cx);
    cx.refresh_windows();
}

/// The icon pack's image for `key` if it has one, else the macOS icon.
fn pack_or_render(
    pack: Option<PathBuf>,
    key: &IconKey,
    home: &Path,
    path: &Path,
    points: u32,
) -> Option<Arc<RenderImage>> {
    use crate::theme::icon_pack;
    pack.and_then(|dir| icon_pack::image_for(&dir, key, home))
        .and_then(|file| icon_pack::load(&file, points * SCALE))
        .or_else(|| render(path, points))
}

fn to_render_image(pixels: nf_macos::IconPixels) -> Option<Arc<RenderImage>> {
    let mut bgra = pixels.rgba;
    for px in bgra.as_chunks_mut::<4>().0 {
        px.swap(0, 2);
    }
    let buffer = RgbaImage::from_raw(pixels.width, pixels.height, bgra)?;
    Some(Arc::new(RenderImage::new(SmallVec::from_elem(
        Frame::new(buffer),
        1,
    ))))
}

fn render(path: &Path, points: u32) -> Option<Arc<RenderImage>> {
    nf_macos::icon_for_path(path, points * SCALE).and_then(to_render_image)
}

fn generic(key: &IconKey, cx: &App) -> Option<Arc<RenderImage>> {
    let generic = if matches!(key, IconKey::Folder | IconKey::Path(_)) {
        IconKey::Folder
    } else {
        IconKey::Document
    };
    match cx.global::<IconCache>().slots.get(&(generic, SMALL)) {
        Some(Slot::Ready(image)) => Some(image.clone()),
        _ => None,
    }
}

/// The icon for `key`, loading it from `path` in the background if needed.
/// Returns a generic icon until it is ready.
fn get(key: IconKey, path: &Path, points: u32, cx: &mut App) -> Option<Arc<RenderImage>> {
    let slot_key = (key.clone(), points);
    match cx.global_mut::<IconCache>().slot(&slot_key) {
        Some(Slot::Ready(image)) => return Some(image.clone()),
        Some(Slot::Loading | Slot::Failed) => return generic(&key, cx),
        None => {}
    }
    cx.global_mut::<IconCache>()
        .insert(slot_key.clone(), Slot::Loading);
    let path = path.to_path_buf();
    let (pack, home) = (
        crate::theme::icon_pack::current(cx),
        cx.global::<IconCache>().home.clone(),
    );
    let pack_key = key.clone();
    let task = cx
        .background_executor()
        .spawn(async move { pack_or_render(pack, &pack_key, &home, &path, points) });
    cx.spawn(async move |cx| {
        let image = task.await;
        cx.update(|cx| {
            let slot = image.map(Slot::Ready).unwrap_or(Slot::Failed);
            for gone in cx.global_mut::<IconCache>().insert(slot_key, slot) {
                if let Slot::Ready(image) = gone {
                    crate::preview::image::release(image, cx);
                }
            }
            cx.refresh_windows();
        })
        .ok();
    })
    .detach();
    generic(&key, cx)
}

/// The icon of a listing entry at 16 pt. Remote entries get generic icons.
pub fn entry_icon(entry: &Entry, is_local: bool, cx: &mut App) -> Option<Arc<RenderImage>> {
    let generic_key = if entry.is_dir {
        IconKey::Folder
    } else {
        IconKey::Document
    };
    if !is_local {
        return match entry.is_dir {
            true => generic(&generic_key, cx),
            false => name_icon(&entry.name, cx),
        };
    }
    let key = icon_key(entry, &cx.global::<IconCache>().home);
    get(key, &entry.path, SMALL, cx)
}

/// The icon of a specific path (sidebar places, volumes) at 16 pt.
pub fn path_icon(path: &Path, cx: &mut App) -> Option<Arc<RenderImage>> {
    get(IconKey::Path(path.to_path_buf()), path, SMALL, cx)
}

/// The generic folder icon at 16 pt.
pub fn folder_icon(cx: &App) -> Option<Arc<RenderImage>> {
    generic(&IconKey::Folder, cx)
}

/// The 16 pt icon of files named `name` that don't exist locally (archive
/// entries): the type icon of its extension, shared with listed files.
pub fn name_icon(name: &str, cx: &mut App) -> Option<Arc<RenderImage>> {
    let Some(ext) = nf_core::entry::extension_of(name) else {
        return generic(&IconKey::Document, cx);
    };
    let slot_key = (IconKey::Extension(ext.clone()), SMALL);
    match cx.global::<IconCache>().slots.get(&slot_key) {
        Some(Slot::Ready(image)) => return Some(image.clone()),
        Some(Slot::Loading | Slot::Failed) => return generic(&IconKey::Document, cx),
        None => {}
    }
    cx.global_mut::<IconCache>()
        .slots
        .insert(slot_key.clone(), Slot::Loading);
    let task = cx.background_executor().spawn(async move {
        nf_macos::icons::icon_for_extension(&ext, SMALL * SCALE).and_then(to_render_image)
    });
    cx.spawn(async move |cx| {
        let image = task.await;
        cx.update(|cx| {
            let slot = image.map(Slot::Ready).unwrap_or(Slot::Failed);
            cx.global_mut::<IconCache>().slots.insert(slot_key, slot);
            cx.refresh_windows();
        })
        .ok();
    })
    .detach();
    generic(&IconKey::Document, cx)
}

/// The 16 pt icon of a computer on the network (spec 40 F34): its
/// model's as macOS draws it in Finder (`model` from Bonjour), or the
/// generic PC. Nothing until it is rendered.
pub fn computer_icon(model: Option<&str>, cx: &mut App) -> Option<Arc<RenderImage>> {
    let model = model.unwrap_or_default().to_string();
    let slot_key = (IconKey::Computer(model.clone()), SMALL);
    match cx.global::<IconCache>().slots.get(&slot_key) {
        Some(Slot::Ready(image)) => return Some(image.clone()),
        Some(Slot::Loading | Slot::Failed) => return None,
        None => {}
    }
    cx.global_mut::<IconCache>()
        .slots
        .insert(slot_key.clone(), Slot::Loading);
    let task = cx.background_executor().spawn(async move {
        use nf_macos::icons::{device_model_type, icon_for_type, GENERIC_COMPUTER_TYPE};
        let type_id =
            device_model_type(&model).unwrap_or_else(|| GENERIC_COMPUTER_TYPE.to_string());
        icon_for_type(&type_id, SMALL * SCALE).and_then(to_render_image)
    });
    cx.spawn(async move |cx| {
        let image = task.await;
        cx.update(|cx| {
            let slot = image.map(Slot::Ready).unwrap_or(Slot::Failed);
            cx.global_mut::<IconCache>().slots.insert(slot_key, slot);
            cx.refresh_windows();
        })
        .ok();
    })
    .detach();
    None
}

/// The icon of a listing entry in Icon view, shown at `points` pt.
pub fn grid_icon(
    entry: &Entry,
    is_local: bool,
    points: u16,
    cx: &mut App,
) -> Option<Arc<RenderImage>> {
    entry_icon_at(entry, is_local, grid_size(points as u32), cx)
}

/// The size to render an icon at that Icon view shows at `points`.
fn grid_size(points: u32) -> u32 {
    let [.., largest] = GRID_SIZES;
    GRID_SIZES
        .into_iter()
        .find(|&size| size >= points)
        .unwrap_or(largest)
}

/// The icon of a listing entry at `points` pt (Icon view, inspector header,
/// Gallery, "No preview"). Shows the closest size there is until this one is
/// ready.
pub fn entry_icon_at(
    entry: &Entry,
    is_local: bool,
    points: u32,
    cx: &mut App,
) -> Option<Arc<RenderImage>> {
    if points == SMALL {
        return entry_icon(entry, is_local, cx);
    }
    let (key, path) = match (is_local, entry.is_dir) {
        (true, _) => {
            let home = &cx.global::<IconCache>().home;
            (icon_key(entry, home), entry.path.as_path())
        }
        (false, true) => (IconKey::Folder, Path::new("/usr")),
        (false, false) => (IconKey::Document, Path::new("/.notfinder-generic-document")),
    };
    let image = get(key.clone(), path, points, cx);
    let cache = cx.global_mut::<IconCache>();
    if cache.ready(&key, points).is_some() {
        return image;
    }
    // One of its own is better than the generic icon `get` falls back to.
    cache.stand_in(&key, points).or(image)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prefs::ListingPrefs;

    #[test]
    fn icons_are_rendered_at_least_as_large_as_shown() {
        for points in ListingPrefs::ICON_SIZE_MIN..=ListingPrefs::ICON_SIZE_MAX {
            let size = grid_size(points as u32);
            // And not much larger, or scaling them down makes them coarse.
            let ratio = size as f32 / points as f32;
            assert!((1.0..1.7).contains(&ratio), "{points}: {size}");
        }
        assert_eq!(grid_size(ListingPrefs::ICON_SIZE_DEFAULT as u32), 52);
        assert_eq!(grid_size(500), 128);
    }
}
