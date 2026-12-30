//! Finder tags in the app (spec 40 F38): which tags there are to choose
//! from, and which ones files have. The rules and the storage are in
//! `nf_core::tags`; the commands in `workspace/file_ops_tags.rs`.
//!
//! The user's own tags come from Spotlight. It is asked in the background
//! at startup, and again when a menu opens and the last answer is old; the
//! menu shows the latest answer and never waits.
//!
//! iCloud Drive turns the colours on its files gray. For those, `nf_core`
//! asks Finder; for tags Finder doesn't know, this module tells the
//! colours: from files that still have them, and from the preferences.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use gpui::{App, Global};
use nf_core::tags::{self, Choices, ColorNames, Tag};

/// An answer from Spotlight is good for this long.
const RESCAN_AFTER: Duration = Duration::from_secs(60);
/// The menu waits this long for the targets' tags (many items, or a slow
/// network drive); without them it opens without ticks.
const READ_BUDGET: Duration = Duration::from_millis(150);

#[derive(Default)]
struct TagsState {
    /// The tags on this Mac's files, the most used first.
    scanned: Vec<Tag>,
    /// Added since NotFinder started; Spotlight may not know them yet.
    added: Vec<Tag>,
    last_scan: Option<Instant>,
    scanning: bool,
}

impl Global for TagsState {}

/// Set anew when the colours of more tags are known: listings with gray
/// ones then read them again.
pub struct ColorsKnown;

impl Global for ColorsKnown {}

pub fn init(cx: &mut App) {
    cx.set_global(TagsState::default());
    // Listings name the tag of a file that has only a colour label.
    tags::set_names_source(color_names);
    tags::set_finder_colors(nf_macos::finder::tag_color);
    update_known_colors(cx);
    scan(cx);
    // The filter compares with the names while the user types `tag:`.
    cx.background_executor()
        .spawn(async { ColorNames::of_this_mac() })
        .detach();
}

/// Pass on the colours of the tags in use and of those added in NotFinder,
/// which count more.
fn update_known_colors(cx: &mut App) {
    let added: Vec<Tag> = crate::prefs::prefs(cx).tags.remembered().collect();
    let in_use = &cx.global::<TagsState>().scanned;
    if tags::set_known_colors(in_use.iter().chain(&added)) {
        cx.set_global(ColorsKnown);
    }
}

fn scan(cx: &mut App) {
    let state = cx.global_mut::<TagsState>();
    if state.scanning || state.last_scan.is_some_and(|t| t.elapsed() < RESCAN_AFTER) {
        return;
    }
    state.scanning = true;
    let files = cx
        .background_executor()
        .spawn(async { nf_search::tags::tagged_files().map(|files| tags::collect(&files)) });
    cx.spawn(async move |cx| {
        let found = files.await;
        cx.update(|cx| {
            let state = cx.global_mut::<TagsState>();
            state.scanning = false;
            state.last_scan = Some(Instant::now());
            match found {
                Ok(found) => {
                    state.scanned = found;
                    update_known_colors(cx);
                }
                Err(e) => log::warn!("can't ask Spotlight for the tags in use: {e}"),
            }
        })
        .ok();
    })
    .detach();
}

/// The tags known to be in use, the most used first.
pub fn in_use(cx: &mut App) -> Vec<Tag> {
    scan(cx);
    let state = cx.global::<TagsState>();
    let mut all = state.scanned.clone();
    for tag in &state.added {
        if !tags::has(&all, &tag.name) {
            all.push(tag.clone());
        }
    }
    all
}

/// Offer a tag that was just added from now on.
pub fn note_added(tag: &Tag, cx: &mut App) {
    let state = cx.global_mut::<TagsState>();
    if !tags::has(&state.added, &tag.name) {
        state.added.push(tag.clone());
    }
    crate::prefs::update(cx, |p| p.tags.remember(tag));
    update_known_colors(cx);
}

/// What Finder calls the colour tags on this Mac. Blocks briefly.
pub fn color_names() -> ColorNames {
    ColorNames::detect(
        &nf_macos::finder::favorite_tags(),
        &nf_macos::finder::preferred_languages(),
    )
}

/// What the Tags menu shows for its targets.
#[derive(Clone, Debug, Default)]
pub struct TagFacts {
    pub choices: Choices,
    /// Each target's tags; `None` if they couldn't be read in time.
    pub on_targets: Option<Vec<Vec<Tag>>>,
}

/// Gather the facts for a menu or the tag picker, with at most `max_own` of
/// the user's own tags besides those of the targets. Blocks: run it in the
/// background.
pub fn gather(targets: &[PathBuf], in_use: &[Tag], max_own: usize) -> TagFacts {
    let favorites = nf_macos::finder::favorite_tags();
    let names = ColorNames::detect(&favorites, &nf_macos::finder::preferred_languages());
    let on_targets = read_all(targets, &names, READ_BUDGET);
    TagFacts {
        choices: Choices::new(
            &names,
            &favorites,
            in_use,
            on_targets.as_deref().unwrap_or_default(),
            max_own,
        ),
        on_targets,
    }
}

/// The tags of every file, or `None` if one can't be read or the `budget` is
/// used up. One of zero reads nothing.
fn read_all(paths: &[PathBuf], names: &ColorNames, budget: Duration) -> Option<Vec<Vec<Tag>>> {
    let start = Instant::now();
    paths
        .iter()
        .map(|path| {
            if start.elapsed() >= budget {
                return None;
            }
            Some(tags::load(path).ok()?.tags(names))
        })
        .collect()
}

/// The colour of a tag's dot as 0xRRGGBB; `None` for a tag without one.
pub fn rgb(color: u8) -> Option<u32> {
    Some(match color {
        1 => 0x8E8E93,
        2 => 0x34C759,
        3 => 0xAF52DE,
        4 => 0x007AFF,
        5 => 0xFFCC00,
        6 => 0xFF3B30,
        7 => 0xFF9500,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_finder_colour_has_a_dot() {
        assert!(tags::COLOR_ORDER.iter().all(|&c| rgb(c).is_some()));
        assert_eq!(rgb(0), None);
    }

    #[test]
    fn unreadable_or_slow_targets_leave_the_ticks_out() {
        let dir = crate::scripts::testdir::TestDir::new("tags");
        let file = dir.path().join("a.txt");
        std::fs::write(&file, "x").unwrap();
        let names = ColorNames::default();
        let minute = Duration::from_secs(60);
        let read = |paths: &[PathBuf], budget| read_all(paths, &names, budget);
        assert_eq!(
            read(std::slice::from_ref(&file), minute),
            Some(vec![Vec::new()])
        );
        assert_eq!(read(&[file.clone(), dir.path().join("gone")], minute), None);
        assert_eq!(read(&[file], Duration::ZERO), None);
    }
}
