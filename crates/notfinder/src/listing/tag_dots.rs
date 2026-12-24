//! The coloured dots of an item's Finder tags beside its name (spec 40
//! F38), the same in every view: at most three, overlapping, the newest
//! tag's on the left and on top.

use gpui::{div, prelude::*, px, AnyElement, Hsla};
use nf_core::{tags, Entry};

use crate::theme::Colors;

const DOT: f32 = 8.0;
/// Keeps overlapping dots apart, and any dot visible on a selected row.
const RING: f32 = 1.0;
/// From one dot's left edge to the next one's.
const STEP: f32 = 5.0;
/// Between the dots and the name.
pub(super) const GAP: f32 = 5.0;

/// Width of `count` dots.
fn width(count: usize) -> f32 {
    match count {
        0 => 0.0,
        _ => DOT + 2.0 * RING + STEP * (count - 1) as f32,
    }
}

/// What the dots of `entry` take from the room for its name, the gap
/// included; nothing without any.
pub(super) fn room(entry: &Entry) -> f32 {
    match tags::dots(&entry.tags).len() {
        0 => 0.0,
        count => width(count) + GAP,
    }
}

/// The dots of `entry`, if it has any. `behind` is the color they lie on
/// while the item isn't selected.
pub(super) fn render(
    entry: &Entry,
    selected: bool,
    behind: Hsla,
    theme: &Colors,
) -> Option<AnyElement> {
    let colors = tags::dots(&entry.tags);
    if colors.is_empty() {
        return None;
    }
    let ring = match selected {
        true => Some(super::views::name_color(entry, true, theme)),
        false => (colors.len() > 1).then_some(behind),
    };
    let size = px(DOT + 2.0 * RING);
    let row = div()
        .flex_none()
        .relative()
        .w(px(width(colors.len())))
        .h(size);
    // From right to left: the newest is painted last, on top.
    let dots = colors.into_iter().enumerate().rev().map(|(i, color)| {
        div()
            .absolute()
            .top_0()
            .left(px(STEP * i as f32))
            .size(size)
            .p(px(RING))
            .rounded_full()
            .when_some(ring, |d, ring| d.bg(ring))
            .child(
                div()
                    .size(px(DOT))
                    .rounded_full()
                    .when_some(crate::tags::rgb(color), |d, rgb| d.bg(gpui::rgb(rgb))),
            )
    });
    Some(row.children(dots).into_any_element())
}

#[cfg(test)]
mod tests {
    use super::*;
    use nf_core::tags::Tag;

    #[test]
    fn dots_take_room_from_the_name_only_when_there_are_some() {
        let mut entry = Entry::synthetic("a.txt", false);
        assert_eq!(room(&entry), 0.0);
        entry.tags = vec![Tag::new("Later", 0)];
        assert_eq!(room(&entry), 0.0);
        entry.tags.push(Tag::new("Red", 6));
        assert_eq!(room(&entry), 10.0 + GAP);
        for color in [1, 2, 3, 4] {
            entry.tags.push(Tag::new(color.to_string(), color));
        }
        assert_eq!(room(&entry), 20.0 + GAP);
    }
}
