//! The cascade: how folders in the trees (spec 40 F01, waterfall) and whole
//! sections open and close (spec 13 "Opening and closing").
//!
//! Opening pushes everything below down while the rows arrive one after the
//! other from the left; closing is shorter and only folds. Clicking again
//! halfway turns around from where it is.
//!
//! [`Motions`] knows what is moving. [`Motions::start`] is only called for
//! clicks: what opens by itself, such as the open folder's ancestors, is
//! there at once, because the sidebar scrolls to it. To draw something that
//! folds, pass its rows through [`Motions::cascade`] and wrap them in
//! [`unfold`].

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{div, prelude::*, px, Div, Pixels, SharedString};

use crate::pane::split::ease_out;

/// Until everything below has moved out of the way, and back again.
const OPEN: Duration = Duration::from_millis(260);
const CLOSE: Duration = Duration::from_millis(140);
/// A row arrives this long after the one above it. From the eighth on they
/// come together, so a large folder doesn't take longer.
const STAGGER: Duration = Duration::from_millis(25);
const LAST_STEP: u32 = 7;
/// How long one row takes, and how far from the left it comes.
const ROW: Duration = Duration::from_millis(165);
const ROW_SHIFT: f32 = 14.0;
/// The triangle's quarter turn.
const TURN: Duration = Duration::from_millis(150);

/// Something that opens and closes.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Fold {
    /// A section, by the key its folded state is stored under.
    Section(SharedString),
    /// A folder in the tree of a section.
    Folder(SharedString, PathBuf),
}

impl Fold {
    pub fn section(key: &str) -> Fold {
        Fold::Section(key.to_string().into())
    }

    pub fn folder(section: &str, path: &Path) -> Fold {
        Fold::Folder(section.to_string().into(), path.to_path_buf())
    }
}

/// One opening or closing.
#[derive(Clone)]
pub struct Motion {
    open: bool,
    started: Instant,
    /// How much of the rows was shown and how far the triangle was turned
    /// at the start, both 0–1. Not 0 or 1 when it turned around halfway.
    shown: f32,
    turned: f32,
    /// When the rows began to arrive; `None` if they were all there.
    rows: Option<Instant>,
    /// The rows' full height, once they were drawn.
    height: Rc<Cell<Option<Pixels>>>,
}

fn progress(since: Instant, duration: Duration, now: Instant) -> f32 {
    let elapsed = now.saturating_duration_since(since);
    ease_out(elapsed.as_secs_f32() / duration.as_secs_f32())
}

impl Motion {
    /// `before`: the motion this one turns around.
    fn new(open: bool, before: Option<&Motion>, now: Instant) -> Motion {
        let rest = if open { 0.0 } else { 1.0 };
        Motion {
            open,
            started: now,
            shown: before.map_or(rest, |m| m.shown(now)),
            turned: before.map_or(rest, |m| m.turned(now)),
            rows: match before {
                Some(before) => before.rows,
                None => open.then_some(now),
            },
            height: before.map(|m| m.height.clone()).unwrap_or_default(),
        }
    }

    fn toward_end(&self, from: f32, duration: Duration, now: Instant) -> f32 {
        let to = if self.open { 1.0 } else { 0.0 };
        from + (to - from) * progress(self.started, duration, now)
    }

    /// The share of the rows' height that is shown.
    fn shown(&self, now: Instant) -> f32 {
        self.toward_end(self.shown, if self.open { OPEN } else { CLOSE }, now)
    }

    fn turned(&self, now: Instant) -> f32 {
        self.toward_end(self.turned, TURN, now)
    }

    /// How far the `index`th row has arrived, 0–1.
    fn arrived(&self, index: usize, now: Instant) -> f32 {
        let step = (index as u32).min(LAST_STEP);
        self.rows
            .map_or(1.0, |start| progress(start + STAGGER * step, ROW, now))
    }

    fn is_over(&self, now: Instant) -> bool {
        let end = if self.open {
            let rows = self.rows.map(|start| start + STAGGER * LAST_STEP + ROW);
            (self.started + OPEN.max(TURN)).max(rows.unwrap_or(self.started))
        } else {
            self.started + CLOSE.max(TURN)
        };
        now >= end
    }

    /// How far the triangle is turned now: 0 closed, 1 open.
    pub fn triangle(&self) -> f32 {
        self.turned(Instant::now())
    }
}

/// Everything in the sidebar that is opening or closing right now. Clones
/// share the same state.
#[derive(Clone, Default)]
pub struct Motions(Rc<RefCell<HashMap<Fold, Motion>>>);

impl Motions {
    /// The user opened or closed `fold`. With "Reduce motion" on in macOS
    /// it is there, or gone, at once.
    pub fn start(&self, fold: Fold, open: bool) {
        if nf_macos::workspace::reduce_motion() {
            self.stop(&fold);
        } else {
            self.start_at(fold, open, Instant::now());
        }
    }

    fn start_at(&self, fold: Fold, open: bool, now: Instant) {
        let mut motions = self.0.borrow_mut();
        motions.retain(|_, motion| !motion.is_over(now));
        let motion = Motion::new(open, motions.get(&fold), now);
        motions.insert(fold, motion);
    }

    /// `fold` is where it should be without moving there.
    pub fn stop(&self, fold: &Fold) {
        self.0.borrow_mut().remove(fold);
    }

    /// The motion of `fold` while it opens or closes. Something closed that
    /// has one still shows its rows.
    pub fn get(&self, fold: &Fold) -> Option<Motion> {
        self.get_at(fold, Instant::now())
    }

    fn get_at(&self, fold: &Fold, now: Instant) -> Option<Motion> {
        let motions = self.0.borrow();
        motions.get(fold).filter(|m| !m.is_over(now)).cloned()
    }

    pub fn any(&self) -> bool {
        let now = Instant::now();
        self.0.borrow().values().any(|m| !m.is_over(now))
    }

    /// The rows directly in `fold`, each where it is on its way in.
    pub fn cascade(&self, fold: &Fold, rows: impl IntoIterator<Item = Div>) -> Vec<Div> {
        let now = Instant::now();
        let motion = self.get_at(fold, now);
        rows.into_iter()
            .enumerate()
            .map(|(index, row)| match &motion {
                Some(motion) => {
                    let arrived = motion.arrived(index, now);
                    row.left(px((arrived - 1.0) * ROW_SHIFT)).opacity(arrived)
                }
                None => row,
            })
            .collect()
    }
}

/// `content`, cut off at the height it has reached in `motion`, which this
/// also keeps going.
pub fn unfold(motion: Option<Motion>, content: Div) -> Div {
    let Some(motion) = motion else {
        return content;
    };
    let shown = motion.shown(Instant::now());
    // Not drawn yet: when opening nothing shows, when closing everything.
    let height = match motion.height.get() {
        Some(height) => Some(height * shown),
        None => motion.open.then_some(px(0.)),
    };
    div()
        .flex()
        .flex_col()
        .flex_none()
        .overflow_hidden()
        .when_some(height, |d, height| d.h(height))
        .child(content.flex_none())
        .on_children_prepainted(move |content, window, _| {
            // Beyond the window nobody sees them move, and a folder with
            // hundreds of rows would race past.
            let height = content.first().map(|c| c.size.height);
            let limit = window.viewport_size().height;
            motion.height.set(height.map(|h| h.min(limit)));
            window.request_animation_frame();
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: Duration = Duration::from_millis(1);

    fn documents() -> Fold {
        Fold::folder("favorites", Path::new("/Users/me/Documents"))
    }

    #[test]
    fn rows_arrive_one_after_the_other() {
        let start = Instant::now();
        let motion = Motion::new(true, None, start);
        assert_eq!((motion.shown(start), motion.arrived(0, start)), (0.0, 0.0));
        let mid = start + 90 * MS;
        let arrived: Vec<f32> = (0..4).map(|row| motion.arrived(row, mid)).collect();
        assert!(arrived.windows(2).all(|w| w[0] > w[1]), "{arrived:?}");
        assert_eq!(motion.arrived(4, mid), 0.0);
        // A large folder takes no longer than one with eight rows.
        let late = start + 250 * MS;
        assert_eq!(motion.arrived(7, late), motion.arrived(400, late));
        assert!(!motion.is_over(start + 339 * MS));
        let end = start + 341 * MS;
        assert!(motion.is_over(end));
        assert_eq!((motion.shown(end), motion.arrived(400, end)), (1.0, 1.0));
    }

    #[test]
    fn closing_only_folds() {
        let start = Instant::now();
        let motion = Motion::new(false, None, start);
        assert_eq!(motion.shown(start), 1.0);
        assert_eq!(motion.arrived(3, start + 50 * MS), 1.0);
        assert!(motion.shown(start + 50 * MS) < 0.5);
        assert!(motion.is_over(start + 150 * MS));
        assert_eq!(motion.shown(start + 150 * MS), 0.0);
    }

    #[test]
    fn a_second_click_turns_around_without_a_jump() {
        let (motions, start) = (Motions::default(), Instant::now());
        motions.start_at(documents(), true, start);
        let mid = start + 60 * MS;
        let opening = motions.get_at(&documents(), mid).unwrap();
        motions.start_at(documents(), false, mid);
        let closing = motions.get_at(&documents(), mid).unwrap();
        assert_eq!(closing.shown(mid), opening.shown(mid));
        assert_eq!(closing.turned(mid), opening.turned(mid));
        assert_eq!(closing.arrived(2, mid), opening.arrived(2, mid));
        assert!(closing.shown(mid + 30 * MS) < closing.shown(mid));
        // And open again: rows that were there don't arrive once more.
        let settled = start + Duration::from_secs(2);
        motions.start_at(documents(), false, settled);
        motions.start_at(documents(), true, settled + 40 * MS);
        let again = motions.get_at(&documents(), settled + 40 * MS).unwrap();
        assert_eq!(again.arrived(5, settled + 40 * MS), 1.0);
        assert!(again.shown(settled + 40 * MS) > 0.0);
    }

    #[test]
    fn motions_end_by_themselves_and_are_kept_apart() {
        let (motions, start) = (Motions::default(), Instant::now());
        motions.start_at(documents(), true, start);
        motions.start_at(Fold::section("favorites"), false, start);
        let elsewhere = Fold::folder("this-mac", Path::new("/Users/me/Documents"));
        assert!(motions.get_at(&elsewhere, start).is_none());
        let later = start + 200 * MS;
        assert!(motions.get_at(&Fold::section("favorites"), later).is_none());
        assert!(motions.get_at(&documents(), later).is_some());
        motions.stop(&documents());
        assert!(motions.get_at(&documents(), later).is_none());
    }
}
