//! Commands that create items beside their targets (spec 20): Make
//! Alias, Make Symlink, Compress, Extract Here, and opening an archive
//! (spec 12). Each runs as a job, records what it made for undo (undo
//! trashes it if unchanged), reports failures and selects the new items.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gpui::{App, AppContext, Context, WeakEntity};
use nf_core::ops::archive::ExtractError;
use nf_core::ops::create;
use nf_core::ops::journal::{items, new_label};
use nf_core::ops::{naming, remove, sys, Record};
use nf_i18n::{tf, tr};

use super::overlays::Placement;
use super::{windows, Workspace};
use crate::dialogs::archive_password::ArchivePasswordDialog;
use crate::ops::sounds::{self, Sound};
use crate::ops::{history, messages, run_job};
use crate::pane::tab::Tab;
use crate::pane::TabLocation;

/// How long after an archive was opened another open of it is taken for
/// the same gesture (the third click of a triple-click, key repeat).
const REPEAT_GUARD: Duration = Duration::from_secs(1);

/// Archives being opened (spec 12): another open of the same archive
/// while it is being extracted, or within [`REPEAT_GUARD`] after, is
/// ignored so it isn't extracted twice. Pure.
#[derive(Default)]
pub(super) struct ArchiveOpens {
    /// `None` while the archive is being opened, then when it finished.
    opens: HashMap<PathBuf, Option<Instant>>,
}

impl ArchiveOpens {
    /// Start opening `archive`; false when this open belongs to one that
    /// is running or just finished.
    fn begin(&mut self, archive: &Path, now: Instant) -> bool {
        self.opens.retain(|_, finished| {
            finished.is_none_or(|t| now.saturating_duration_since(t) < REPEAT_GUARD)
        });
        if self.opens.contains_key(archive) {
            return false;
        }
        self.opens.insert(archive.to_path_buf(), None);
        true
    }

    fn finish(&mut self, archive: &Path, now: Instant) {
        if let Some(finished) = self.opens.get_mut(archive) {
            *finished = Some(now);
        }
    }
}

/// What opening an archive did.
enum ArchiveOpened {
    /// Extracted into this new folder.
    Extracted(PathBuf, Record),
    /// Handed to its default app.
    InApp,
}

impl Workspace {
    /// Run a background step that creates items, record them for undo,
    /// report failures, select what was made. `sound` plays when all of
    /// it worked.
    fn create_items(
        &mut self,
        label: String,
        work: impl FnOnce() -> (Vec<PathBuf>, Vec<String>) + Send + 'static,
        sound: Option<Sound>,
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
                } else if let Some(sound) = sound {
                    sounds::play(sound, cx);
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
            tf!("Making an alias of “{name}”"),
            move || match alias_beside(&target) {
                Ok(path) => (vec![path], Vec::new()),
                Err(e) => (
                    Vec::new(),
                    vec![tf!("Couldn't make an alias of “{name}”: {e}")],
                ),
            },
            None,
            cx,
        );
    }

    pub(super) fn make_symlinks(&mut self, targets: Vec<PathBuf>, cx: &mut Context<Self>) {
        if targets.is_empty() {
            return;
        }
        let other = self.other_pane_folder(cx);
        self.create_items(
            tf!(
                "Making {}",
                if targets.len() == 1 {
                    tr("a symlink").to_string()
                } else {
                    tf!("{} symlinks", targets.len())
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
                        Err(e) => problems.push(tf!(
                            "Couldn't create a symlink to “{}”: {}",
                            nf_core::entry::display_name(target),
                            sys::reason(&e)
                        )),
                    }
                }
                (made, problems)
            },
            None,
            cx,
        );
    }

    pub(super) fn compress(&mut self, targets: Vec<PathBuf>, cx: &mut Context<Self>) {
        let Some(first) = targets.first() else {
            return;
        };
        let what = if targets.len() == 1 {
            nf_i18n::quoted(&nf_core::entry::display_name(first))
        } else {
            items(targets.len())
        };
        self.create_items(
            tf!("Compressing {what}"),
            move || match nf_core::ops::archive::compress(&targets) {
                Ok(path) => (vec![path], Vec::new()),
                Err(e) => (Vec::new(), vec![tf!("Couldn't compress {what}: {e}")]),
            },
            Some(Sound::Transferred),
            cx,
        );
    }

    /// Extract Here.
    pub(super) fn extract(&mut self, archive: PathBuf, cx: &mut Context<Self>) {
        self.extract_with(archive, None, cx);
    }

    fn extract_with(&mut self, archive: PathBuf, password: Option<String>, cx: &mut Context<Self>) {
        let name = nf_core::entry::display_name(&archive);
        let ws = cx.entity().downgrade();
        let work_archive = archive.clone();
        run_job(
            cx,
            tf!("Extracting “{name}”"),
            move |_, _| extract_blocking(&work_archive, password.as_deref()),
            move |extracted, cx| match extracted {
                Ok((folder, record)) => {
                    history::record(cx, record);
                    ws.update(cx, |ws, cx| {
                        ws.select_in_panes(&[folder], cx);
                        ws.refresh_panes(cx);
                    })
                    .ok();
                }
                Err(ExtractError::Failed(e)) => {
                    crate::notices::show_error(cx, tf!("Couldn't extract “{name}”: {e}"))
                }
                Err(e) => ask_archive_password(
                    &name,
                    e == ExtractError::WrongPassword,
                    &ws,
                    move |ws, password, cx| ws.extract_with(archive, Some(password), cx),
                    cx,
                ),
            },
        );
    }
}

impl Workspace {
    /// Open an archive (spec 12): extract it in place when Archive Utility
    /// would open it, select the new folder, and from Recents or search
    /// results take `origin` (the tab it was opened in) to it. Otherwise
    /// it opens in its default app.
    pub(super) fn open_archive(
        &mut self,
        archive: PathBuf,
        origin: WeakEntity<Tab>,
        cx: &mut Context<Self>,
    ) {
        self.open_archive_with(archive, None, origin, cx);
    }

    fn open_archive_with(
        &mut self,
        archive: PathBuf,
        password: Option<String>,
        origin: WeakEntity<Tab>,
        cx: &mut Context<Self>,
    ) {
        // A password was typed for this very open, so it is no repeat.
        if !self.archive_opens.begin(&archive, Instant::now()) && password.is_none() {
            return;
        }
        let name = nf_core::entry::display_name(&archive);
        let ws = cx.entity().downgrade();
        let work_archive = archive.clone();
        run_job(
            cx,
            tf!("Extracting “{name}”"),
            move |_, _| open_archive_blocking(&work_archive, password.as_deref()),
            move |opened, cx| {
                ws.update(cx, |ws, _| {
                    ws.archive_opens.finish(&archive, Instant::now())
                })
                .ok();
                match opened {
                    Ok(ArchiveOpened::Extracted(folder, record)) => {
                        history::record(cx, record);
                        ws.update(cx, |ws, cx| {
                            ws.reveal_extracted(&folder, &origin, cx);
                            ws.refresh_panes(cx);
                        })
                        .ok();
                    }
                    Ok(ArchiveOpened::InApp) => {}
                    Err(ExtractError::Failed(e)) => {
                        crate::notices::show_error(cx, tf!("Couldn't open “{name}”: {e}"))
                    }
                    Err(e) => ask_archive_password(
                        &name,
                        e == ExtractError::WrongPassword,
                        &ws,
                        move |ws, password, cx| {
                            ws.open_archive_with(archive, Some(password), origin, cx)
                        },
                        cx,
                    ),
                }
            },
        );
    }

    /// Select a folder just extracted wherever a pane shows its folder;
    /// when none does and `origin` lists no folder (Recents, search
    /// results), take `origin` to it.
    fn reveal_extracted(
        &mut self,
        folder: &Path,
        origin: &WeakEntity<Tab>,
        cx: &mut Context<Self>,
    ) {
        let mut shown = false;
        for pane in self.panes.clone() {
            if let Some(listing) = pane.read(cx).active_listing(cx) {
                shown |= listing.update(cx, |l, cx| l.select_path_when_listed(folder, cx));
            }
        }
        let (false, Some(tab), Some(parent)) = (shown, origin.upgrade(), folder.parent()) else {
            return;
        };
        if tab.read(cx).location().is_folder() {
            return;
        }
        let location = TabLocation::Local(parent.to_path_buf());
        let name = nf_core::entry::display_name(folder);
        tab.update(cx, |tab, cx| tab.navigate(location, Some(name), cx));
    }
}

/// Ask for the password of the archive called `name` in the window of
/// `asker` (the front one if that is closed), then go on with `then`.
/// `wrong`: the last one didn't open it.
fn ask_archive_password(
    name: &str,
    wrong: bool,
    asker: &WeakEntity<Workspace>,
    then: impl FnOnce(&mut Workspace, String, &mut Context<Workspace>) + 'static,
    cx: &mut App,
) {
    let Some(window) = windows::window_of(asker, cx).or_else(|| windows::front(cx)) else {
        return;
    };
    window
        .update(cx, |ws, window, cx| {
            let this = cx.entity().downgrade();
            let dialog = cx.new(|cx| {
                let on_password = move |password, cx: &mut App| {
                    this.update(cx, |ws, cx| then(ws, password, cx)).ok();
                };
                ArchivePasswordDialog::new(name, wrong, on_password, window, cx)
            });
            ws.show_overlay(dialog, Placement::Modal, window, cx);
        })
        .ok();
}

/// Blocking: extract `archive` beside it, with the record for undo.
fn extract_blocking(
    archive: &Path,
    password: Option<&str>,
) -> Result<(PathBuf, Record), ExtractError> {
    let folder = nf_core::ops::archive::extract(archive, password)?;
    let name = nf_core::entry::display_name(&folder);
    let record = Record::new(new_label(&[name])).created(&folder);
    Ok((folder, record))
}

/// Blocking: extract `archive` beside it when Archive Utility (or no app)
/// would open it; otherwise, or when extracting fails (a read-only
/// folder), open it in its default app. An encrypted zip asks for its
/// password instead.
fn open_archive_blocking(
    archive: &Path,
    password: Option<&str>,
) -> Result<ArchiveOpened, ExtractError> {
    let app = nf_macos::workspace::default_app(archive);
    if app
        .as_deref()
        .is_none_or(nf_macos::workspace::is_archive_utility)
    {
        match extract_blocking(archive, password) {
            Ok((folder, record)) => return Ok(ArchiveOpened::Extracted(folder, record)),
            Err(ExtractError::Failed(e)) if app.is_some() => {
                log::info!("extracting {archive:?} failed ({e}); opening it in its app")
            }
            Err(e) => return Err(e),
        }
    }
    nf_macos::open_path(archive)
        .map(|()| ArchiveOpened::InApp)
        .map_err(|e| ExtractError::Failed(e.to_string()))
}

/// A Finder alias beside `target`, named "<name> alias" (numbered if
/// taken), written under a staging name and published exclusively.
fn alias_beside(target: &Path) -> Result<PathBuf, String> {
    let dir = target.parent().ok_or(tr("no parent folder"))?;
    let name = nf_core::entry::display_name(target);
    let staging = dir.join(naming::staging_name(&tf!("{name} alias")));
    nf_macos::files::write_alias(target, &staging).map_err(|e| sys::reason(&e))?;
    let published = create::first_free(
        naming::suffixed_candidates(&name, tr("alias")),
        |candidate| {
            let to = dir.join(candidate);
            sys::rename_excl_any(&staging, &to).map(|()| to)
        },
    );
    if published.is_err() {
        let _ = remove::remove_tree(&staging);
    }
    published.map_err(|e| sys::reason(&e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_gesture_opens_an_archive_once() {
        let mut opens = ArchiveOpens::default();
        let zip = Path::new("/d/proj.zip");
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        assert!(opens.begin(zip, at(0)));
        // The third click of a triple-click, while it is extracted.
        assert!(!opens.begin(zip, at(200)));
        // Another archive is independent.
        assert!(opens.begin(Path::new("/d/other.zip"), at(250)));
        opens.finish(zip, at(300));
        // Key repeat right after it finished.
        assert!(!opens.begin(zip, at(800)));
        // A new double-click later opens it again.
        assert!(opens.begin(zip, at(1500)));
    }
}
