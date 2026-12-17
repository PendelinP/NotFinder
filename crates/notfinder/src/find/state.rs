//! One Find Files tab's search: its form and its job, shared by the tab's
//! location, its view and its results listing, so Back to the tab brings
//! both back. When the tab is closed (the last handle goes), its search
//! stops.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use nf_core::entry::Entry;
use nf_search::find::FindJob;

use super::form::{Form, ItemKind};

#[derive(Default)]
struct Shared {
    form: Mutex<Option<Form>>,
    job: Mutex<Option<Arc<FindJob>>>,
    loaded: Mutex<Loaded>,
    /// How many entries the list got last (Look for filters them).
    shown: AtomicUsize,
}

impl Drop for Shared {
    /// The tab is gone: a search still running stops.
    fn drop(&mut self) {
        if let Ok(Some(job)) = self.job.get_mut() {
            job.stop();
        }
    }
}

/// The entries of a running search's hits read so far, so each re-read
/// only `stat`s the new hits.
#[derive(Default)]
struct Loaded {
    job: Option<Arc<FindJob>>,
    /// Hits read into `entries`.
    seen: usize,
    entries: Vec<Entry>,
}

/// A Find Files search; equal only to itself (clones share it).
#[derive(Clone, Default)]
pub struct FindHandle(Arc<Shared>);

impl FindHandle {
    pub fn new(form: Form) -> FindHandle {
        let handle = FindHandle::default();
        handle.set_form(form);
        handle
    }

    pub fn form(&self) -> Option<Form> {
        self.0.form.lock().ok()?.clone()
    }

    pub fn set_form(&self, form: Form) {
        if let Ok(mut slot) = self.0.form.lock() {
            *slot = Some(form);
        }
    }

    /// Which hits the list shows: the form's Look for.
    fn kind(&self) -> ItemKind {
        self.form().map(|f| f.kind).unwrap_or_default()
    }

    /// Change which hits the list shows, without searching again.
    pub fn set_kind(&self, kind: ItemKind) {
        if let Ok(mut slot) = self.0.form.lock() {
            if let Some(form) = slot.as_mut() {
                form.kind = kind;
            }
        }
    }

    /// How many hits the list showed at its last read.
    pub fn shown(&self) -> usize {
        self.0.shown.load(Ordering::Relaxed)
    }

    pub fn job(&self) -> Option<Arc<FindJob>> {
        self.0.job.lock().ok()?.clone()
    }

    /// Replace the job, stopping the one before.
    pub fn set_job(&self, job: Arc<FindJob>) {
        if let Ok(mut slot) = self.0.job.lock() {
            if let Some(old) = slot.replace(job) {
                old.stop();
            }
        }
    }

    /// The listing entries of the hits so far that Look for keeps.
    pub fn entries(&self) -> Vec<Entry> {
        let kind = self.kind();
        let mut entries = self.all_entries();
        entries.retain(|entry| kind.shows(entry));
        self.0.shown.store(entries.len(), Ordering::Relaxed);
        entries
    }

    /// The listing entries of the hits so far (none before the first
    /// search). While the search runs only new hits are read; once it is
    /// done every hit is read again, so what was moved or deleted since
    /// goes.
    fn all_entries(&self) -> Vec<Entry> {
        let Some(job) = self.job() else {
            return Vec::new();
        };
        // Done is set after the last hit: read it first.
        let done = job.is_done();
        let Ok(mut loaded) = self.0.loaded.lock() else {
            return nf_search::hits::entries_for_paths(&job.hits());
        };
        if done {
            *loaded = Loaded::default();
            return nf_search::hits::entries_for_paths(&job.hits());
        }
        if !loaded.job.as_ref().is_some_and(|j| Arc::ptr_eq(j, &job)) {
            *loaded = Loaded {
                job: Some(job.clone()),
                ..Loaded::default()
            };
        }
        let new = job.hits_from(loaded.seen);
        loaded.seen += new.len();
        loaded
            .entries
            .extend(nf_search::hits::entries_for_paths(&new));
        loaded.entries.clone()
    }

    /// The searched folder, as typed in the form.
    pub fn folder(&self) -> String {
        self.form().map(|f| f.folder).unwrap_or_default()
    }
}

impl PartialEq for FindHandle {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for FindHandle {}

impl std::fmt::Debug for FindHandle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "FindHandle({})", self.folder())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closing_the_tab_stops_its_search() {
        let handle = FindHandle::default();
        let job = Arc::new(FindJob::default());
        handle.set_job(job.clone());
        let clone = handle.clone();
        drop(handle);
        assert!(!job.is_stopped(), "a clone still shows the search");
        drop(clone);
        assert!(job.is_stopped());
    }

    #[test]
    fn a_new_search_stops_the_one_before() {
        let handle = FindHandle::default();
        let first = Arc::new(FindJob::default());
        handle.set_job(first.clone());
        handle.set_job(Arc::new(FindJob::default()));
        assert!(first.is_stopped());
    }
}
