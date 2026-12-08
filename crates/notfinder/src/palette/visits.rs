//! The folder visit log behind frecency (spec 30 §7): every navigation to
//! a local folder records a visit; the log is rewritten on every visit
//! (`visits.txt` in the support folder).

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use gpui::{App, Global};
use nf_search::{FrecencySnapshot, VisitLog};

struct Visits(VisitLog);

impl Global for Visits {}

fn file() -> PathBuf {
    crate::paths::support_dir().join("visits.txt")
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Load the log (a missing or broken file is an empty log).
pub fn init(cx: &mut App) {
    if cx.has_global::<Visits>() {
        return;
    }
    let log = std::fs::read_to_string(file())
        .map(|text| VisitLog::parse(&text))
        .unwrap_or_default();
    cx.set_global(Visits(log));
}

/// Record a visit to a local folder and save the log in the background.
pub fn record(folder: &Path, cx: &mut App) {
    if !cx.has_global::<Visits>() {
        return;
    }
    let log = &mut cx.global_mut::<Visits>().0;
    log.record(folder, now());
    let text = log.to_text();
    cx.background_executor()
        .spawn(async move {
            if let Err(e) = crate::paths::write_atomic(&file(), text.as_bytes()) {
                log::warn!("can't save the visit log: {e}");
            }
        })
        .detach();
}

/// Frecencies for one search, for folders strictly inside `home`.
pub fn snapshot(home: &Path, cx: &App) -> FrecencySnapshot {
    cx.try_global::<Visits>()
        .map(|v| v.0.snapshot(home, now()))
        .unwrap_or_default()
}
