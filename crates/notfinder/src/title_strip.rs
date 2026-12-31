//! The 34 px strip at the top of the window behind the traffic lights
//! (spec 10 "Custom titlebar strip", spec 40 F20).
//!
//! It shows the active tab's full path, centred and muted, shortened from
//! the start (`…/src/app`) when it doesn't fit. Clicking the path copies
//! the whole path and shows a "Copied" badge for 1.5 s. Double-clicking
//! anywhere performs the system's title-bar action (zoom or minimise).
//! Dragging the strip moves the window (handled by macOS).

use std::time::{Duration, Instant};

use gpui::{
    div, prelude::*, px, App, ClipboardItem, Global, IntoElement, ParentElement, Pixels,
    SharedString, Styled, TextRun, Window,
};
use nf_i18n::{tf, tr};

use crate::pane::TabLocation;
use crate::theme::ActiveTheme;

pub const HEIGHT: Pixels = px(34.);
/// Room kept clear on each side (the traffic lights on the left).
const SIDE_PADDING: f32 = 80.0;
/// Room for the "Copied" badge next to the path.
const BADGE_ROOM: f32 = 64.0;
const FONT_SIZE: Pixels = px(12.);
const BADGE_TIME: Duration = Duration::from_millis(1500);

/// When the path was last copied (the badge shows until 1.5 s later).
#[derive(Default)]
struct CopiedBadge(Option<Instant>);

impl Global for CopiedBadge {}

/// The text the strip shows for a location: the full path, a remote
/// folder's URL, a results tab's title, the folder shown by Disk Usage or
/// searched for duplicates; nothing for Settings.
pub fn title_text(location: &TabLocation) -> Option<String> {
    match location {
        TabLocation::Local(path) => Some(path.display().to_string()),
        TabLocation::DiskUsage(place) => Some(tf!("Disk Usage: {}", place.path.display())),
        TabLocation::Duplicates(root) => Some(tf!("Duplicates: {}", root.display())),
        TabLocation::Remote(remote) => Some(remote.vfs.display_url(&remote.path)),
        TabLocation::SearchResults(query) if query.find.is_some() => {
            Some(tf!("Find Files in {}", query.find.as_ref()?.folder()))
        }
        TabLocation::SearchResults(_)
        | TabLocation::Recents
        | TabLocation::Trash
        | TabLocation::SmartFolder(_) => Some(location.title("")),
        TabLocation::Settings => None,
    }
}

/// Shorten `full` by dropping leading folders until `fits` accepts it:
/// `…/crates/app`. The last component always stays (the view clips it if
/// even that is too long). A URL's `scheme://host` part is never cut into:
/// it is dropped as a whole.
pub fn shorten(full: &str, fits: impl Fn(&str) -> bool) -> String {
    if fits(full) {
        return full.to_string();
    }
    let path = match full.find("://") {
        Some(scheme) => {
            let after = scheme + 3;
            full[after..]
                .find('/')
                .map(|slash| &full[after + slash..])
                .unwrap_or("")
        }
        None => full,
    };
    let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    if parts.is_empty() {
        return full.to_string();
    }
    for start in 0..parts.len() {
        let candidate = format!("…/{}", parts[start..].join("/"));
        if fits(&candidate) {
            return candidate;
        }
    }
    format!("…/{}", parts[parts.len() - 1])
}

fn copy_path(full: &str, cx: &mut App) {
    cx.write_to_clipboard(ClipboardItem::new_string(full.to_string()));
    let now = Instant::now();
    cx.set_global(CopiedBadge(Some(now)));
    cx.refresh_windows();
    cx.spawn(async move |cx| {
        cx.background_executor().timer(BADGE_TIME).await;
        cx.update(|cx| {
            // A newer copy restarted the badge: leave it to its own timer.
            if cx.try_global::<CopiedBadge>().and_then(|b| b.0) == Some(now) {
                cx.set_global(CopiedBadge(None));
                cx.refresh_windows();
            }
        })
        .ok();
    })
    .detach();
}

fn badge_visible(cx: &App) -> bool {
    cx.try_global::<CopiedBadge>()
        .and_then(|b| b.0)
        .is_some_and(|at| at.elapsed() < BADGE_TIME)
}

pub fn render(location: &TabLocation, window: &mut Window, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let full = crate::search::saved::name_of(location, cx).or_else(|| title_text(location));
    let shown = full.as_ref().map(|full| {
        let available = f32::from(window.viewport_size().width) - 2.0 * SIDE_PADDING - BADGE_ROOM;
        let font = window.text_style().font();
        let color = theme.text_muted;
        let text_system = window.text_system().clone();
        let fits = |text: &str| {
            let run = TextRun {
                len: text.len(),
                font: font.clone(),
                color,
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            let line = text_system.shape_line(text.to_string().into(), FONT_SIZE, &[run], None);
            f32::from(line.width) <= available
        };
        SharedString::from(shorten(full, fits))
    });
    let path = full.zip(shown).map(|(full, shown)| {
        let bright = theme.text;
        div()
            .id("title-path")
            .min_w_0()
            .truncate()
            .cursor_pointer()
            .text_color(theme.text_muted)
            .hover(move |s| s.text_color(bright))
            .tooltip(crate::ui::tooltip(tr("Click to copy path")))
            .child(shown)
            .on_click(move |event, _, cx| {
                // The second click of a double-click is the title-bar action.
                if event.click_count() == 1 {
                    copy_path(&full, cx);
                }
            })
    });
    let badge = badge_visible(cx).then(|| {
        div()
            .flex_none()
            .px(px(6.))
            .py(px(1.))
            .rounded(px(4.))
            .bg(theme.accent_tint)
            .text_color(theme.text)
            .text_size(px(11.))
            .child(tr("Copied"))
    });
    div()
        .id("title-strip")
        .flex_none()
        .h(HEIGHT)
        .w_full()
        .px(px(SIDE_PADDING))
        .flex()
        .flex_row()
        .items_center()
        .justify_center()
        .gap(px(6.))
        .bg(theme.title_strip)
        .text_size(FONT_SIZE)
        .on_click(|event, window, _| {
            if event.click_count() == 2 {
                window.titlebar_double_click();
            }
        })
        .children(path)
        .children(badge)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn budget(n: usize) -> impl Fn(&str) -> bool {
        move |s: &str| s.chars().count() <= n
    }

    #[test]
    fn local_title_is_the_plain_path() {
        assert_eq!(
            title_text(&TabLocation::local("/Users/me/Code")).as_deref(),
            Some("/Users/me/Code")
        );
        assert_eq!(title_text(&TabLocation::Settings), None);
    }

    #[test]
    fn shortening_drops_leading_folders() {
        let path = "/Users/me/Code/notfinder/crates/app";
        assert_eq!(shorten(path, budget(100)), path);
        assert_eq!(shorten(path, budget(25)), "…/notfinder/crates/app");
        assert_eq!(shorten(path, budget(3)), "…/app");
    }

    #[test]
    fn urls_are_never_cut_inside_the_scheme() {
        let url = "sftp://deploy@example.com:2222/srv/www";
        assert_eq!(shorten(url, budget(100)), url);
        assert_eq!(shorten(url, budget(12)), "…/srv/www");
        assert_eq!(shorten(url, budget(2)), "…/www");
        assert_eq!(shorten("sftp://host", budget(2)), "sftp://host");
    }
}
