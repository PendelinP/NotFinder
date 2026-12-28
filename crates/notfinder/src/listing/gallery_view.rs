//! Gallery view (docs/specs/12-listing-views.md "Gallery view"): a large
//! Quick Look preview of the focused item above a horizontal filmstrip.
//!
//! Thumbnails (≤ 1,200 px) are requested about 120 ms after the focus
//! settles, built off the main thread and cached for every gallery.

use std::cell::Cell;
use std::collections::HashSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use gpui::{
    canvas, div, img, prelude::*, px, AnyElement, App, ClickEvent, Context, FontWeight, Global,
    MouseButton, Pixels, ScrollHandle, SharedString, Size, Window,
};
use nf_core::info::Fingerprint;
use nf_core::Entry;
use nf_i18n::tr;

use super::{states, Listing, LoadState};
use crate::preview::cache::Lru;
use crate::preview::image::Picture;
use crate::theme::ActiveTheme;

/// Most items in the filmstrip.
const MAX_ITEMS: usize = 400;
const STRIP_HEIGHT: f32 = 108.0;
const ITEM_WIDTH: f32 = 80.0;
const ITEM_PADDING: f32 = 4.0;
const STRIP_ICON: f32 = 44.0;
const FALLBACK_ICON: f32 = 128.0;
/// The preview image fits in this box; the white card adds 8 px around it.
const FIT_BOX: f32 = 560.0;
const CARD_PADDING: f32 = 8.0;
const STAGE_PADDING: f32 = 16.0;
const THUMBNAIL_PX: u32 = 1200;
/// Width of the rename field under the preview.
const RENAME_WIDTH: f32 = 320.0;
const SETTLE: Duration = Duration::from_millis(120);

/// Per-listing Gallery state.
#[derive(Default)]
pub struct GalleryState {
    strip: ScrollHandle,
    /// The focus the filmstrip was last scrolled to.
    scrolled_to: Option<usize>,
    /// Size of the preview stage in the last frame.
    stage: Rc<Cell<Size<Pixels>>>,
}

/// The displayed size of a `w` × `h` point image: fitted into the 560 px
/// box (and the stage, if smaller) keeping its aspect ratio, never scaled
/// up.
pub fn fit(w: f32, h: f32, stage_w: f32, stage_h: f32) -> (f32, f32) {
    let room = |stage: f32| {
        if stage > 0.0 {
            FIT_BOX
                .min(stage - 2.0 * (STAGE_PADDING + CARD_PADDING))
                .max(16.0)
        } else {
            FIT_BOX
        }
    };
    let scale = (room(stage_w) / w).min(room(stage_h) / h).min(1.0);
    (w * scale, h * scale)
}

/// Thumbnails shared by every gallery: `None` when Quick Look had none.
struct Thumbnails {
    cache: Lru<PathBuf, (Fingerprint, Option<Picture>)>,
    requested: HashSet<PathBuf>,
}

impl Global for Thumbnails {}

fn thumbnails(cx: &mut App) -> &mut Thumbnails {
    if !cx.has_global::<Thumbnails>() {
        cx.set_global(Thumbnails {
            cache: Lru::new(64, 200 * 1000 * 1000),
            requested: HashSet::new(),
        });
    }
    cx.global_mut::<Thumbnails>()
}

fn fingerprint(entry: &Entry) -> Fingerprint {
    Fingerprint::new(entry.size, entry.modified)
}

impl Listing {
    /// Switching to Gallery focuses the focused item, or the first file.
    pub(super) fn enter_gallery(&mut self, cx: &mut Context<Self>) {
        if self.selection.focused().is_some() {
            return;
        }
        let first_file = (0..self.order.len().min(MAX_ITEMS))
            .find(|&ix| self.entry(ix).is_some_and(|e| !e.is_dir || e.is_package));
        if let Some(ix) = first_file {
            self.selection.click(ix);
            self.selection_changed(cx);
        }
    }

    /// The cached thumbnail of `entry`, requesting it once the focus has
    /// stayed on it for a moment. `Err` while unknown.
    fn gallery_thumbnail(
        &mut self,
        entry: &Entry,
        cx: &mut Context<Self>,
    ) -> Result<Option<Picture>, ()> {
        let fp = fingerprint(entry);
        let thumbs = thumbnails(cx);
        if let Some((cached_fp, picture)) = thumbs.cache.get(&entry.path) {
            if *cached_fp == fp {
                return Ok(picture.clone());
            }
        }
        if !thumbs.requested.insert(entry.path.clone()) {
            return Err(());
        }
        let (path, name) = (entry.path.clone(), entry.name.clone());
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SETTLE).await;
            let still_focused = this
                .read_with(cx, |l, _| l.focused_entry().is_some_and(|e| e.path == path))
                .unwrap_or(false);
            if !still_focused {
                cx.update(|cx| thumbnails(cx).requested.remove(&path)).ok();
                return;
            }
            let build_path = path.clone();
            let picture = cx
                .background_executor()
                .spawn(async move {
                    crate::preview::content::thumbnail(&build_path, &name, THUMBNAIL_PX)
                })
                .await;
            cx.update(|cx| {
                let thumbs = thumbnails(cx);
                thumbs.requested.remove(&path);
                let bytes = picture.as_ref().map_or(64, |p| p.byte_size());
                let evicted = thumbs.cache.insert(path, (fp, picture), bytes);
                for (_, old) in evicted {
                    if let Some(old) = old {
                        crate::preview::image::release(old.image, cx);
                    }
                }
            })
            .ok();
            this.update(cx, |_, cx| cx.notify()).ok();
        })
        .detach();
        Err(())
    }

    fn on_gallery_click(
        &mut self,
        ix: usize,
        event: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.stop_propagation();
        window.focus(&self.focus_handle);
        if self.suppress_click_after_drag() {
            return;
        }
        let mods = event.modifiers();
        if mods.platform {
            self.selection.toggle(ix);
        } else if mods.shift {
            self.selection.extend_to(ix);
        } else if event.click_count() >= 2 {
            self.open_index(ix, cx);
            return;
        } else {
            self.selection.click(ix);
        }
        self.selection_changed(cx);
    }

    fn render_gallery_preview(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let is_local = self.shows_local_items();
        let Some(entry) = self.focused_entry().cloned() else {
            return div()
                .text_size(px(13.))
                .text_color(theme.text_dim)
                .child(tr("Select an item"))
                .into_any_element();
        };
        let thumbnail = if is_local {
            self.gallery_thumbnail(&entry, cx).ok().flatten()
        } else {
            None
        };
        match thumbnail {
            Some(picture) => {
                let (w, h) = picture.points();
                let stage = self.gallery.stage.get();
                let (w, h) = fit(w, h, f32::from(stage.width), f32::from(stage.height));
                div()
                    .p(px(CARD_PADDING))
                    .rounded(px(10.))
                    .bg(gpui::white())
                    .shadow_md()
                    .child(img(picture.image).w(px(w)).h(px(h)))
                    .into_any_element()
            }
            None => {
                let icon = crate::icons::entry_icon_at(&entry, is_local, FALLBACK_ICON as u32, cx);
                div()
                    .size(px(FALLBACK_ICON))
                    .children(icon.map(|i| img(i).size(px(FALLBACK_ICON))))
                    .into_any_element()
            }
        }
    }

    fn render_filmstrip(&mut self, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let is_local = self.shows_local_items();
        let focused = self.selection.focused();
        if focused != self.gallery.scrolled_to {
            if let Some(ix) = focused.filter(|&ix| ix < MAX_ITEMS) {
                self.gallery.strip.scroll_to_item(ix);
            }
            self.gallery.scrolled_to = focused;
        }
        let count = self.order.len().min(MAX_ITEMS);
        // As in List view: selection is dimmed while another view has focus.
        let selected_bg = if self.focus_handle.contains_focused(window, cx) {
            theme.row_selected
        } else {
            theme.row_selected.opacity(0.7)
        };
        let items: Vec<AnyElement> = (0..count)
            .filter_map(|ix| {
                let entry = self.entry(ix)?.clone();
                let selected = self.selection.is_selected(ix);
                let icon = crate::icons::entry_icon_at(&entry, is_local, STRIP_ICON as u32, cx);
                let hover = theme.row_hover;
                let text = if selected {
                    theme.row_selected_text.unwrap_or(theme.text)
                } else {
                    theme.text_muted
                };
                let dots = super::tag_dots::render(&entry, selected, theme.background, &theme);
                let name: SharedString = super::name_fit::fit_name(
                    entry.name.clone(),
                    ITEM_WIDTH - 2.0 * ITEM_PADDING - super::tag_dots::room(&entry),
                    11.0,
                    window,
                );
                let menu_target = self.is_menu_target(ix);
                let item = div()
                    .flex_none()
                    .w(px(ITEM_WIDTH))
                    .h_full()
                    .p(px(ITEM_PADDING))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(4.))
                    .rounded(px(6.))
                    .when(selected, |d| d.bg(selected_bg))
                    .when(!selected, |d| d.hover(move |s| s.bg(hover)))
                    .when(menu_target && !selected, |d| d.bg(hover))
                    .when(entry.is_hidden, |d| d.opacity(0.6))
                    .child(
                        div()
                            .size(px(STRIP_ICON))
                            .flex_none()
                            .children(icon.map(|i| img(i).size(px(STRIP_ICON)))),
                    )
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_center()
                            .gap(px(super::tag_dots::GAP))
                            .text_size(px(11.))
                            .text_color(text)
                            .children(dots)
                            .child(div().min_w_0().truncate().child(name)),
                    );
                // Items drag and, for folders, take drops (drag_drop.rs).
                Some(
                    self.file_drag_name_cell(ix, item, cx)
                        .id(("gallery-item", ix))
                        .on_click(cx.listener(move |this, event, window, cx| {
                            this.on_gallery_click(ix, event, window, cx)
                        }))
                        .on_mouse_down(
                            MouseButton::Right,
                            cx.listener(move |this, event, window, cx| {
                                this.on_secondary_mouse_down(Some(ix), event, window, cx)
                            }),
                        )
                        .into_any_element(),
                )
            })
            .collect();
        div()
            .id("gallery-filmstrip")
            .flex_none()
            .h(px(STRIP_HEIGHT))
            .w_full()
            .bg(theme.sidebar)
            .border_t_1()
            .border_color(theme.border)
            // Items are direct children so the scroll handle can reveal
            // the focused one.
            .flex()
            .flex_row()
            .gap(px(4.))
            .px(px(8.))
            .py(px(8.))
            .overflow_x_scroll()
            .track_scroll(&self.gallery.strip)
            .children(items)
            .into_any_element()
    }
}

/// Records the stage size; a change redraws once more with the new size.
fn measure(stage: Rc<Cell<Size<Pixels>>>) -> impl IntoElement {
    canvas(
        move |bounds, window, _| {
            if stage.get() != bounds.size {
                stage.set(bounds.size);
                window.request_animation_frame();
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .inset_0()
}

pub(super) fn render(
    this: &mut Listing,
    window: &mut Window,
    cx: &mut Context<Listing>,
) -> AnyElement {
    let theme = cx.theme().clone();
    if let LoadState::Failed(error) = &this.state {
        let folder = this.location.title(&crate::sidebar::boot_volume_name(cx));
        return states::error_view(error, &folder, this.protected_folder().as_deref(), &theme);
    }
    let preview = this.render_gallery_preview(cx);
    // Inline rename of the focused item: a field under the preview.
    let rename = this
        .selection
        .focused()
        .and_then(|ix| this.rename_field(ix, cx))
        .map(|field| {
            div()
                .w(px(RENAME_WIDTH))
                .flex()
                .flex_row()
                .text_size(px(13.))
                .child(field)
        });
    let strip = this.render_filmstrip(window, cx);
    let empty = matches!(this.state, LoadState::Ready) && this.order.is_empty();
    let stage = div()
        .id("gallery-stage")
        .flex_1()
        .min_h_0()
        .w_full()
        .relative()
        .p(px(STAGE_PADDING))
        .flex()
        .items_center()
        .justify_center()
        .overflow_hidden()
        .child(measure(this.gallery.stage.clone()))
        .on_click(cx.listener(Listing::on_background_click))
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(|this, event, window, cx| {
                this.on_secondary_mouse_down(None, event, window, cx)
            }),
        )
        .when(!empty, |d| {
            d.child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(12.))
                    .child(preview)
                    .children(rename),
            )
        })
        .when(empty, |d| {
            d.child(
                div()
                    .text_color(theme.text_dim)
                    .font_weight(FontWeight::NORMAL)
                    .child(this.empty_hint()),
            )
        })
        .children(this.rename_pill(cx));
    let body = div()
        .id("gallery-body")
        .size_full()
        .flex()
        .flex_col()
        .bg(theme.background)
        .child(stage)
        .child(strip);
    // File drags and drops (drag_drop.rs).
    this.file_drop_body(body, cx).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits_into_the_box_and_stage() {
        // Large images shrink into 560 × 560.
        assert_eq!(fit(1200.0, 600.0, 0.0, 0.0), (560.0, 280.0));
        // Small ones keep their size.
        assert_eq!(fit(100.0, 50.0, 2000.0, 2000.0), (100.0, 50.0));
        // A small stage limits the box (minus 2 × (16 + 8) padding).
        assert_eq!(fit(600.0, 600.0, 448.0, 1000.0), (400.0, 400.0));
    }
}
