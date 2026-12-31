//! Compare Folders (spec 44, issue #52): the folders of the two panes next
//! to each other, with a column of results between them. The left one is
//! the master, the right one the copy. Comparing only reads.
//!
//! Files:
//! * `rows.rs`: which items are next to each other, the totals, and what
//!   the button selects (pure)
//! * `reading.rs`: reading a folder off the main thread, with progress and
//!   Stop
//! * `labels.rs`, `colors.rs`: the words and colors of the results
//! * `middle.rs`: the column between the lists
//! * `strip.rs`: the line above each list (Master, Copy, the button)
//! * `bar.rs`: the totals below the lists
//! * `gap.rs`: the hatched gaps in the lists
//! * `scroll.rs`: the three lists scroll as one
//!
//! The logic without a UI is in `nf_core::compare`. The lists stay ordinary
//! listings; `listing/compared.rs` is their side of it. The window owns one
//! [`Comparison`] and decides when it starts, pauses and ends
//! (`workspace/compare.rs`).

pub mod bar;
mod colors;
pub mod gap;
mod labels;
mod middle;
mod reading;
mod rows;
mod scroll;
pub mod strip;

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui::{
    App, AppContext, Context, Entity, EventEmitter, Pixels, Subscription, Task,
    UniformListScrollHandle,
};
use nf_core::compare::{Side, Unfinished};
use nf_core::{ListError, SortKey, SortSpec};
use nf_i18n::tf;

use crate::listing::{CompareRequest, ComparedRows, Instead, Listing, ListingEvent};
use crate::notices::{self, ToastId};
use crate::pane::tab::Tab;
pub use middle::{scroll_watch, HEADER_HEIGHT};
use reading::Job;
use rows::{Arranged, Arrangement, List};
use scroll::Together;

/// More items than this are arranged on a background thread.
const SYNC_LIMIT: usize = 5_000;
/// How long Stop waits for the items read so far. A drive that doesn't
/// answer never brings them.
const STOP_WAIT: Duration = Duration::from_millis(500);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// The left folder: how it should be.
    Master,
    /// The right folder.
    Copy,
}

impl Role {
    fn index(self) -> usize {
        self as usize
    }
}

/// What the window has to do.
pub enum ComparisonEvent {
    /// Both are the same folder: there is nothing to compare.
    SameFolder,
    /// The user chose something in `listing` that compared folders don't
    /// have.
    EndWith {
        listing: Entity<Listing>,
        instead: Instead,
    },
}

/// One of the two folders.
struct OneSide {
    tab: Entity<Tab>,
    listing: Entity<Listing>,
    folder: PathBuf,
    /// The drive it is on. Outer `None`: not known yet, inner: this Mac.
    drive: Option<Option<String>>,
    /// What was read last.
    read: Option<Arc<Side>>,
    job: Option<Job>,
    /// It changed while it was being read: read it once more.
    again: bool,
}

pub struct Comparison {
    /// Master and copy.
    sides: [OneSide; 2],
    sort: SortSpec,
    only_differences: bool,
    /// Whether the inspector is beside the lists. They need the room, so a
    /// comparison starts without it, whatever the settings say.
    shows_inspector: bool,
    /// One of the panes shows something else for now.
    paused: bool,
    shown: Option<Arranged>,
    arrange_generation: u64,
    arrange_task: Option<Task<()>>,
    last_job: u64,
    /// The progress is being updated.
    ticking: bool,
    /// The results between the lists.
    middle: UniformListScrollHandle,
    middle_width: f32,
    /// Height of the bar in the last frame.
    bar_height: Rc<Cell<Pixels>>,
    together: Together,
    /// The error toast about a folder that couldn't be read.
    error: Option<ToastId>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<ComparisonEvent> for Comparison {}

impl Comparison {
    /// Compare the folders that two tabs show: the first is the master.
    /// `None` if one of them shows something else.
    pub fn start(tabs: [Entity<Tab>; 2], sort: SortSpec, cx: &mut App) -> Option<Entity<Self>> {
        let [master, copy] = tabs.map(|tab| OneSide::new(tab, cx));
        let sides = [master?, copy?];
        Some(cx.new(|cx| Comparison::new(sides, sort, cx)))
    }

    fn new(sides: [OneSide; 2], sort: SortSpec, cx: &mut Context<Self>) -> Self {
        let subscriptions = sides
            .iter()
            .map(|side| cx.subscribe(&side.listing, Self::on_listing_event))
            .collect();
        let mut comparison = Comparison {
            sides,
            sort: usable_sort(sort),
            only_differences: false,
            shows_inspector: false,
            paused: true,
            shown: None,
            arrange_generation: 0,
            arrange_task: None,
            last_job: 0,
            ticking: false,
            middle_width: middle::width_for(0.),
            bar_height: Default::default(),
            middle: UniformListScrollHandle::new(),
            together: Together::default(),
            error: None,
            _subscriptions: subscriptions,
        };
        comparison.find_drives(cx);
        comparison.watch_drives(cx);
        comparison.resume(cx);
        comparison
    }

    fn side(&self, role: Role) -> &OneSide {
        &self.sides[role.index()]
    }

    pub fn tab(&self, role: Role) -> &Entity<Tab> {
        &self.side(role).tab
    }

    pub fn folder(&self, role: Role) -> &Path {
        &self.side(role).folder
    }

    pub fn listing(&self, role: Role) -> &Entity<Listing> {
        &self.side(role).listing
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }

    /// Whether `role`'s tab still shows the folder that is compared.
    pub fn is_on_folder(&self, role: Role, cx: &App) -> bool {
        let side = self.side(role);
        let tab = side.tab.read(cx);
        tab.location().local_path() == Some(&side.folder) && tab.listing() == Some(&side.listing)
    }

    // --- Starting, pausing, ending ---

    /// Compare again after [`Comparison::pause`]: anything may have changed.
    pub fn resume(&mut self, cx: &mut Context<Self>) {
        if !std::mem::take(&mut self.paused) {
            return;
        }
        let (this, sort) = (cx.weak_entity(), self.sort);
        for (role, other) in [(Role::Master, Role::Copy), (Role::Copy, Role::Master)] {
            let (this, other) = (this.clone(), self.folder(other).to_path_buf());
            self.listing(role)
                .update(cx, |l, cx| l.enter_comparison(this, role, other, sort, cx));
        }
        self.read(0, cx);
        self.read(1, cx);
        cx.notify();
    }

    /// Give the lists back, for as long as a pane shows something else.
    pub fn pause(&mut self, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.paused, true) {
            return;
        }
        self.shown = None;
        self.arrange_generation += 1;
        self.arrange_task = None;
        self.dismiss_error(cx);
        for side in &mut self.sides {
            let behind = is_behind(side.job.is_some(), side.read.as_deref());
            side.job = None;
            side.again = false;
            side.read = None;
            side.listing
                .update(cx, |l, cx| l.leave_comparison(behind, cx));
        }
        cx.notify();
    }

    /// The master becomes the copy. The window has exchanged the two tabs.
    pub fn swap_sides(&mut self, cx: &mut Context<Self>) {
        self.sides.swap(0, 1);
        for (side, role) in self.sides.iter().zip([Role::Master, Role::Copy]) {
            side.listing.update(cx, |l, cx| l.set_role(role, cx));
        }
        self.shown = None;
        self.arrange(cx);
        cx.notify();
    }

    pub fn only_differences(&self) -> bool {
        self.only_differences
    }

    pub fn toggle_only_differences(&mut self, cx: &mut Context<Self>) {
        self.only_differences = !self.only_differences;
        self.arrange(cx);
        cx.notify();
    }

    pub fn shows_inspector(&self) -> bool {
        self.shows_inspector
    }

    /// For this comparison only: the settings stay as they are.
    pub fn set_shows_inspector(&mut self, shows: bool) {
        self.shows_inspector = shows;
    }

    /// How much of the window's bottom the bar takes: the toasts stay above
    /// it.
    pub fn bar_height(&self) -> Pixels {
        self.bar_height.get()
    }

    /// The master's items that bring the copy up to date.
    pub fn to_copy(&self) -> &[usize] {
        self.shown.as_ref().map_or(&[], |s| &s.to_copy.items)
    }

    fn on_listing_event(
        &mut self,
        listing: Entity<Listing>,
        event: &ListingEvent,
        cx: &mut Context<Self>,
    ) {
        let ListingEvent::Compare(request) = event else {
            return;
        };
        let Some(ix) = self.sides.iter().position(|s| s.listing == listing) else {
            return;
        };
        if self.paused {
            return;
        }
        match *request {
            CompareRequest::Read => self.read(ix, cx),
            // The user had enough of reading: changes from outside don't
            // start it again.
            CompareRequest::Changed if self.sides[ix].is_stopped() => {}
            CompareRequest::Changed => self.read(ix, cx),
            CompareRequest::Arrange => self.arrange(cx),
            CompareRequest::Sort(sort) => {
                self.sort = usable_sort(sort);
                self.arrange(cx);
                if self.shown.is_none() {
                    for side in &self.sides {
                        let sort = self.sort;
                        side.listing
                            .update(cx, |l, cx| l.set_compared_sort(sort, cx));
                    }
                }
            }
            CompareRequest::EndWith(instead) => {
                cx.emit(ComparisonEvent::EndWith { listing, instead })
            }
        }
    }

    // --- Showing what was read ---

    fn arrangement(&self, cx: &App) -> Arrangement {
        let prefs = &crate::prefs::prefs(cx).listing;
        let listings = [&self.sides[0].listing, &self.sides[1].listing].map(|l| l.read(cx));
        Arrangement {
            sort: self.sort,
            folders_first: prefs.folders_first,
            show_hidden: prefs.show_hidden_files,
            parent: listings.iter().all(|l| l.has_parent_row(cx)),
            only_differences: self.only_differences,
            filters: listings.map(|l| l.filter_spec()),
        }
    }

    /// What was read of a folder, with everything else that is known about
    /// its items.
    fn known(&self, ix: usize, cx: &mut Context<Self>) -> Option<Side> {
        let side = &self.sides[ix];
        let read = Side::clone(side.read.as_ref()?);
        let listing = side.listing.clone();
        Some(Side {
            entries: listing.update(cx, |l, cx| l.with_known_facts(read.entries, cx)),
            ..read
        })
    }

    /// Put the two folders next to each other, once both were read.
    fn arrange(&mut self, cx: &mut Context<Self>) {
        if self.sides.iter().any(|side| side.read.is_none()) {
            return;
        }
        let [Some(master), Some(copy)] = [0, 1].map(|ix| self.known(ix, cx)) else {
            return;
        };
        self.arrange_generation += 1;
        let generation = self.arrange_generation;
        let how = self.arrangement(cx);
        if master.entries.len() + copy.entries.len() <= SYNC_LIMIT {
            let arranged = rows::arrange(&master, &copy, &how);
            self.show(arranged, [master, copy], &how, cx);
            return;
        }
        let task = cx.background_executor().spawn(async move {
            let arranged = rows::arrange(&master, &copy, &how);
            (arranged, [master, copy], how)
        });
        self.arrange_task = Some(cx.spawn(async move |this, cx| {
            let (arranged, sides, how) = task.await;
            this.update(cx, |this, cx| {
                if this.arrange_generation == generation && !this.paused {
                    this.show(arranged, sides, &how, cx);
                }
            })
            .ok();
        }));
    }

    /// Show `known`, arranged as `how` says.
    fn show(
        &mut self,
        arranged: Arranged,
        known: [Side; 2],
        how: &Arrangement,
        cx: &mut Context<Self>,
    ) {
        let all_same = arranged.all_same();
        let filters_need_media = how.filters.iter().any(|filter| filter.needs_media());
        let lists = [&arranged.master, &arranged.copy];
        for ((side, list), known) in self.sides.iter().zip(lists).zip(known) {
            let List {
                order,
                rows,
                listed,
                ..
            } = list.clone();
            let rows = ComparedRows {
                entries: known.entries,
                order,
                rows,
                listed,
                hint: list.hint(all_same),
                filters_need_media,
            };
            let sort = self.sort;
            side.listing
                .update(cx, |l, cx| l.show_compared(rows, sort, cx));
        }
        self.shown = Some(arranged);
        self.tell_error(cx);
        cx.notify();
    }

    /// The error toast while a folder couldn't be read. It says that this
    /// doesn't mean "missing".
    fn tell_error(&mut self, cx: &mut Context<Self>) {
        let failed =
            self.sides
                .iter()
                .find_map(|side| match side.read.as_ref()?.unfinished.as_ref()? {
                    Unfinished::Failed(error) => Some((side, error)),
                    Unfinished::Stopped => None,
                });
        let Some((side, error)) = failed else {
            self.dismiss_error(cx);
            return;
        };
        if self.error.is_some() {
            return; // Said already.
        }
        let name = nf_core::entry::display_name(&side.folder);
        let reason = match (error, &side.drive) {
            // It probably isn't connected any more.
            (ListError::NotFound, Some(Some(drive))) => {
                tf!("“{name}” on “{drive}” can't be reached. Is the drive still connected?")
            }
            _ => error.message(&name),
        };
        let n = self.shown.as_ref().map_or(0, |s| s.not_compared);
        let text = match n {
            0 => reason,
            1 => tf!("{reason} 1 item couldn't be compared. That doesn't mean that it is missing."),
            _ => {
                let n = labels::number(n);
                tf!("{reason} {n} items couldn't be compared. That doesn't mean that they are missing.")
            }
        };
        self.error = Some(notices::show_owned_error(cx, text));
    }

    fn dismiss_error(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.error.take() {
            notices::dismiss_error(cx, id);
        }
    }

    fn scroll_handles(&self, cx: &App) -> [UniformListScrollHandle; 3] {
        let [master, copy] = [0, 1].map(|ix| self.sides[ix].listing.read(cx).scroll_handle());
        [master, self.middle.clone(), copy]
    }

    /// Bring the lists to one height. Called before the window is drawn.
    pub fn scroll_together(&mut self, cx: &App) {
        if !self.paused && self.shown.is_some() {
            let handles = self.scroll_handles(cx);
            self.together.align(&handles);
        }
    }

    /// Developer tool: the results from top to bottom, for logs and the
    /// smoke test.
    pub fn debug_state(&self) -> String {
        let Some(shown) = &self.shown else {
            return match self.paused {
                true => "paused".into(),
                false => "reading".into(),
            };
        };
        let folder = |role| nf_core::entry::display_name(self.folder(role));
        format!(
            "{} → {} {:?} hidden={} only_differences={} to_copy={} left_out={:?} results={:?}",
            folder(Role::Master),
            folder(Role::Copy),
            shown.totals,
            shown.hidden,
            self.only_differences,
            shown.to_copy.items.len(),
            shown.to_copy.left_out,
            shown.results.iter().take(12).collect::<Vec<_>>(),
        )
    }
}

impl OneSide {
    fn new(tab: Entity<Tab>, cx: &App) -> Option<Self> {
        let (listing, folder) = {
            let tab = tab.read(cx);
            (tab.listing()?.clone(), tab.location().local_path()?.into())
        };
        Some(OneSide {
            tab,
            listing,
            folder,
            drive: None,
            read: None,
            job: None,
            again: false,
        })
    }
}

impl OneSide {
    /// The user stopped reading it.
    fn is_stopped(&self) -> bool {
        if let Some(job) = &self.job {
            return job.stopped;
        }
        let unfinished = self.read.as_ref().and_then(|read| read.unfinished.as_ref());
        unfinished == Some(&Unfinished::Stopped)
    }
}

/// Whether the comparison has less of a folder than there is, or not its
/// latest state: it is being `read_now`, or `read` isn't all of it.
fn is_behind(read_now: bool, read: Option<&Side>) -> bool {
    read_now || read.is_none_or(|read| read.unfinished.is_some())
}

/// Search results have orders a folder doesn't have.
fn usable_sort(sort: SortSpec) -> SortSpec {
    match SortKey::ALL.contains(&sort.key) {
        true => sort,
        false => SortSpec::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Stop, then ✕: the list must not go on with half of the folder, or
    /// say that it is empty.
    #[test]
    fn a_list_reads_its_folder_again_unless_it_has_all_of_it() {
        let read = Side::complete(Vec::new());
        assert!(!is_behind(false, Some(&read)));
        // Something changed, and the comparison was about to look.
        assert!(is_behind(true, Some(&read)));
        let failed = Side::failed(ListError::NotFound);
        for unread in [Side::unread(Unfinished::Stopped), failed] {
            assert!(is_behind(false, Some(&unread)));
        }
        assert!(is_behind(false, None));
    }
}
