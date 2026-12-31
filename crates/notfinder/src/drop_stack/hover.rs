//! When the panel beside the folded Drop Stack opens and closes (spec 43,
//! "Folded"). Only the rules, so that they can be tested without a window:
//! `folded.rs` tells them where the pointer is and what else is going on.

use std::time::{Duration, Instant};

use gpui::{point, px, Bounds, Pixels, Point};

/// The pointer has to be on the line this long before the panel opens, so
/// that nothing opens when it only passes by.
pub const OPEN_AFTER: Duration = Duration::from_millis(250);
/// The panel closes when the pointer has been off it and the line this long.
pub const CLOSE_AFTER: Duration = Duration::from_millis(300);

/// Where the line and the panel are, in the window.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Layout {
    pub line: Bounds<Pixels>,
    /// `None` until it has been drawn.
    pub panel: Option<Bounds<Pixels>>,
}

impl Layout {
    /// Whether `at` is on the line, on the panel or in the gap between them.
    fn holds(&self, at: &Point<Pixels>) -> bool {
        if self.line.contains(at) {
            return true;
        }
        let Some(panel) = self.panel else {
            return false;
        };
        let beside_the_line = (self.line.top()..=self.line.bottom()).contains(&at.y);
        let in_the_gap = (self.line.right()..=panel.left()).contains(&at.x);
        panel.contains(at) || (beside_the_line && in_the_gap)
    }
}

/// What else decides, besides the pointer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Around {
    /// The section is folded and there is something on the stack.
    pub something_to_show: bool,
    /// Its window is the active one.
    pub active: bool,
    /// Something is being dragged, in the window or out of the stack.
    pub dragging: bool,
    /// A menu, a dialog or the palette is open in the window.
    pub overlay: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum State {
    #[default]
    Closed,
    /// The pointer came to the line, then.
    Waiting(Instant),
    Open(Option<Leaving>),
}

/// The pointer is on neither the line nor the panel.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Leaving {
    since: Instant,
    /// The nearest to the panel it has been meanwhile.
    nearest: Pixels,
}

#[derive(Debug, Default)]
pub struct Hover {
    state: State,
    /// Where the pointer is. `None`: outside the window.
    at: Option<Point<Pixels>>,
    /// It has to leave the line before the panel opens again.
    held_off: bool,
    /// The menu that is open is one of the panel's.
    menu: bool,
    /// Where the panel was when it was last looked at.
    panel: Option<Bounds<Pixels>>,
    /// Where it was before it got smaller under the pointer.
    was: Option<Bounds<Pixels>>,
}

impl Hover {
    pub fn is_open(&self) -> bool {
        matches!(self.state, State::Open(_))
    }

    /// When [`Hover::pass`] has something to do, unless the pointer moves.
    pub fn due(&self) -> Option<Instant> {
        match self.state {
            State::Waiting(since) => Some(since + OPEN_AFTER),
            State::Open(Some(leaving)) if !self.menu => Some(leaving.since + CLOSE_AFTER),
            _ => None,
        }
    }

    /// Time has passed.
    pub fn pass(&mut self, now: Instant) {
        if self.due().is_none_or(|due| now < due) {
            return;
        }
        self.state = match self.state {
            State::Waiting(_) => State::Open(None),
            _ => State::Closed,
        };
    }

    /// The pointer moved to `at`, with a button `pressed` or not.
    pub fn moved(
        &mut self,
        at: Option<Point<Pixels>>,
        pressed: bool,
        around: Around,
        layout: Layout,
        now: Instant,
    ) {
        self.at = at;
        if !self.on_line(layout) {
            self.held_off = false;
        }
        self.look(around, layout, now);
        if self.is_open() {
            return;
        }
        let ready = self.allowed(around) && !pressed && !self.held_off;
        match self.state {
            _ if !self.on_line(layout) => self.state = State::Closed,
            _ if !ready => self.close(layout),
            State::Closed => self.state = State::Waiting(now),
            _ => {}
        }
    }

    /// A button went down. On the line that is a click, which folds the
    /// section open, or a drag: neither has a use for the panel.
    pub fn pressed(&mut self, layout: Layout) {
        if !self.is_open() {
            self.close(layout);
        }
    }

    /// Something other than the pointer may have changed.
    pub fn look(&mut self, around: Around, layout: Layout, now: Instant) {
        self.menu &= around.overlay;
        if !self.allowed(around) {
            if self.state != State::Closed {
                self.close(layout);
            }
            return;
        }
        self.follow_panel(layout);
        if self.menu {
            self.state = State::Open(None);
            return;
        }
        let inside = self
            .at
            .is_some_and(|at| layout.holds(&at) || self.was.is_some_and(|was| was.contains(&at)));
        let State::Open(leaving) = &mut self.state else {
            return;
        };
        if inside {
            *leaving = None;
            return;
        }
        let distance = match (self.at, layout.panel) {
            (Some(at), Some(panel)) => distance(at, panel),
            _ => Pixels::MAX,
        };
        // On its way to the panel it has all the time it needs.
        if leaving.is_none_or(|leaving| distance < leaving.nearest) {
            *leaving = Some(Leaving {
                since: now,
                nearest: distance,
            });
        }
    }

    /// Close it now. If the pointer is on the line, it doesn't open again
    /// before the pointer has left and come back.
    pub fn close(&mut self, layout: Layout) {
        self.state = State::Closed;
        self.menu = false;
        self.was = None;
        self.panel = None;
        self.held_off = self.on_line(layout);
    }

    /// One of the panel's menus opened: the panel stays while it is open.
    pub fn menu_opened(&mut self) {
        self.menu = self.is_open();
    }

    fn allowed(&self, around: Around) -> bool {
        around.something_to_show
            && around.active
            && !around.dragging
            && (!around.overlay || self.menu)
    }

    fn on_line(&self, layout: Layout) -> bool {
        self.at.is_some_and(|at| layout.line.contains(&at))
    }

    /// Taking a group off makes the panel smaller, maybe away from under
    /// the pointer. The place it had counts until the pointer is back on it.
    fn follow_panel(&mut self, layout: Layout) {
        let Some(at) = self.at.filter(|at| !layout.holds(at)) else {
            self.was = None;
            self.panel = layout.panel;
            return;
        };
        if self.panel != layout.panel {
            self.was = self.panel.filter(|panel| panel.contains(&at)).or(self.was);
            self.panel = layout.panel;
        }
    }
}

/// How far `at` is from the nearest edge of `bounds`, 0 inside it.
fn distance(at: Point<Pixels>, bounds: Bounds<Pixels>) -> Pixels {
    let zero = px(0.);
    let x = (bounds.left() - at.x).max(at.x - bounds.right()).max(zero);
    let y = (bounds.top() - at.y).max(at.y - bounds.bottom()).max(zero);
    px(point(x, y).magnitude() as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The window of the mockups: the line at the bottom of a 220 px
    /// sidebar, the panel 8 px beside it, their lower edges about level.
    fn layout() -> Layout {
        Layout {
            line: bounds(0., 678., 220., 38.),
            panel: Some(bounds(228., 494., 290., 216.)),
        }
    }

    fn bounds(x: f32, y: f32, width: f32, height: f32) -> Bounds<Pixels> {
        Bounds::from_corners(point(px(x), px(y)), point(px(x + width), px(y + height)))
    }

    const ON_LINE: (f32, f32) = (110., 695.);
    const ON_PANEL: (f32, f32) = (300., 600.);
    const IN_SIDEBAR: (f32, f32) = (110., 400.);
    const IN_FILES: (f32, f32) = (800., 300.);

    const USUAL: Around = Around {
        something_to_show: true,
        active: true,
        dragging: false,
        overlay: false,
    };

    /// A pointer and a clock.
    struct Desk {
        hover: Hover,
        layout: Layout,
        around: Around,
        now: Instant,
    }

    impl Desk {
        fn new() -> Self {
            Desk {
                hover: Hover::default(),
                layout: layout(),
                around: USUAL,
                now: Instant::now(),
            }
        }

        /// The panel is open and the pointer still on the line.
        fn open() -> Self {
            let mut desk = Desk::new();
            desk.to(ON_LINE).wait(OPEN_AFTER.as_millis() as u64);
            assert!(desk.is_open());
            desk
        }

        fn at(&mut self, at: Option<(f32, f32)>, pressed: bool) -> &mut Self {
            let at = at.map(|(x, y)| point(px(x), px(y)));
            self.hover
                .moved(at, pressed, self.around, self.layout, self.now);
            self
        }

        fn to(&mut self, at: (f32, f32)) -> &mut Self {
            self.at(Some(at), false)
        }

        /// Move in a straight line, `ms` long.
        fn travel(&mut self, from: (f32, f32), to: (f32, f32), ms: u64) -> &mut Self {
            let steps = ms / 10;
            for step in 1..=steps {
                let part = step as f32 / steps as f32;
                let along = |from: f32, to: f32| from + (to - from) * part;
                self.wait(10).to((along(from.0, to.0), along(from.1, to.1)));
            }
            self
        }

        /// Time passes, as the timer sees it.
        fn wait(&mut self, ms: u64) -> &mut Self {
            let end = self.now + Duration::from_millis(ms);
            while let Some(due) = self.hover.due().filter(|due| *due <= end) {
                self.now = due.max(self.now);
                self.hover.pass(self.now);
            }
            self.now = end;
            self
        }

        fn around(&mut self, around: Around) -> &mut Self {
            self.around = around;
            self.hover.look(around, self.layout, self.now);
            self
        }

        fn is_open(&self) -> bool {
            self.hover.is_open()
        }
    }

    #[test]
    fn it_opens_after_a_moment_on_the_line() {
        let mut desk = Desk::new();
        assert!(!desk.to(ON_LINE).wait(249).is_open());
        assert!(desk.wait(1).is_open());
    }

    #[test]
    fn moving_along_the_line_doesnt_start_the_wait_again() {
        let mut desk = Desk::new();
        desk.to((20., 695.));
        assert!(desk.travel((20., 695.), (200., 695.), 250).is_open());
    }

    #[test]
    fn passing_by_opens_nothing() {
        let mut desk = Desk::new();
        // From the sidebar down to the Dock, slowly.
        desk.travel((110., 600.), (110., 739.), 600);
        assert!(!desk.at(None, false).wait(1000).is_open());
        // And a wait that was cut short doesn't count for the next one.
        desk.to(ON_LINE).wait(200).to(IN_SIDEBAR).wait(10);
        assert!(!desk.to(ON_LINE).wait(200).is_open());
    }

    #[test]
    fn it_closes_once_the_pointer_has_left_both() {
        for away in [Some(IN_SIDEBAR), Some(IN_FILES), None] {
            let mut desk = Desk::open();
            assert!(desk.at(away, false).wait(299).is_open());
            assert!(!desk.wait(1).is_open(), "{away:?}");
        }
        let mut desk = Desk::open();
        desk.to(ON_PANEL).wait(5000);
        assert!(desk.is_open());
        assert!(!desk.to(IN_FILES).wait(300).is_open());
    }

    #[test]
    fn slipping_off_for_a_moment_is_forgiven() {
        let mut desk = Desk::open();
        desk.to(IN_SIDEBAR).wait(200).to(ON_LINE).wait(5000);
        assert!(desk.is_open());
        desk.to(ON_PANEL).to(IN_FILES).wait(200).to(ON_PANEL);
        assert!(desk.wait(5000).is_open());
    }

    #[test]
    fn the_gap_belongs_to_the_panel() {
        let mut desk = Desk::open();
        assert!(desk.to((224., 695.)).wait(5000).is_open());
    }

    #[test]
    fn the_way_to_the_panel_may_be_slow_and_slanted() {
        // To the first group: over the sidebar, above the line. That takes
        // longer than the panel would wait for a pointer that is elsewhere.
        let mut desk = Desk::open();
        desk.travel(ON_LINE, (228., 520.), 1500);
        assert!(desk.is_open());
        assert!(desk.wait(5000).is_open());
    }

    #[test]
    fn stopping_on_the_way_closes_it() {
        let mut desk = Desk::open();
        desk.travel(ON_LINE, (170., 610.), 400);
        assert!(desk.is_open());
        assert!(!desk.wait(300).is_open());
    }

    #[test]
    fn moving_away_or_to_and_fro_closes_it() {
        // Up the sidebar: no nearer to the panel.
        let mut desk = Desk::open();
        assert!(!desk.travel(ON_LINE, (110., 400.), 700).is_open());
        // A trembling hand gets no nearer either.
        let mut desk = Desk::open();
        desk.to((150., 600.));
        for _ in 0..20 {
            desk.wait(10).to((149., 600.)).wait(10).to((150., 600.));
        }
        assert!(!desk.is_open());
    }

    #[test]
    fn nothing_opens_without_a_reason() {
        let cases = [
            Around {
                something_to_show: false,
                ..USUAL
            },
            Around {
                active: false,
                ..USUAL
            },
            Around {
                dragging: true,
                ..USUAL
            },
            Around {
                overlay: true,
                ..USUAL
            },
        ];
        for around in cases {
            let mut desk = Desk::new();
            desk.around(around).to(ON_LINE).wait(1000);
            assert!(!desk.is_open(), "{around:?}");
            // Nor when the reason comes while the pointer rests there.
            desk.around(USUAL).to(ON_LINE).wait(1000);
            assert!(!desk.is_open(), "{around:?}");
            desk.to(IN_SIDEBAR).to(ON_LINE).wait(1000);
            assert!(desk.is_open(), "{around:?}");
            // And an open panel closes at once.
            assert!(!desk.around(around).is_open(), "{around:?}");
        }
    }

    #[test]
    fn a_drag_across_the_line_opens_nothing() {
        let mut desk = Desk::new();
        desk.at(Some(IN_FILES), true).at(Some(ON_LINE), true);
        assert!(!desk.wait(1000).is_open());
        // The files were dropped there, and the hand still moves.
        assert!(!desk.to((112., 696.)).wait(1000).is_open());
    }

    #[test]
    fn a_click_on_the_line_is_no_wish_to_look() {
        // Folded with a click, or pressed before the panel opened.
        let mut desk = Desk::new();
        desk.to(ON_LINE).wait(100);
        desk.hover.pressed(desk.layout);
        assert!(!desk.wait(1000).to((111., 695.)).wait(1000).is_open());
        // Later it is.
        assert!(desk.to(IN_SIDEBAR).to(ON_LINE).wait(250).is_open());
    }

    #[test]
    fn a_press_in_the_panel_leaves_it_open() {
        let mut desk = Desk::open();
        desk.to(ON_PANEL);
        desk.hover.pressed(desk.layout);
        desk.at(Some((302., 601.)), true);
        assert!(desk.wait(1000).is_open());
    }

    #[test]
    fn closed_by_hand_it_waits_for_the_pointer_to_come_back() {
        // Esc, or a delivery that starts.
        let mut desk = Desk::open();
        desk.hover.close(desk.layout);
        assert!(!desk.is_open());
        assert!(!desk.to((115., 690.)).wait(1000).is_open());
        assert!(desk.to(IN_SIDEBAR).to(ON_LINE).wait(250).is_open());
        // From the panel, the line is a new try.
        desk.to(ON_PANEL);
        desk.hover.close(desk.layout);
        assert!(desk.to(ON_LINE).wait(250).is_open());
    }

    #[test]
    fn it_stays_while_a_menu_of_it_is_open() {
        let menu = Around {
            overlay: true,
            ..USUAL
        };
        let mut desk = Desk::open();
        desk.to(ON_PANEL).hover.menu_opened();
        desk.around(menu).to(IN_FILES).wait(5000);
        assert!(desk.is_open());
        // Then the pointer counts again, also when it doesn't move.
        assert!(desk.around(USUAL).wait(299).is_open());
        assert!(!desk.wait(1).is_open());

        let mut desk = Desk::open();
        desk.to(ON_PANEL).hover.menu_opened();
        desk.around(menu).wait(5000).around(USUAL).wait(5000);
        assert!(desk.is_open());
        // The palette isn't its menu.
        assert!(!desk.around(menu).is_open());
    }

    #[test]
    fn taking_off_the_first_group_keeps_it_open() {
        let mut desk = Desk::open();
        // On ✕ of the first group. The panel gets smaller from the top.
        desk.to((500., 530.));
        desk.layout.panel = Some(bounds(228., 550., 290., 160.));
        assert!(desk.around(USUAL).wait(5000).is_open());
        // Again, and still on the place it had at first.
        desk.layout.panel = Some(bounds(228., 590., 290., 120.));
        assert!(desk.around(USUAL).to((498., 532.)).wait(5000).is_open());
        // Once it was back on the panel, the usual counts.
        desk.to((490., 650.)).to((490., 532.));
        assert!(!desk.wait(300).is_open());
    }

    #[test]
    fn distances() {
        let panel = bounds(100., 100., 50., 50.);
        let from = |x, y| f32::from(distance(point(px(x), px(y)), panel));
        assert_eq!(from(120., 120.), 0.);
        assert_eq!(from(90., 120.), 10.);
        assert_eq!(from(120., 170.), 20.);
        assert_eq!(from(97., 96.), 5.);
    }
}
