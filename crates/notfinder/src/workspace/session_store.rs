//! `session.json` for all main windows (spec 11 "Session save and
//! restore").
//!
//! The windows are captured together once per second and written only when
//! something changed; also when a window closes, on quit and when the
//! divider is reset. The front window's fields stand at the top of the file,
//! where versions with a single window keep theirs, the others follow in
//! `more_windows`. A closed window leaves the file, except the last one: it
//! comes back at the next launch or Dock click.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use gpui::{App, Context, Global, Task, Window};
use serde::{Deserialize, Serialize};

use super::session::Session;
use super::{windows, Workspace};

/// How often the layout is checked for changes.
const SAVE_INTERVAL: Duration = Duration::from_secs(1);
/// How long launch waits for the "does this folder still exist" checks.
const RESTORE_CHECK_WAIT: Duration = Duration::from_millis(500);

/// What `session.json` holds: every open main window, front to back.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    #[serde(flatten)]
    front: Session,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    more_windows: Vec<Session>,
}

impl Saved {
    /// `None` without windows.
    fn new(windows: Vec<Session>) -> Option<Saved> {
        let mut windows = windows.into_iter();
        Some(Saved {
            front: windows.next()?,
            more_windows: windows.collect(),
        })
    }

    fn into_windows(self) -> Vec<Session> {
        std::iter::once(self.front)
            .chain(self.more_windows)
            .collect()
    }

    fn load() -> Option<Saved> {
        crate::paths::read_json(&crate::paths::session_file())
    }

    /// Write `session.json`. Saves run on background threads as well as at
    /// quit; `seq` (from [`next_save_seq`], taken when the layout was
    /// captured) keeps an older capture from overwriting a newer one.
    fn save(&self, seq: u64) -> std::io::Result<()> {
        static LAST_WRITTEN: Mutex<u64> = Mutex::new(0);
        let mut last = LAST_WRITTEN.lock().unwrap_or_else(|e| e.into_inner());
        if seq < *last {
            return Ok(());
        }
        let json = serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?;
        crate::paths::write_atomic(&crate::paths::session_file(), &json)?;
        *last = seq;
        Ok(())
    }
}

/// Order of captured layouts, for [`Saved::save`].
fn next_save_seq() -> u64 {
    static SEQ: AtomicU64 = AtomicU64::new(1);
    SEQ.fetch_add(1, Ordering::Relaxed)
}

/// The app's saver.
#[derive(Default)]
struct Store {
    last_saved: Option<Saved>,
    /// The window closed last, as it was then.
    closed: Option<Session>,
    _tick: Option<Task<()>>,
}

impl Global for Store {}

/// Start saving. Call once at launch, after [`windows::init`].
pub fn init(cx: &mut App) {
    let tick = cx.spawn(async move |cx| loop {
        cx.background_executor().timer(SAVE_INTERVAL).await;
        if cx.update(save_if_changed).is_err() {
            break;
        }
    });
    cx.set_global(Store {
        _tick: Some(tick),
        ..Default::default()
    });
    cx.on_app_quit(|cx| {
        save_now(cx);
        async {}
    })
    .detach();
    cx.on_window_closed(save_now).detach();
}

/// Every open main window as it is now, or the one closed last. Call it
/// outside an update of a main window.
fn capture(cx: &mut App) -> Option<Saved> {
    let open: Vec<Session> = windows::all(cx)
        .into_iter()
        .filter_map(|handle| {
            handle
                .update(cx, |ws, window, cx| ws.capture_session(window, cx))
                .ok()
        })
        .collect();
    let closed = || {
        let store = cx.try_global::<Store>()?;
        let before = store.last_saved.clone().map(|saved| saved.front);
        store.closed.clone().or(before)
    };
    if open.is_empty() {
        return Saved::new(closed().into_iter().collect());
    }
    cx.default_global::<Store>().closed = None;
    Saved::new(open)
}

fn save_if_changed(cx: &mut App) {
    let Some(saved) = capture(cx) else {
        return;
    };
    let store = cx.default_global::<Store>();
    if store.last_saved.as_ref() == Some(&saved) {
        return;
    }
    store.last_saved = Some(saved.clone());
    let seq = next_save_seq();
    cx.background_executor()
        .spawn(async move {
            if let Err(e) = saved.save(seq) {
                log::error!("can't save the session: {e}");
            }
        })
        .detach();
}

/// Write on this thread: the app may be going away.
fn save_now(cx: &mut App) {
    let Some(saved) = capture(cx) else {
        return;
    };
    if let Err(e) = saved.save(next_save_seq()) {
        log::error!("can't save the session: {e}");
    }
    cx.default_global::<Store>().last_saved = Some(saved);
}

impl Workspace {
    /// Remember this window's layout while it closes; `save_now` runs once
    /// it is gone.
    pub(super) fn keep_session_on_close(&self, window: &mut Window, cx: &mut Context<Self>) {
        let workspace = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            workspace
                .update(cx, |ws, cx| ws.remember_closing(window, cx))
                .ok();
            true
        });
    }

    /// Close Window (⇧⌘W, or ⌘W on the last tab), as the red button does.
    pub(super) fn close_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.remember_closing(window, cx);
        window.remove_window();
    }

    fn remember_closing(&self, window: &Window, cx: &mut Context<Self>) {
        let session = self.capture_session(window, cx);
        cx.default_global::<Store>().closed = Some(session);
    }

    /// Write the layout now, not at the next tick (divider reset).
    pub fn save_session_soon(&self, cx: &mut Context<Self>) {
        cx.defer(save_if_changed);
    }
}

/// What a main window starts with.
#[derive(Default)]
pub struct Start {
    /// The panes and tabs it had, checked with [`Session::sanitize`].
    pub session: Option<Session>,
    /// Where it was, if none of its tabs is left.
    pub last_folder: Option<PathBuf>,
}

/// The windows to open at launch and on a Dock click, front to back, each
/// with its saved frame: at least one, a fresh one without a saved session.
pub fn load(cx: &App) -> Vec<(Start, Option<super::session::WindowFrame>)> {
    let saved = Saved::load().map(Saved::into_windows).unwrap_or_default();
    let frames: Vec<_> = saved.iter().map(|s| s.window).collect();
    let check = saved.clone();
    // A dead network mount must not freeze the launch.
    let task = cx.background_executor().spawn(async move {
        check
            .into_iter()
            .map(|session| Start {
                last_folder: session.last_folder.clone().filter(|p| p.is_dir()),
                session: session.sanitize(|p| p.is_dir()),
            })
            .collect::<Vec<_>>()
    });
    let starts = cx
        .background_executor()
        .block_with_timeout(RESTORE_CHECK_WAIT, task)
        .unwrap_or_else(|_| {
            saved
                .into_iter()
                .map(|session| Start {
                    last_folder: session.last_folder.clone(),
                    session: session.sanitize(|_| true),
                })
                .collect()
        });
    let mut windows: Vec<_> = starts.into_iter().zip(frames).collect();
    if windows.is_empty() {
        windows.push(Default::default());
    }
    windows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::session::{PaneSession, TabSession, WindowFrame};

    fn window(path: &str, x: f32) -> Session {
        Session {
            panes: vec![PaneSession {
                active_tab: 0,
                tabs: vec![TabSession {
                    path: path.into(),
                    ..Default::default()
                }],
            }],
            split_ratio: 0.5,
            window: Some(WindowFrame {
                x,
                width: 1100.0,
                height: 720.0,
                display: Some(2),
                ..Default::default()
            }),
            last_folder: Some(path.into()),
            ..Default::default()
        }
    }

    #[test]
    fn a_single_window_is_written_as_before() {
        let session = window("/a", 10.0);
        let saved = Saved::new(vec![session.clone()]).unwrap();
        assert_eq!(
            serde_json::to_value(&saved).unwrap(),
            serde_json::to_value(&session).unwrap()
        );
    }

    #[test]
    fn a_file_with_one_window_still_loads() {
        let json = r#"{ "panes": [ { "tabs": [ { "path": "/a" } ] } ], "active_pane": 0,
            "window": { "x": 5.5, "width": 1100, "height": 720, "display": 2 } }"#;
        let windows = serde_json::from_str::<Saved>(json).unwrap().into_windows();
        assert_eq!(windows.len(), 1);
        assert_eq!(windows[0].panes[0].tabs[0].path, PathBuf::from("/a"));
        assert_eq!(windows[0].window.unwrap().x, 5.5);
    }

    #[test]
    fn several_windows_survive_a_round_trip_in_order() {
        let windows = vec![
            window("/front", 0.0),
            window("/b", 24.0),
            window("/c", 48.0),
        ];
        let json = serde_json::to_string(&Saved::new(windows.clone()).unwrap()).unwrap();
        let read: Saved = serde_json::from_str(&json).unwrap();
        assert_eq!(read.into_windows(), windows);
        // An older NotFinder reads the front window and skips the rest.
        let old: Session = serde_json::from_str(&json).unwrap();
        assert_eq!(old, windows[0]);
    }

    #[test]
    fn nothing_is_written_without_a_window() {
        assert!(Saved::new(Vec::new()).is_none());
    }
}
