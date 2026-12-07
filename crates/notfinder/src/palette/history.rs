//! Palette query history (spec 30 §11), persisted as
//! `palette_history.json`. Loaded at launch; recorded only while
//! Settings › General › Command Palette › "Command palette history" is on.

use std::path::PathBuf;

use gpui::{App, Global};
use nf_search::history::QueryHistory;

pub struct History(pub QueryHistory);

impl Global for History {}

fn file() -> PathBuf {
    crate::paths::support_dir().join("palette_history.json")
}

pub fn init(cx: &mut App) {
    if cx.has_global::<History>() {
        return;
    }
    let history = crate::paths::read_json(&file()).unwrap_or_default();
    cx.set_global(History(history));
}

pub fn enabled(cx: &App) -> bool {
    crate::prefs::prefs(cx).palette.history
}

/// Store an activated query (when history is on) and save.
pub fn record(query: &str, cx: &mut App) {
    if !enabled(cx) || !cx.has_global::<History>() {
        return;
    }
    let history = &mut cx.global_mut::<History>().0;
    history.record(query);
    let json = serde_json::to_vec_pretty(history);
    cx.background_executor()
        .spawn(async move {
            let result = json
                .map_err(std::io::Error::other)
                .and_then(|json| crate::paths::write_atomic(&file(), &json));
            if let Err(e) = result {
                log::warn!("can't save the palette history: {e}");
            }
        })
        .detach();
}

/// Run `f` on the history (navigation state lives in it too).
pub fn with<R>(cx: &mut App, f: impl FnOnce(&mut QueryHistory) -> R) -> Option<R> {
    if !cx.has_global::<History>() {
        return None;
    }
    Some(f(&mut cx.global_mut::<History>().0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_roundtrip_keeps_queries_verbatim() {
        let mut h = QueryHistory::default();
        h.record("tab\there");
        h.record("café");
        let json = serde_json::to_string(&h).unwrap();
        let back: QueryHistory = serde_json::from_str(&json).unwrap();
        assert_eq!(back.entries(), h.entries());
        let broken: Option<QueryHistory> = serde_json::from_str("{nope").ok();
        assert!(broken.is_none());
    }
}
