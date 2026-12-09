//! The state behind the notice and error toasts (spec 14 "Toasts"), free of
//! GPUI so its rules can be tested: one toast per kind, a new one replaces
//! the old one in place, timed notices hide after [`AUTO_HIDE`] unless the
//! pointer rests on them, and closing fades a toast out over [`FADE`].
//!
//! Every shown notice and error gets a [`ToastId`]. Its owner uses the id to
//! update a sticky notice's text or to take down its own toast, so it never
//! takes down someone else's, and a sticky notice closed with ✕ stays closed
//! through its progress updates.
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

/// Names one shown notice or error, for its owner. Later toasts get
/// larger ids.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ToastId(u64);

/// The latest progress text of a sticky notice that another notice has
/// replaced.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Waiting {
    id: ToastId,
    message: SharedString,
}

/// A timer the view must start: call [`Toasts::fire`] with `ticket` after
/// `after`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Timer {
    pub ticket: Ticket,
    pub after: Duration,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub id: ToastId,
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
    /// The pointer rests on the error toast: it shows its whole message.
    error_hovered: bool,
    /// A sticky notice the user closed with ✕: its progress updates stay
    /// hidden.
    closed_sticky: Option<ToastId>,
    /// Progress for a sticky notice that another notice has replaced: it
    /// shows again once that notice is gone.
    waiting: Option<Waiting>,
    /// The most recently shown sticky notice. An older one has been
    /// superseded: its progress no longer comes back.
    newest_sticky: Option<ToastId>,
    notice_timer: Option<Ticket>,
    error_timer: Option<Ticket>,
    /// Source of both toast ids and timer tickets (one counter, so no two
    /// are ever equal).
    next_serial: u64,
}

impl Toasts {
    pub fn notice(&self) -> Option<&Card> {
        self.notice.as_ref()
    }

    pub fn error(&self) -> Option<&Card> {
        self.error.as_ref()
    }

    /// Whether the error toast shows its whole message instead of the
    /// first lines.
    pub fn error_expanded(&self) -> bool {
        self.error_hovered
    }

    /// Show a new notice, replacing the current one. Returns the auto-hide
    /// timer for a timed notice (none while the pointer rests on the toast).
    pub fn show_notice(&mut self, message: SharedString, sticky: bool) -> Option<Timer> {
        let id = self.id();
        self.waiting = None;
        if sticky {
            self.newest_sticky = Some(id);
        }
        self.put_notice(id, message, sticky)
    }

    /// New text for the sticky notice `id`: swapped in place while it
    /// shows, kept until another notice that replaced it is gone, and
    /// ignored once the user closed it.
    pub fn update_sticky(&mut self, id: ToastId, message: SharedString) -> Option<Timer> {
        if self.closed_sticky == Some(id) {
            return None;
        }
        match self.notice.as_mut() {
            Some(card) if card.id == id && !card.leaving => {
                card.message = message;
                None
            }
            _ if self.newest_sticky.is_some_and(|newest| newest > id) => None,
            // Another notice is up: don't cut it short.
            Some(card) if !card.leaving => {
                self.waiting = Some(Waiting { id, message });
                None
            }
            _ => self.put_notice(id, message, true),
        }
    }

    /// The owner of the sticky notice `id` is done with it: fade it out if
    /// it still shows.
    pub fn clear_sticky(&mut self, id: ToastId) -> Option<Timer> {
        if self.closed_sticky == Some(id) {
            self.closed_sticky = None;
        }
        if self.waiting.as_ref().is_some_and(|w| w.id == id) {
            self.waiting = None;
        }
        if self.notice.as_ref().is_some_and(|n| n.id == id) {
            return self.leave(Slot::Notice);
        }
        None
    }

    /// Show an error, replacing the current one. Errors never hide by
    /// themselves.
    pub fn show_error(&mut self, message: SharedString) -> ToastId {
        let id = self.id();
        if self.error.as_ref().is_none_or(|e| e.leaving) {
            self.error_hovered = false;
        }
        self.error = Some(Card {
            id,
            message,
            sticky: true,
            leaving: false,
        });
        self.error_timer = None;
        id
    }

    /// The owner of error `id` no longer needs it: fade it out if it still
    /// shows.
    pub fn dismiss_error(&mut self, id: ToastId) -> Option<Timer> {
        if self.error.as_ref().is_some_and(|e| e.id == id) {
            return self.leave(Slot::Error);
        }
        None
    }

    /// The pointer entered or left the notice toast. Entering pauses the
    /// auto-hide; leaving restarts it from the full [`AUTO_HIDE`].
    pub fn set_hovered(&mut self, hovered: bool) -> Option<Timer> {
        if self.hovered == hovered {
            return None;
        }
        if hovered {
            // A stray event for a card that is gone or going.
            if self.notice.as_ref().is_none_or(|n| n.leaving) {
                return None;
            }
            self.hovered = true;
            self.notice_timer = None;
            None
        } else {
            self.hovered = false;
            self.auto_hide()
        }
    }

    /// The pointer entered or left the error toast.
    pub fn set_error_hovered(&mut self, hovered: bool) {
        self.error_hovered = hovered && self.error.as_ref().is_some_and(|e| !e.leaving);
    }

    /// ✕ on the notice toast: fade it out. A closed sticky notice stays
    /// closed through its progress updates.
    pub fn close_notice(&mut self) -> Option<Timer> {
        if let Some(card) = self.notice.as_ref().filter(|n| n.sticky) {
            self.closed_sticky = Some(card.id);
        }
        self.leave(Slot::Notice)
    }

    /// ✕ on the error toast: fade it out.
    pub fn close_error(&mut self) -> Option<Timer> {
        self.leave(Slot::Error)
    }

    /// A timer ran out. Stale tickets are ignored. Returns the fade timer
    /// when an auto-hide starts fading the notice out.
    pub fn fire(&mut self, ticket: Ticket) -> Option<Timer> {
        if self.notice_timer == Some(ticket) {
            self.notice_timer = None;
            if self.notice.as_ref().is_some_and(|n| n.leaving) {
                self.remove_notice();
                // Progress that waited for this notice shows now.
                let waiting = self.waiting.take()?;
                if self.closed_sticky == Some(waiting.id) {
                    return None;
                }
                return self.put_notice(waiting.id, waiting.message, true);
            }
            return self.leave(Slot::Notice);
        }
        if self.error_timer == Some(ticket) {
            self.error_timer = None;
            if self.error.as_ref().is_some_and(|e| e.leaving) {
                self.error = None;
                self.error_hovered = false;
            }
        }
        None
    }

    fn put_notice(&mut self, id: ToastId, message: SharedString, sticky: bool) -> Option<Timer> {
        // A card that is gone or going is a new element on screen: the
        // pointer may never send it a "left" event.
        if self.notice.as_ref().is_none_or(|n| n.leaving) {
            self.hovered = false;
        }
        if self.waiting.as_ref().is_some_and(|w| w.id == id) {
            self.waiting = None;
        }
        self.notice = Some(Card {
            id,
            message,
            sticky,
            leaving: false,
        });
        self.notice_timer = None;
        self.auto_hide()
    }

    /// Remove the notice at once (its fade has finished).
    fn remove_notice(&mut self) {
        self.notice = None;
        self.notice_timer = None;
        self.hovered = false;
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
            Slot::Error => {
                self.error_timer = Some(timer.ticket);
                self.error_hovered = false;
            }
        }
        Some(timer)
    }

    fn id(&mut self) -> ToastId {
        self.next_serial += 1;
        ToastId(self.next_serial)
    }

    fn timer(&mut self, after: Duration) -> Timer {
        self.next_serial += 1;
        Timer {
            ticket: Ticket(self.next_serial),
            after,
        }
    }
}

#[cfg(test)]
#[path = "model_tests.rs"]
mod tests;
