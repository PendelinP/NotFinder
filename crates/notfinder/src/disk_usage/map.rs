//! The map: the shown folder as nested tiles (F28 "The map"), painted on
//! one canvas. The layout (`nf_core::disk_usage::tiles`) is kept between
//! frames and only redone when the folder, the scan or the size changes;
//! the same layout answers which tile is under the mouse.
//!
//! Click selects, double-click zooms into a folder or opens a file,
//! right-click shows the item's menu.

use gpui::{
    canvas, div, point, prelude::*, px, quad, size, App, BorderStyle, Bounds, ContentMask, Context,
    Focusable, Font, FontWeight, Hsla, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent,
    Pixels, Point, ShapedLine, SharedString, TextRun, Window,
};
use nf_core::disk_usage::tiles::{self, HEADER};
use nf_core::disk_usage::{DirId, Item, Phase, Rect, Scan, Tile, TileKind, Tree};
use nf_core::format::{format_size, group_thousands};

use super::colors;
use super::view::DiskUsageView;
use crate::theme::{ActiveTheme, Colors};

const LABEL_SIZE: f32 = 11.0;
const LINE: f32 = 13.0;

/// The last layout, for painting and hit testing.
#[derive(Default)]
pub struct MapCache {
    /// The canvas, in window coordinates.
    bounds: Option<Bounds<Pixels>>,
    key: Option<(DirId, u64, i32, i32, u64)>,
    tiles: Vec<Tile>,
    /// Name and size of each tile.
    labels: Vec<(SharedString, SharedString)>,
}

impl MapCache {
    fn update(&mut self, scan: &Scan, dir: Option<DirId>, bounds: Bounds<Pixels>, system: u64) {
        self.bounds = Some(bounds);
        let Some(dir) = dir else {
            self.key = None;
            self.tiles.clear();
            self.labels.clear();
            return;
        };
        let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
        let key = (
            dir,
            scan.version(),
            w.round() as i32,
            h.round() as i32,
            system,
        );
        if self.key == Some(key) {
            return;
        }
        self.key = Some(key);
        let tree = scan.tree();
        self.tiles = tiles::layout(&tree, dir, Rect::new(0.0, 0.0, w, h), system);
        self.labels = self.tiles.iter().map(|t| label(&tree, t)).collect();
    }

    /// The tile at a window position.
    pub fn hit(&self, position: Point<Pixels>) -> Option<usize> {
        let origin = self.bounds?.origin;
        let (x, y) = (
            f32::from(position.x - origin.x),
            f32::from(position.y - origin.y),
        );
        tiles::hit(&self.tiles, x, y)
    }

    pub fn tile(&self, index: usize) -> Option<&Tile> {
        self.tiles.get(index)
    }

    pub fn label(&self, index: usize) -> Option<&(SharedString, SharedString)> {
        self.labels.get(index)
    }
}

fn label(tree: &Tree, tile: &Tile) -> (SharedString, SharedString) {
    let name: SharedString = match tile.kind {
        TileKind::Item(Item::Dir(d)) => tree.dir(d).name.to_string().into(),
        TileKind::Item(Item::File { dir, index }) => tree.file(dir, index).name.to_string().into(),
        TileKind::Smaller { count, .. } => {
            format!("{} smaller files", group_thousands(count)).into()
        }
        TileKind::More { count, .. } => format!("{} more items", group_thousands(count)).into(),
        TileKind::System => "System and other".into(),
    };
    (name, format_size(tile.bytes).into())
}

/// Space on the scanned volume the scan doesn't account for, shown when
/// the whole volume is.
fn system_bytes(view: &DiskUsageView) -> u64 {
    let Some(space) = &view.space else {
        return 0;
    };
    if view.dir != Some(Tree::ROOT) || view.scan.phase() != Phase::Done {
        return 0;
    }
    let used = space.total.saturating_sub(space.available);
    used.saturating_sub(view.scan.tree().dir(Tree::ROOT).bytes)
}

pub(super) fn render(
    view: &DiskUsageView,
    _window: &mut Window,
    cx: &mut Context<DiskUsageView>,
) -> impl IntoElement {
    let theme = cx.theme().clone();
    let cache = view.map.clone();
    let paint_cache = view.map.clone();
    let scan = view.scan.clone();
    let dir = view.dir;
    let system = system_bytes(view);
    let selected = view
        .selected
        .as_ref()
        .and_then(|p| scan.tree().find_item(p));
    let hovered = view.hovered;
    let empty = empty_text(view);

    let map = canvas(
        move |bounds, _, _| cache.borrow_mut().update(&scan, dir, bounds, system),
        move |_, _, window, cx| {
            paint(&paint_cache.borrow(), &theme, selected, hovered, window, cx);
        },
    )
    .size_full();

    let muted = cx.theme().text_muted;
    div()
        .id("disk-usage-map")
        .relative()
        .size_full()
        .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
            let hit = this.map.borrow().hit(event.position);
            if hit != this.hovered {
                this.hovered = hit;
                cx.notify();
            }
        }))
        .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
            if !*hovered && this.hovered.is_some() {
                this.hovered = None;
                cx.notify();
            }
        }))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|this, event: &MouseDownEvent, window, cx| {
                window.focus(&this.focus_handle(cx));
                click(this, event, window, cx);
            }),
        )
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(|this, event: &MouseDownEvent, window, cx| {
                window.focus(&this.focus_handle(cx));
                cx.stop_propagation();
                if let Some((path, folder)) = target(this, event.position) {
                    this.show_menu(path, folder, event.position, cx);
                }
            }),
        )
        .child(map)
        .when_some(empty, |d, text| {
            d.child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(13.))
                    .text_color(muted)
                    .child(text),
            )
        })
}

/// What the empty map says, if it is empty.
fn empty_text(view: &DiskUsageView) -> Option<SharedString> {
    let has_tiles = view.dir.is_some_and(|d| view.scan.tree().dir(d).bytes > 0);
    if has_tiles {
        return None;
    }
    let name = nf_core::entry::display_name(&view.place.path);
    Some(match view.scan.phase() {
        Phase::Running => "Scanning…".into(),
        Phase::Failed(reason) => format!("Couldn't scan “{name}”: {reason}").into(),
        Phase::Cancelled => "The scan was stopped. Click Rescan to start it again.".into(),
        Phase::Done if view.dir.is_none() => format!("“{name}” is no longer there.").into(),
        Phase::Done => format!("“{name}” takes up no space.").into(),
    })
}

/// The item under `position` and whether it is a folder to zoom into.
fn target(view: &DiskUsageView, position: Point<Pixels>) -> Option<(std::path::PathBuf, bool)> {
    let map = view.map.borrow();
    let tile = map.tile(map.hit(position)?)?;
    let item = tile.item()?;
    let tree = view.scan.tree();
    let folder = matches!(item, Item::Dir(d) if !tree.dir(d).is_package());
    Some((tree.item_path(item), folder))
}

fn click(
    view: &mut DiskUsageView,
    event: &MouseDownEvent,
    window: &mut Window,
    cx: &mut Context<DiskUsageView>,
) {
    let kind = {
        let map = view.map.borrow();
        map.hit(event.position)
            .and_then(|i| map.tile(i))
            .map(|t| t.kind)
    };
    match kind {
        Some(TileKind::Item(_)) => {
            let Some((path, folder)) = target(view, event.position) else {
                return;
            };
            view.select(Some(path.clone()), cx);
            if event.click_count >= 2 {
                view.activate(path, folder, window, cx);
            }
        }
        Some(TileKind::Smaller { dir, .. } | TileKind::More { dir, .. }) => {
            view.select(None, cx);
            if event.click_count >= 2 && Some(dir) != view.dir {
                let path = view.scan.tree().path_of(dir);
                view.zoom(path, cx);
            }
        }
        _ => view.select(None, cx),
    }
}

fn bounds_of(origin: Point<Pixels>, r: Rect) -> Bounds<Pixels> {
    Bounds::new(
        point(origin.x + px(r.x), origin.y + px(r.y)),
        size(px(r.w), px(r.h)),
    )
}

fn inset(b: Bounds<Pixels>, by: f32) -> Bounds<Pixels> {
    let by = px(by);
    Bounds::new(
        point(b.origin.x + by, b.origin.y + by),
        size(
            (b.size.width - by * 2.).max(px(0.)),
            (b.size.height - by * 2.).max(px(0.)),
        ),
    )
}

fn paint(
    cache: &MapCache,
    theme: &Colors,
    selected: Option<Item>,
    hovered: Option<usize>,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(bounds) = cache.bounds else {
        return;
    };
    let dark = theme.is_dark;
    let font = window.text_style().font();
    let bold = Font {
        weight: FontWeight::MEDIUM,
        ..font.clone()
    };
    window.with_content_mask(Some(ContentMask { bounds }), |window| {
        for (i, tile) in cache.tiles.iter().enumerate() {
            let b = bounds_of(bounds.origin, tile.rect);
            let fill = match tile.kind {
                TileKind::Item(_) if tile.framed => theme.hover,
                TileKind::Item(_) => colors::fill(tile.category, dark),
                _ => colors::faint(dark),
            };
            let inner = inset(b, 0.5);
            window.paint_quad(quad(
                inner,
                px(if tile.framed { 3. } else { 2. }),
                fill,
                px(0.),
                gpui::transparent_black(),
                BorderStyle::Solid,
            ));
            let (name, bytes) = &cache.labels[i];
            if tile.framed {
                paint_header(inner, name, bytes, &bold, &font, theme, window, cx);
            } else {
                paint_label(inner, name, bytes, &font, dark, window, cx);
            }
        }
        if let Some(tile) = hovered.and_then(|i| cache.tile(i)) {
            let b = inset(bounds_of(bounds.origin, tile.rect), 0.5);
            window.paint_quad(quad(
                b,
                px(2.),
                gpui::transparent_black(),
                px(1.),
                theme.text_muted,
                BorderStyle::Solid,
            ));
        }
        if let Some(tile) = selected.and_then(|s| cache.tiles.iter().find(|t| t.item() == Some(s)))
        {
            let b = inset(bounds_of(bounds.origin, tile.rect), 0.5);
            window.paint_quad(quad(
                b,
                px(2.),
                gpui::transparent_black(),
                px(2.),
                theme.accent,
                BorderStyle::Solid,
            ));
        }
    });
}

/// A folder tile's header band: its name, and its size at the right.
#[allow(clippy::too_many_arguments)]
fn paint_header(
    b: Bounds<Pixels>,
    name: &SharedString,
    bytes: &SharedString,
    bold: &Font,
    font: &Font,
    theme: &Colors,
    window: &mut Window,
    cx: &mut App,
) {
    let band = Bounds::new(b.origin, size(b.size.width, px(HEADER)));
    let width = f32::from(band.size.width) - 8.0;
    let size_line = shape(bytes, font, theme.text_muted, window);
    let size_w = f32::from(size_line.width);
    let room = if width - size_w > 40.0 {
        width - size_w - 6.0
    } else {
        width
    };
    window.with_content_mask(Some(ContentMask { bounds: band }), |window| {
        let y = band.origin.y + px((HEADER - LINE) / 2.);
        if let Some(line) = fitted(name, room, bold, theme.text, window) {
            line.paint(point(band.origin.x + px(4.), y), px(LINE), window, cx)
                .ok();
        }
        if room < width {
            let x = band.origin.x + band.size.width - px(4. + size_w);
            size_line.paint(point(x, y), px(LINE), window, cx).ok();
        }
    });
}

/// A leaf tile's name, with its size below when there is room.
fn paint_label(
    b: Bounds<Pixels>,
    name: &SharedString,
    bytes: &SharedString,
    font: &Font,
    dark: bool,
    window: &mut Window,
    cx: &mut App,
) {
    let (w, h) = (f32::from(b.size.width), f32::from(b.size.height));
    if w < 34.0 || h < 15.0 {
        return;
    }
    let room = w - 8.0;
    window.with_content_mask(Some(ContentMask { bounds: b }), |window| {
        let x = b.origin.x + px(4.);
        let y = b.origin.y + px(2.);
        if let Some(line) = fitted(name, room, font, colors::label(dark), window) {
            line.paint(point(x, y), px(LINE), window, cx).ok();
        }
        if h >= 30.0 {
            // A size is shown whole or not at all.
            let line = shape(bytes, font, colors::label_dim(dark), window);
            if f32::from(line.width) <= room {
                line.paint(point(x, y + px(LINE)), px(LINE), window, cx)
                    .ok();
            }
        }
    });
}

fn run(text: &str, font: &Font, color: Hsla) -> TextRun {
    TextRun {
        len: text.len(),
        font: font.clone(),
        color,
        background_color: None,
        underline: None,
        strikethrough: None,
    }
}

fn shape(text: &str, font: &Font, color: Hsla, window: &Window) -> ShapedLine {
    window.text_system().shape_line(
        SharedString::from(text.to_string()),
        px(LABEL_SIZE),
        &[run(text, font, color)],
        None,
    )
}

/// `text` shaped to fit `max` points, shortened with "…" if needed.
fn fitted(text: &str, max: f32, font: &Font, color: Hsla, window: &Window) -> Option<ShapedLine> {
    if max < 8.0 || text.is_empty() {
        return None;
    }
    let line = shape(text, font, color, window);
    let width = f32::from(line.width);
    if width <= max {
        return Some(line);
    }
    let chars: Vec<char> = text.chars().collect();
    let mut keep = ((chars.len() as f32) * max / width) as usize;
    while keep > 0 {
        let short: String = chars[..keep.min(chars.len())].iter().collect::<String>() + "…";
        let line = shape(&short, font, color, window);
        if f32::from(line.width) <= max {
            return Some(line);
        }
        keep = keep.saturating_sub((keep / 8).max(1));
    }
    None
}
