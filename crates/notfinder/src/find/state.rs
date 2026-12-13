//! One Find Files tab's search: its form and its job, shared by the tab's
//! location, its view and its results listing, so Back to the tab brings
//! both back.

use std::sync::{Arc, Mutex};

use nf_search::find::FindJob;

use super::form::Form;

#[derive(Default)]
struct Shared {
    form: Mutex<Option<Form>>,
    job: Mutex<Option<Arc<FindJob>>>,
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

    /// The hits so far (none before the first search).
    pub fn hits(&self) -> Vec<std::path::PathBuf> {
        self.job().map(|job| job.hits()).unwrap_or_default()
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
