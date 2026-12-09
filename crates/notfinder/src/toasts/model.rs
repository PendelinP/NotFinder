//! The state behind the notice and error toasts (spec 14 "Toasts"), free of
//! GPUI so its rules can be tested: one toast per kind, a new one replaces
//! the old one in place, timed notices hide after [`AUTO_HIDE`] unless the
//! pointer rests on them, and closing fades a toast out over [`FADE`].
//!
//! Timers are handed out as [`Timer`]s: the view sleeps for the duration and
//! then calls [`Toasts::fire`] with the ticket. A ticket that a newer change
//! has superseded does nothing, so an old auto-hide can never hide a newer
//! notice.

use std::time::Duration;

use gpui::SharedString;

/// How long a timed notice stays.
pub const AUTO_HIDE: Duration = Duration::from_secs(6);
/// How long a closing toast takes to fade out.
pub const FADE: Duration = Duration::from_millis(150);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ticket(u64);

/// A timer the view must start: call [`Toasts::fire`] with `ticket` after
/// `after`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timer {
    pub ticket: Ticket,
    pub after: Duration,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub message: SharedString,
    /// Sticky notices stay until replaced; errors are always sticky.
    pub sticky: bool,
    /// Fading out; removed when its fade timer fires.
    pub leaving: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Slot {
    Notice,
    Error,
}

#[derive(Default)]
pub struct Toasts {
    notice: Option<Card>,
    error: Option<Card>,
    /// The pointer rests on the notice toast: its auto-hide is paused.
    hovered: bool,
    notice_timer: Option<Ticket>,
    error_timer: Option<Ticket>,
    next_ticket: u64,
}

impl Toasts {
    pub fn notice(&self) -> Option<&Card> {
        self.notice.as_ref()
    }

    pub fn error(&self) -> Option<&Card> {
        self.error.as_ref()
    }

    /// Show a notice, replacing the current one. Returns the auto-hide timer
    /// for a timed notice (none while the pointer rests on the toast).
    pub fn show_notice(&mut self, message: SharedString, sticky: bool) -> Option<Timer> {
        self.notice = Some(Card {
            message,
            sticky,
            leaving: false,
        });
        self.notice_timer = None;
        self.auto_hide()
    }

    /// Show an error, replacing the current one. Errors never hide by
    /// themselves.
    pub fn show_error(&mut self, message: SharedString) {
        self.error = Some(Card {
            message,
            sticky: true,
            leaving: false,
        });
        self.error_timer = None;
    }

    /// The pointer entered or left the notice toast. Entering pauses the
    /// auto-hide; leaving restarts it from the full [`AUTO_HIDE`].
    pub fn set_hovered(&mut self, hovered: bool) -> Option<Timer> {
        if self.hovered == hovered {
            return None;
        }
        self.hovered = hovered;
        if hovered {
            if self.notice.as_ref().is_some_and(|n| !n.leaving) {
                self.notice_timer = None;
            }
            None
        } else {
            self.auto_hide()
        }
    }

    /// ✕ on the notice toast: fade it out.
    pub fn close_notice(&mut self) -> Option<Timer> {
        self.leave(Slot::Notice)
    }

    /// ✕ on the error toast: fade it out.
    pub fn close_error(&mut self) -> Option<Timer> {
        self.leave(Slot::Error)
    }

    /// Hide the notice at once, without a fade (its owner is done with it).
    pub fn clear_notice(&mut self) {
        self.notice = None;
        self.notice_timer = None;
        self.hovered = false;
    }

    /// A timer ran out. Stale tickets are ignored. Returns the fade timer
    /// when an auto-hide starts fading the notice out.
    pub fn fire(&mut self, ticket: Ticket) -> Option<Timer> {
        if self.notice_timer == Some(ticket) {
            self.notice_timer = None;
            if self.notice.as_ref().is_some_and(|n| n.leaving) {
                self.clear_notice();
                return None;
            }
            return self.leave(Slot::Notice);
        }
        if self.error_timer == Some(ticket) {
            self.error_timer = None;
            if self.error.as_ref().is_some_and(|e| e.leaving) {
                self.error = None;
            }
        }
        None
    }

    fn auto_hide(&mut self) -> Option<Timer> {
        let timed = self
            .notice
            .as_ref()
            .is_some_and(|n| !n.sticky && !n.leaving);
        if !timed || self.hovered {
            return None;
        }
        let timer = self.timer(AUTO_HIDE);
        self.notice_timer = Some(timer.ticket);
        Some(timer)
    }

    fn leave(&mut self, slot: Slot) -> Option<Timer> {
        let card = match slot {
            Slot::Notice => self.notice.as_mut(),
            Slot::Error => self.error.as_mut(),
        }?;
        if card.leaving {
            return None;
        }
        card.leaving = true;
        let timer = self.timer(FADE);
        match slot {
            Slot::Notice => self.notice_timer = Some(timer.ticket),
            Slot::Error => self.error_timer = Some(timer.ticket),
        }
        Some(timer)
    }

    fn timer(&mut self, after: Duration) -> Timer {
        self.next_ticket += 1;
        Timer {
            ticket: Ticket(self.next_ticket),
            after,
        }
    }
}

#[cfg(test)]
#[path = "model_tests.rs"]
mod tests;
