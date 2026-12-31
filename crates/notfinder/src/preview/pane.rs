//! The preview part of the inspector: follows the focused item with a
//! debounce, builds content in the background, caches it, and draws the
//! right view (spec 32 §2).
//!
//! * A request waits 75 ms; a newer focus cancels it before it starts.
//! * Started builds always finish into the cache; only the newest result
//!   is shown. Meanwhile the previous preview stays, dimmed, with a
//!   "Loading preview…" pill after 120 ms.
//! * The cache holds 48 entries / ~160 MB, validated by size and
//!   modification time.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{
    div, point, prelude::*, px, AnyElement, Context, Entity, IntoElement, Render, ScrollHandle,
    Task, UniformListScrollHandle, Window,
};
use nf_core::info::Fingerprint;
use nf_core::vfs::Vfs;
use nf_core::Entry;
use nf_i18n::tr;

use super::cache::Lru;
use super::content::{build, BuildRequest, PreviewContent};
use super::media::PlayerSlot;
use super::pdf::PdfView;
use crate::theme::{ActiveTheme, Colors};

const DEBOUNCE: Duration = Duration::from_millis(75);
const PILL_DELAY: Duration = Duration::from_millis(120);
const CACHE_ENTRIES: usize = 48;
const CACHE_BYTES: usize = 160 * 1000 * 1000;

/// The item to preview, as the listing describes it.
#[derive(Clone)]
pub struct PreviewSubject {
    pub entry: Entry,
    /// The connection of a remote tab; `None` for local items.
    pub remote: Option<Arc<dyn Vfs>>,
    /// Show the item's icon, whatever is in it.
    pub only_icon: bool,
}

/// What a built preview depends on.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct PreviewKey {
    path: PathBuf,
    fingerprint: Fingerprint,
    only_icon: bool,
    folders: bool,
    pdf_pages: bool,
    dark: bool,
    remote: bool,
}

struct Shown {
    key: PreviewKey,
    entry: Entry,
    content: Arc<PreviewContent>,
}

pub struct PreviewPane {
    /// The newest request.
    wanted: Option<(PreviewKey, PreviewSubject)>,
    shown: Option<Shown>,
    loading_since: Option<Instant>,
    debounce: Option<Task<()>>,
    pill: Option<Task<()>>,
    cache: Lru<PathBuf, (PreviewKey, Arc<PreviewContent>)>,
    /// Remote items that couldn't be previewed (not retried).
    failed_remote: HashSet<PreviewKey>,
    list_scroll: UniformListScrollHandle,
    scroll: ScrollHandle,
    pdf: Option<Entity<PdfView>>,
    player: PlayerSlot,
    /// Whether the native media player may be shown (no overlay open).
    native_allowed: bool,
    /// Width available to the preview, for the PDF view.
    width: f32,
}

/// Perceived luminance of the theme background below 128 → dark palette.
fn is_dark(theme: &Colors) -> bool {
    let rgba = theme.background.to_rgb();
    (0.299 * rgba.r + 0.587 * rgba.g + 0.114 * rgba.b) * 255.0 < 128.0
}

impl PreviewPane {
    pub fn new(_cx: &mut Context<Self>) -> Self {
        PreviewPane {
            wanted: None,
            shown: None,
            loading_since: None,
            debounce: None,
            pill: None,
            cache: Lru::new(CACHE_ENTRIES, CACHE_BYTES),
            failed_remote: HashSet::new(),
            list_scroll: UniformListScrollHandle::new(),
            scroll: ScrollHandle::new(),
            pdf: None,
            player: PlayerSlot::default(),
            native_allowed: true,
            width: 348.0,
        }
    }

    /// Layout facts from the inspector, set before each render.
    pub fn set_layout(&mut self, width: f32, native_allowed: bool, cx: &mut Context<Self>) {
        self.width = width;
        self.native_allowed = native_allowed;
        if let Some(pdf) = &self.pdf {
            pdf.update(cx, |pdf, cx| pdf.set_width(width, cx));
        }
    }

    /// Preview `subject` (or nothing). Called whenever the focused item or
    /// a setting changes; unchanged requests are ignored.
    pub fn set_subject(&mut self, subject: Option<PreviewSubject>, cx: &mut Context<Self>) {
        let Some(subject) = subject else {
            self.wanted = None;
            self.debounce = None;
            self.loading_since = None;
            self.player.hide();
            return;
        };
        let prefs = crate::prefs::prefs(cx).inspector.clone();
        let entry = &subject.entry;
        let key = PreviewKey {
            path: entry.path.clone(),
            fingerprint: Fingerprint::new(entry.size, entry.modified),
            only_icon: subject.only_icon,
            folders: prefs.preview_folders,
            pdf_pages: prefs.page_controls,
            dark: is_dark(cx.theme()),
            remote: subject.remote.is_some(),
        };
        if self.wanted.as_ref().is_some_and(|(k, _)| *k == key) {
            return;
        }
        let entry = subject.entry.clone();
        self.wanted = Some((key.clone(), subject.clone()));
        self.debounce = None;
        if subject.only_icon {
            // Nothing to build or to keep.
            self.show(key, entry, Arc::new(PreviewContent::Icon), cx);
            return;
        }

        let cached = match self.cache.get(&key.path) {
            Some((k, content)) if *k == key => Some(content.clone()),
            _ => None,
        };
        let cached = cached.or_else(|| {
            self.failed_remote
                .contains(&key)
                .then(|| Arc::new(PreviewContent::NoPreview))
        });
        if let Some(content) = cached {
            self.show(key, entry, content, cx);
            return;
        }

        self.loading_since = self.shown.as_ref().map(|_| Instant::now());
        self.pill = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(PILL_DELAY).await;
            this.update(cx, |_, cx| cx.notify()).ok();
        }));
        self.debounce = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(DEBOUNCE).await;
            this.update(cx, |this, cx| this.start_build(key, subject, cx))
                .ok();
        }));
        cx.notify();
    }

    fn start_build(&mut self, key: PreviewKey, subject: PreviewSubject, cx: &mut Context<Self>) {
        let request = BuildRequest {
            path: key.path.clone(),
            name: subject.entry.name.clone(),
            folders: key.folders,
            pdf_pages: key.pdf_pages,
            dark: key.dark,
            remote: subject.remote.is_some(),
        };
        let size = subject.entry.size;
        let remote = subject.remote.clone();
        let task = cx.background_executor().spawn(async move {
            match remote {
                Some(vfs) => super::remote::build(vfs.as_ref(), request, size),
                None => build(&request),
            }
        });
        // Started builds always land in the cache (going back is instant).
        cx.spawn(async move |this, cx| {
            let content = task.await;
            this.update(cx, |this, cx| this.finish(key, subject.entry, content, cx))
                .ok();
        })
        .detach();
    }

    fn finish(
        &mut self,
        key: PreviewKey,
        entry: Entry,
        content: PreviewContent,
        cx: &mut Context<Self>,
    ) {
        if key.remote && matches!(content, PreviewContent::NoPreview) {
            self.failed_remote.insert(key.clone());
        }
        let content = Arc::new(content);
        let bytes = content.byte_size();
        for (_, old) in self
            .cache
            .insert(key.path.clone(), (key.clone(), content.clone()), bytes)
        {
            let still_shown = self
                .shown
                .as_ref()
                .is_some_and(|s| Arc::ptr_eq(&s.content, &old));
            if !still_shown {
                old.release(cx);
            }
        }
        if self.wanted.as_ref().is_some_and(|(k, _)| *k == key) {
            self.show(key, entry, content, cx);
        }
    }

    fn show(
        &mut self,
        key: PreviewKey,
        entry: Entry,
        content: Arc<PreviewContent>,
        cx: &mut Context<Self>,
    ) {
        let same_item = self.shown.as_ref().is_some_and(|s| s.key.path == key.path);
        if !same_item {
            // A new item starts at the top (and PDFs at 100 %).
            self.list_scroll
                .0
                .borrow()
                .base_handle
                .set_offset(point(px(0.), px(0.)));
            self.scroll.set_offset(point(px(0.), px(0.)));
        }
        match &*content {
            PreviewContent::Pdf(doc) => {
                let reuse = same_item
                    && self
                        .pdf
                        .as_ref()
                        .is_some_and(|p| p.read(cx).path() == doc.path);
                if !reuse {
                    let (doc, width) = (doc.clone(), self.width);
                    self.pdf = Some(cx.new(|_| PdfView::new(doc, width)));
                }
            }
            _ => self.pdf = None,
        }
        let keeps_player = matches!(&*content, PreviewContent::Media(_)) && same_item;
        if !keeps_player {
            self.player.unload();
        }
        self.shown = Some(Shown {
            key,
            entry,
            content,
        });
        self.loading_since = None;
        self.pill = None;
        cx.notify();
    }

    /// Hide the native player (the inspector or its preview is hidden).
    pub fn hide_player(&self) {
        self.player.hide();
    }

    /// ⌥↑ / ⌥↓: scroll the shown preview by `delta` points.
    pub fn scroll_by(&mut self, delta: f32, cx: &mut Context<Self>) {
        let Some(shown) = &self.shown else { return };
        let handle = match &*shown.content {
            PreviewContent::Pdf(_) => {
                if let Some(pdf) = &self.pdf {
                    pdf.update(cx, |pdf, cx| pdf.scroll_by(delta, cx));
                }
                return;
            }
            PreviewContent::Markdown(_) => self.scroll.clone(),
            PreviewContent::Text(_)
            | PreviewContent::Table(_)
            | PreviewContent::Folder(_)
            | PreviewContent::Archive(_) => self.list_scroll.0.borrow().base_handle.clone(),
            _ => return,
        };
        let max = f32::from(handle.max_offset().height);
        let mut offset = handle.offset();
        offset.y = px((f32::from(offset.y) - delta).clamp(-max, 0.0));
        handle.set_offset(offset);
        cx.notify();
    }

    /// ⌘= / ⌘− / ⌘0 on a PDF. `false` when it shows none.
    pub fn zoom(&mut self, steps: isize, cx: &mut Context<Self>) -> bool {
        let Some(pdf) = &self.pdf else {
            return false;
        };
        pdf.update(cx, |pdf, cx| pdf.zoom(steps, cx));
        true
    }

    fn loading(&self) -> bool {
        self.loading_since.is_some()
            && match (&self.wanted, &self.shown) {
                (Some((wanted, _)), Some(shown)) => *wanted != shown.key,
                _ => false,
            }
    }

    fn body(
        &self,
        shown: &Shown,
        loading: bool,
        overlay: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let content = &shown.content;
        let is_local = !shown.key.remote;
        match &**content {
            PreviewContent::Image(picture) => super::image::render(picture),
            PreviewContent::Pdf(_) => match &self.pdf {
                Some(pdf) => pdf.clone().into_any_element(),
                None => div().into_any_element(),
            },
            PreviewContent::Text(text) => {
                super::text::render(content, text, &self.list_scroll, &theme)
            }
            PreviewContent::Markdown(blocks) => {
                super::markdown::render(blocks, &self.scroll, &theme)
            }
            PreviewContent::Table(table) => {
                super::table::render(content, table, &self.list_scroll, &theme)
            }
            PreviewContent::Folder(list) | PreviewContent::Archive(list) => {
                super::listings::render(content, list, &self.list_scroll, &theme)
            }
            PreviewContent::Media(media) => {
                let icon = crate::icons::entry_icon_at(&shown.entry, is_local, 128, cx);
                // The native player would cover an open overlay (palette, menu).
                let native = self.native_allowed && !overlay && is_local && !loading;
                super::media::render(media, &self.player, native, icon, &theme)
            }
            PreviewContent::Icon => {
                let icon = crate::icons::entry_icon_at(&shown.entry, is_local, 96, cx);
                super::image::only_icon(icon)
            }
            PreviewContent::NoPreview => {
                let icon = crate::icons::entry_icon_at(&shown.entry, is_local, 96, cx);
                super::image::no_preview(icon, &theme)
            }
        }
    }
}

impl Render for PreviewPane {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let loading = self.loading();
        let Some(shown) = self.shown.take() else {
            return div().size_full().into_any_element();
        };
        let overlay = crate::workspace::overlays::overlay_open_in(window, cx);
        let body = self.body(&shown, loading, overlay, cx);
        self.shown = Some(shown);
        let show_pill = loading
            && self
                .loading_since
                .is_some_and(|since| since.elapsed() >= PILL_DELAY);
        let theme = cx.theme().clone();
        div()
            .relative()
            .size_full()
            .child(
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .when(loading, |d| d.opacity(0.45))
                    .child(body),
            )
            .when(show_pill, |d| {
                d.child(
                    div()
                        .absolute()
                        .inset_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(
                            div()
                                .px(px(10.))
                                .py(px(4.))
                                .rounded(px(10.))
                                .bg(theme.surface)
                                .border_1()
                                .border_color(theme.border_strong)
                                .text_size(px(12.))
                                .text_color(theme.text_muted)
                                .child(tr("Loading preview…")),
                        ),
                )
            })
            .into_any_element()
    }
}
