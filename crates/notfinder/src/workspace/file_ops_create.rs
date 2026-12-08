//! Commands that create items beside their targets (spec 20): Make
//! Alias, Make Symlink, Compress, Extract Here. Each runs as a job,
//! records what it made for undo (undo trashes it if unchanged), reports
//! failures and selects the new items.

use std::path::{Path, PathBuf};

use gpui::Context;
use nf_core::ops::create;
use nf_core::ops::journal::{items, new_label};
use nf_core::ops::{naming, sys, Record};

use super::Workspace;
use crate::ops::{history, messages, run_job};

impl Workspace {
    /// Run a background step that creates items, record them for undo,
    /// report failures, select what was made.
    fn create_items(
        &mut self,
        label: String,
        work: impl FnOnce() -> (Vec<PathBuf>, Vec<String>) + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        let ws = cx.entity().downgrade();
        run_job(
            cx,
            label,
            move |_, _| {
                let (made, problems) = work();
                let names: Vec<String> = made
                    .iter()
                    .map(|p| nf_core::entry::display_name(p))
                    .collect();
                let mut record = Record::new(new_label(&names));
                for path in &made {
                    record = record.created(path);
                }
                (made, problems, record)
            },
            move |(made, problems, record), cx| {
                history::record(cx, record);
                if let Some(text) = messages::problems_text(&problems) {
                    crate::notices::show_error(cx, text);
                }
                ws.update(cx, |ws, cx| {
                    ws.select_in_panes(&made, cx);
                    ws.refresh_panes(cx);
                })
                .ok();
            },
        );
    }

    pub(super) fn make_alias(&mut self, target: PathBuf, cx: &mut Context<Self>) {
        let name = nf_core::entry::display_name(&target);
        self.create_items(
            format!("Making an alias of “{name}”"),
            move || match alias_beside(&target) {
                Ok(path) => (vec![path], Vec::new()),
                Err(e) => (
                    Vec::new(),
                    vec![format!("Couldn't make an alias of “{name}”: {e}")],
                ),
            },
            cx,
        );
    }

    pub(super) fn make_symlinks(&mut self, targets: Vec<PathBuf>, cx: &mut Context<Self>) {
        if targets.is_empty() {
            return;
        }
        let other = self.other_pane_folder(cx);
        self.create_items(
            format!(
                "Making {}",
                if targets.len() == 1 {
                    "a symlink".to_string()
                } else {
                    format!("{} symlinks", targets.len())
                }
            ),
            move || {
                let (mut made, mut problems) = (Vec::new(), Vec::new());
                for target in &targets {
                    let result = match &other {
                        Some(dir) => create::symlink_into(target, dir),
                        None => create::symlink_beside(target),
                    };
                    match result {
                        Ok(path) => made.push(path),
                        Err(e) => problems.push(format!(
                            "Couldn't create a symlink to “{}”: {}",
                            nf_core::entry::display_name(target),
                            sys::reason(&e)
                        )),
                    }
                }
                (made, problems)
            },
            cx,
        );
    }

    pub(super) fn compress(&mut self, targets: Vec<PathBuf>, cx: &mut Context<Self>) {
        let Some(first) = targets.first() else {
            return;
        };
        let what = if targets.len() == 1 {
            format!("“{}”", nf_core::entry::display_name(first))
        } else {
            items(targets.len())
        };
        self.create_items(
            format!("Compressing {what}"),
            move || match nf_core::ops::archive::compress(&targets) {
                Ok(path) => (vec![path], Vec::new()),
                Err(e) => (Vec::new(), vec![format!("Couldn't compress {what}: {e}")]),
            },
            cx,
        );
    }

    pub(super) fn extract(&mut self, archive: PathBuf, cx: &mut Context<Self>) {
        let name = nf_core::entry::display_name(&archive);
        self.create_items(
            format!("Extracting “{name}”"),
            move || match nf_core::ops::archive::extract(&archive) {
                Ok(path) => (vec![path], Vec::new()),
                Err(e) => (Vec::new(), vec![format!("Couldn't extract “{name}”: {e}")]),
            },
            cx,
        );
    }
}

/// A Finder alias beside `target`, named "<name> alias" (numbered if
/// taken), written under a staging name and published exclusively.
fn alias_beside(target: &Path) -> Result<PathBuf, String> {
    let dir = target.parent().ok_or("no parent folder")?;
    let name = nf_core::entry::display_name(target);
    let staging = dir.join(naming::staging_name(&format!("{name} alias")));
    nf_macos::files::write_alias(target, &staging).map_err(|e| sys::reason(&e))?;
    let published = create::first_free(naming::suffixed_candidates(&name, "alias"), |candidate| {
        let to = dir.join(candidate);
        sys::rename_excl_any(&staging, &to).map(|()| to)
    });
    if published.is_err() {
        let _ = sys::remove_tree(&staging);
    }
    published.map_err(|e| sys::reason(&e))
}
