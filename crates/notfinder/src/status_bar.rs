//! The 24 px status bar along the bottom (spec 14 "Status bar"): a summary
//! of the active tab's listing on the right. Other areas add items to the
//! left (shortcut reference) or right (cut indicator, free space).

use std::time::{Duration, Instant};

use gpui::{
    div, px, App, Context, Entity, Global, IntoElement, ParentElement, Render, SharedString,
    Styled, Subscription, Window,
};
use nf_core::format::{format_count, format_size};

use crate::listing::{Listing, LoadState};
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

#[derive(Default)]
pub struct StatusBar {
    listing: Option<Entity<Listing>>,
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
}

/// What is selected, for [`summary`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SelectionCounts {
    pub folders: usize,
    pub files: usize,
    pub file_bytes: u64,
}

/// "N items", or "2 folders, 3 files selected (1.2 MB) of 40" (spec 14).
pub fn summary(total: usize, selected: Option<SelectionCounts>) -> String {
    let Some(sel) = selected.filter(|s| s.folders + s.files > 0) else {
        return format_count(total, "item", "items");
    };
    let count = sel.folders + sel.files;
    if count > 5_000 {
        return format!("{count} items selected of {total}");
    }
    let mut parts = Vec::new();
    if sel.folders > 0 {
        parts.push(format_count(sel.folders, "folder", "folders"));
    }
    if sel.files > 0 {
        parts.push(format_count(sel.files, "file", "files"));
    }
    let size = if sel.file_bytes > 0 {
        format!(" ({})", format_size(sel.file_bytes))
    } else {
        String::new()
    };
    format!("{} selected{size} of {total}", parts.join(", "))
}

fn listing_summary(listing: &Listing) -> String {
    let selection = listing.selection();
    if selection.is_empty() {
        return summary(listing.len(), None);
    }
    let mut counts = SelectionCounts::default();
    if selection.len() > 5_000 {
        counts.files = selection.len();
    } else {
        for ix in selection.sorted() {
            match listing.entry(ix) {
                Some(e) if e.is_dir => counts.folders += 1,
                Some(e) => {
                    counts.files += 1;
                    counts.file_bytes += e.size.unwrap_or(0);
                }
                None => {}
            }
        }
    }
    summary(listing.len(), Some(counts))
}

impl Render for StatusBar {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let flash = current_flash(cx);
        let text: SharedString = match &self.listing {
            _ if flash.is_some() => flash.unwrap_or_default(),
            Some(listing)
                if listing.read(cx).location().is_folder()
                    && !matches!(listing.read(cx).state(), LoadState::Failed(_)) =>
            {
                listing_summary(listing.read(cx)).into()
            }
            Some(listing)
                if matches!(
                    listing.read(cx).location(),
                    crate::pane::TabLocation::Settings
                ) =>
            {
                "Settings".into()
            }
            _ => SharedString::default(),
        };
        div()
            .flex_none()
            .h(HEIGHT)
            .w_full()
            .flex()
            .flex_row()
            .items_center()
            .justify_end()
            .gap(px(12.))
            .px(px(12.))
            .bg(theme.status_bar)
            .border_t_1()
            .border_color(theme.border)
            .text_size(px(12.))
            .text_color(theme.status_text)
            // A pending cut: "✂ N items to move" (spec 20).
            .children(crate::ops::cut_pill(cx).map(|pill| {
                div()
                    .px(px(6.))
                    .rounded(px(4.))
                    .bg(theme.accent_tint)
                    .text_color(theme.text)
                    .child(pill)
            }))
            .child(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summaries() {
        assert_eq!(summary(1, None), "1 item");
        assert_eq!(summary(40, None), "40 items");
        let sel = SelectionCounts {
            folders: 2,
            files: 3,
            file_bytes: 1_200_000,
        };
        assert_eq!(
            summary(40, Some(sel)),
            "2 folders, 3 files selected (1.2 MB) of 40"
        );
        let one = SelectionCounts {
            folders: 1,
            files: 0,
            file_bytes: 0,
        };
        assert_eq!(summary(12, Some(one)), "1 folder selected of 12");
        let files = SelectionCounts {
            folders: 0,
            files: 3,
            file_bytes: 12,
        };
        assert_eq!(summary(3, Some(files)), "3 files selected (12 B) of 3");
        let many = SelectionCounts {
            folders: 0,
            files: 6000,
            file_bytes: 0,
        };
        assert_eq!(summary(9000, Some(many)), "6000 items selected of 9000");
    }
}
