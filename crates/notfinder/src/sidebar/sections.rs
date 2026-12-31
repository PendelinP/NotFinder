//! The order of the sidebar's sections (spec 40 F40), remembered as
//! `sidebar.section_order`: the user drags a section by its header, the way
//! rows are dragged (`reorder.rs`). Near the top or bottom edge the sidebar
//! scrolls along, since its sections are often taller than the window.

use std::time::Duration;

use gpui::{point, px, Context};

use super::order::{moved, ordered};
use super::reorder::{Reorder, Reorderable};
use super::tree::THIS_MAC;
use super::{header, Sidebar};
use crate::listing::autoscroll_step;
use crate::prefs::SidebarPrefs;

/// The ids of the sections in their default order, the "Combined sidebar
/// order" of spec 40. The Waterfall tree isn't one of them: it always comes
/// last.
pub const SECTIONS: [&str; 11] = [
    "favorites",
    "devices",
    "bookmarks",
    "groups",
    "recents",
    "saved_searches",
    "smart_folders",
    "cloud",
    THIS_MAC,
    "servers",
    "network",
];

const SCROLL_TICK: Duration = Duration::from_millis(16);

/// The ids of all sections, shown or not, top to bottom.
pub fn section_order(prefs: &SidebarPrefs) -> Vec<&'static str> {
    ordered(&SECTIONS, &prefs.section_order)
}

impl Reorderable for Sidebar {
    type Key = &'static str;

    const GAP: f32 = 0.0;
    const LEAD: f32 = header::SPACE_ABOVE;

    fn reorder(&mut self) -> &mut Reorder<&'static str> {
        &mut self.reorder
    }

    fn dropped(
        &mut self,
        id: &'static str,
        edge: usize,
        shown: &[&'static str],
        cx: &mut Context<Self>,
    ) {
        let saved = &crate::prefs::prefs(cx).sidebar.section_order;
        let order = moved(&SECTIONS, saved, shown, id, edge);
        crate::prefs::update(cx, move |p| p.sidebar.section_order = order);
    }
}

impl Sidebar {
    /// While a section is dragged, or files are: keep looking whether the
    /// pointer is near an edge.
    pub(super) fn follow_drag(&mut self, cx: &mut Context<Self>) {
        if self.dragging_at(cx).is_none() {
            self.drag_scroll = None;
        } else if self.drag_scroll.is_none() {
            self.drag_scroll = Some(cx.spawn(async move |this, cx| loop {
                cx.background_executor().timer(SCROLL_TICK).await;
                if this
                    .update(cx, |this, cx| this.drag_scroll_tick(cx))
                    .is_err()
                {
                    break;
                }
            }));
        }
    }

    fn drag_scroll_tick(&mut self, cx: &mut Context<Self>) {
        let Some(pointer) = self.dragging_at(cx) else {
            return;
        };
        let (view, offset) = (self.scroll.bounds(), self.scroll.offset());
        if pointer.x < view.left() || pointer.x > view.right() {
            return;
        }
        let step = scroll_step(
            self.files_at.is_some(),
            f32::from(pointer.y),
            f32::from(view.top()),
            f32::from(view.bottom()),
        );
        let max = self.scroll.max_offset().height;
        let y = (offset.y - px(step)).max(-max).min(px(0.));
        if y != offset.y {
            self.scroll.set_offset(point(offset.x, y));
            cx.notify();
        }
    }
}

/// How far to scroll the sections, shown from `top` to `bottom`, for a
/// pointer at `y` that drags `files` or a section. Files below them are on the
/// Drop Stack, where nothing above should move. Half the speed of the file
/// list: there is less to scroll. Pure.
fn scroll_step(files: bool, y: f32, top: f32, bottom: f32) -> f32 {
    if files && y > bottom {
        return 0.;
    }
    0.5 * autoscroll_step(y, top, bottom)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prefs(order: &[&str]) -> SidebarPrefs {
        SidebarPrefs {
            section_order: order.iter().map(|id| id.to_string()).collect(),
            ..SidebarPrefs::default()
        }
    }

    #[test]
    fn bookmarks_can_go_above_favorites() {
        assert_eq!(section_order(&prefs(&[])), SECTIONS);
        // Without groups, saved searches, cloud drives and This Mac.
        let shown = ["favorites", "devices", "bookmarks", "recents", "servers"];
        let order = moved(&SECTIONS, &[], &shown, "bookmarks", 0);
        let prefs = SidebarPrefs {
            section_order: order,
            ..SidebarPrefs::default()
        };
        let order = section_order(&prefs);
        assert_eq!(order[..4], ["bookmarks", "favorites", "devices", "groups"]);
        // The hidden ones keep their places.
        assert_eq!(order[4..], SECTIONS[4..]);
    }

    #[test]
    fn a_section_the_order_does_not_know_comes_last() {
        let order = section_order(&prefs(&["network", "someday", "cloud"]));
        assert_eq!(order[..3], ["network", "cloud", "favorites"]);
        assert_eq!(order.len(), SECTIONS.len());
    }

    #[test]
    fn files_on_the_drop_stack_do_not_scroll_the_sections() {
        // The sections end at 400, the stack is below them.
        let step = |files, y| scroll_step(files, y, 40., 400.);
        assert_eq!(step(true, 401.), 0.);
        assert_eq!(step(true, 520.), 0.);
        // Near the edges they still scroll, and a section scrolls from below.
        assert!(step(true, 395.) > 0.);
        assert!(step(true, 45.) < 0.);
        assert!(step(false, 520.) > 0.);
        assert_eq!(step(true, 200.), 0.);
    }
}
