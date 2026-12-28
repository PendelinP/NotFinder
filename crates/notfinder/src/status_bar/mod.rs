//! The 24 px status bar along the bottom (spec 14 "Status bar"): "F1 ·
//! Shortcuts" on the left; on the right the cut indicator and a summary of
//! the active pane's active tab: the selection, or the item count with the
//! folder's total size (spec 40 F12) or, at a drive's root, its free space
//! (F13); in Icon view, then the slider for the icon size.
//!
//! Hooks for other areas: [`flash`] ("Copied 3 items"), [`set_cut_count`]
//! (the ✂ pill while files are cut).

mod icon_size;
mod text;
mod totals;

use std::time::{Duration, Instant};

use gpui::{
    div, prelude::*, px, App, Context, Entity, Global, IntoElement, Keystroke, ParentElement,
    Render, SharedString, Styled, Subscription, Window,
};
use nf_i18n::tr;

pub use text::{folder_status, summary, FolderExtra, SelectionCounts};

use crate::listing::{Listing, LoadState};
use crate::pane::TabLocation;
use crate::theme::ActiveTheme;

pub const HEIGHT: gpui::Pixels = px(24.);

/// How long a status flash stays by default.
pub const FLASH_DURATION: Duration = Duration::from_secs(2);

/// A short message that replaces the status bar's summary for a moment,
/// such as "Copied 3 items" (spec 40 F09).
#[derive(Default)]
struct StatusFlash(Option<(SharedString, Instant)>);

impl Global for StatusFlash {}

/// Show `text` in the status bar for `duration`, then return to the normal
/// summary. A newer flash replaces an older one.
pub fn flash(cx: &mut App, text: impl Into<SharedString>, duration: Duration) {
    let until = Instant::now() + duration;
    cx.set_global(StatusFlash(Some((text.into(), until))));
    cx.refresh_windows();
    cx.spawn(async move |cx| {
        cx.background_executor().timer(duration).await;
        cx.update(|cx| {
            let expired = cx
                .try_global::<StatusFlash>()
                .and_then(|f| f.0.as_ref())
                .is_some_and(|(_, t)| *t == until);
            if expired {
                cx.set_global(StatusFlash(None));
                cx.refresh_windows();
            }
        })
        .ok();
    })
    .detach();
}

/// The current flash message, if one is showing.
pub fn current_flash(cx: &App) -> Option<SharedString> {
    cx.try_global::<StatusFlash>()
        .and_then(|f| f.0.as_ref())
        .filter(|(_, until)| Instant::now() < *until)
        .map(|(text, _)| text.clone())
}

/// How many items are cut (⌘X) and not pasted yet.
#[derive(Default)]
struct CutCount(usize);

impl Global for CutCount {}

/// Show "✂ N items to move" while `count` > 0 (file operations call this
/// on cut, paste and when the clipboard changes).
pub fn set_cut_count(cx: &mut App, count: usize) {
    cx.set_global(CutCount(count));
    cx.refresh_windows();
}

fn cut_count(cx: &App) -> usize {
    cx.try_global::<CutCount>().map_or(0, |c| c.0)
}

#[derive(Default)]
pub struct StatusBar {
    listing: Option<Entity<Listing>>,
    location: Option<TabLocation>,
    totals: totals::Totals,
    slider: icon_size::Slider,
    _observe: Option<Subscription>,
}

impl StatusBar {
    /// Follow another listing (the active pane's active tab).
    pub fn set_listing(&mut self, listing: Option<Entity<Listing>>, cx: &mut Context<Self>) {
        self._observe = listing
            .as_ref()
            .map(|l| cx.observe(l, |_, _, cx| cx.notify()));
        self.listing = listing;
        cx.notify();
    }

    /// The active tab's location (also for tabs without a listing).
    pub fn set_location(&mut self, location: TabLocation, cx: &mut Context<Self>) {
        if self.location.as_ref() != Some(&location) {
            self.location = Some(location);
            cx.notify();
        }
    }

    /// The summary on the right, in priority order (spec 40 "Cross-feature
    /// interactions"): flash, Settings, selection, then the folder status.
    fn summary_text(&mut self, cx: &mut Context<Self>) -> SharedString {
        if let Some(flash) = current_flash(cx) {
            return flash;
        }
        if matches!(self.location, Some(TabLocation::Settings)) {
            return tr("Settings").into();
        }
        let Some(listing) = self.listing.clone() else {
            return SharedString::default();
        };
        let listing = listing.read(cx);
        // Search results: "Searching…" / "N items found" (spec 40 F19).
        if let Some(text) = listing.results_status(cx) {
            return text.into();
        }
        let shows_items = listing.location().is_folder() || listing.location().is_results();
        if !shows_items || matches!(listing.state(), LoadState::Failed(_)) {
            return SharedString::default();
        }
        if !listing.selection().is_empty() {
            return listing_summary(listing).into();
        }
        // The folder's item count; the filter doesn't change it (spec 14).
        let count = listing.folder_len();
        let loaded = matches!(listing.state(), LoadState::Ready);
        let path = listing.location().local_path().map(|p| p.to_path_buf());
        let extra = match path {
            // An empty folder shows its count only ("0 items", not "0 B").
            Some(path) if loaded && count > 0 => self.folder_extra(&path, cx),
            _ => FolderExtra::None,
        };
        folder_status(count, extra).into()
    }
}

fn listing_summary(listing: &Listing) -> String {
    let selection = listing.selection();
    let total = listing.folder_len();
    if selection.is_empty() {
        return summary(total, None);
    }
    let mut counts = SelectionCounts::default();
    if selection.len() > 5_000 {
        counts.files = selection.len();
    } else {
        for ix in selection.sorted() {
            match listing.entry(ix) {
                // Packages (apps, …) count as files (spec 40 F23).
                Some(e) if e.is_navigable_dir() => counts.folders += 1,
                Some(e) => {
                    counts.files += 1;
                    counts.file_bytes += e.size.unwrap_or(0);
                }
                None => {}
            }
        }
    }
    summary(total, Some(counts))
}

impl Render for StatusBar {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let text = self.summary_text(cx);
        let slider = self.render_slider(cx);
        let theme = cx.theme().clone();
        let cut = cut_count(cx);
        let link_hover = theme.text;
        let shortcuts = div()
            .id("status-shortcuts")
            .cursor_pointer()
            .hover(move |s| s.text_color(link_hover))
            .child(tr("F1 · Shortcuts"))
            .on_click(|_, window, cx| {
                // Whatever F1 is bound to (the shortcut reference), once
                // this click is handled.
                window.defer(cx, |window, cx| {
                    if let Ok(keystroke) = Keystroke::parse("f1") {
                        window.dispatch_keystroke(keystroke, cx);
                    }
                });
            });
        let pill = (cut > 0).then(|| {
            div()
                .px(px(8.))
                .rounded(px(9.))
                .bg(theme.accent.opacity(0.2))
                .text_color(theme.text)
                .child(text::cut_pill(cut))
        });
        div()
            .flex_none()
            .h(HEIGHT)
            .w_full()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(12.))
            .px(px(12.))
            .bg(theme.status_bar)
            .border_t_1()
            .border_color(theme.border)
            .text_size(px(12.))
            .text_color(theme.status_text)
            .child(shortcuts)
            .child(div().flex_1())
            .children(pill)
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_color(theme.text_muted)
                    .child(text),
            )
            .children(slider)
    }
}
