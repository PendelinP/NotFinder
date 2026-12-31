//! `session.json` for all main windows (spec 11 "Session save and
//! restore").
//!
//! The windows are captured together once per second and written only when
//! something changed; also when a window closes, on quit and when the
//! divider is reset. The front window's fields stand at the top of the file,
//! where versions with a single window keep theirs, the others follow in
//! `more_windows`. A closed window leaves the file, except the last one: it
//! comes back at the next launch or Dock click. Close All ([`close_all`])
//! keeps every window in the file, so they come back together.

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

/// Which windows belong in the file. Knows them only as [`Session`]s, so
/// that closing them can be tested without a window.
#[derive(Default)]
struct Memory {
    last_saved: Option<Saved>,
    /// What comes back while no window is open, front to back: the window
    /// closed last, or all that Close All closed.
    closed: Vec<Session>,
    /// Close All is closing the windows in `closed`, one after the other.
    /// Until it is done, those already gone count as well.
    closing_all: bool,
}

impl Memory {
    /// A single window closes and is now `window`.
    fn window_closes(&mut self, window: Session) {
        self.closed = vec![window];
    }

    /// Close All starts closing `windows`, front to back.
    fn all_close(&mut self, windows: Vec<Session>) {
        self.closed = windows;
        self.closing_all = true;
    }

    fn all_are_closed(&mut self) {
        self.closing_all = false;
    }

    /// What to save while `open` are the open windows, front to back.
    fn what_to_save(&mut self, open: Vec<Session>) -> Option<Saved> {
        if !open.is_empty() && !self.closing_all {
            self.closed.clear();
            return Saved::new(open);
        }
        if self.closed.is_empty() {
            let before = self.last_saved.clone().map(|saved| saved.front);
            return Saved::new(before.into_iter().collect());
        }
        Saved::new(self.closed.clone())
    }
}

/// The app's saver.
#[derive(Default)]
struct Store {
    memory: Memory,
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

/// Every open main window as it is now, front to back. Call it outside an
/// update of a main window.
fn open_sessions(cx: &mut App) -> Vec<Session> {
    windows::all(cx)
        .into_iter()
        .filter_map(|handle| {
            handle
                .update(cx, |ws, window, cx| ws.capture_session(window, cx))
                .ok()
        })
        .collect()
}

/// What belongs in the file now. Call it as [`open_sessions`].
fn capture(cx: &mut App) -> Option<Saved> {
    let open = open_sessions(cx);
    cx.default_global::<Store>().memory.what_to_save(open)
}

fn save_if_changed(cx: &mut App) {
    let Some(saved) = capture(cx) else {
        return;
    };
    let memory = &mut cx.default_global::<Store>().memory;
    if memory.last_saved.as_ref() == Some(&saved) {
        return;
    }
    memory.last_saved = Some(saved.clone());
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
    cx.default_global::<Store>().memory.last_saved = Some(saved);
}

/// Close All (⌥⇧⌘W): close every main window, the Settings window and Quick
/// Look. The main windows come back together, with their tabs and places.
/// Call it outside an update of a window.
pub fn close_all(cx: &mut App) {
    let open = open_sessions(cx);
    if !open.is_empty() {
        cx.default_global::<Store>().memory.all_close(open);
        // They are all in the file before the first one closes: nothing is
        // lost if the app goes away in between.
        save_now(cx);
        // The front one last, so that the others don't flash up.
        for handle in windows::all(cx).into_iter().rev() {
            handle
                .update(cx, |_, window, _| window.remove_window())
                .ok();
        }
        cx.default_global::<Store>().memory.all_are_closed();
    }
    crate::settings::close_window(cx);
    nf_macos::quicklook::close();
}

impl Workspace {
    /// Remember this window's layout while it closes; `save_now` runs once
    /// it is gone.
    pub(super) fn keep_session_on_close(&self, window: &mut Window, cx: &mut Context<Self>) {
        let workspace = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            // With ⌥ held the red button of one window closes them all.
            // macOS asks each window by itself, and only the last one would
            // be remembered.
            if nf_macos::menus::is_option_click() {
                cx.defer(close_all);
                return false;
            }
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
        cx.default_global::<Store>().memory.window_closes(session);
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
    // On a Dock click the closed windows are still known. The file has them
    // too, unless it couldn't be written (full disk).
    let closed = cx
        .try_global::<Store>()
        .map(|store| store.memory.closed.clone())
        .unwrap_or_default();
    let saved = if closed.is_empty() {
        Saved::load().map(Saved::into_windows).unwrap_or_default()
    } else {
        closed
    };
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
        assert!(Memory::default().what_to_save(Vec::new()).is_none());
    }

    /// The app with its open windows and its session file.
    #[derive(Default)]
    struct App {
        open: Vec<Session>,
        memory: Memory,
        file: String,
    }

    impl App {
        fn with(open: &[Session]) -> App {
            let mut app = App {
                open: open.to_vec(),
                ..Default::default()
            };
            app.save();
            app
        }

        fn save(&mut self) {
            if let Some(saved) = self.memory.what_to_save(self.open.clone()) {
                self.file = serde_json::to_string(&saved).unwrap();
                self.memory.last_saved = Some(saved);
            }
        }

        /// Close one window, as ⌘W and the red button do.
        fn close(&mut self, index: usize) {
            self.memory.window_closes(self.open.remove(index));
            self.save();
        }

        /// Close All, with a look at the file after each window.
        fn close_all(&mut self, mut check: impl FnMut(Vec<Session>)) {
            self.memory.all_close(self.open.clone());
            self.save();
            check(self.at_next_launch());
            while self.open.pop().is_some() {
                self.save();
                check(self.at_next_launch());
            }
            self.memory.all_are_closed();
        }

        /// What a launch would open if the app went away now.
        fn at_next_launch(&self) -> Vec<Session> {
            serde_json::from_str::<Saved>(&self.file)
                .unwrap()
                .into_windows()
        }

        /// A click on the Dock icon.
        fn reopen(&mut self) {
            assert!(self.open.is_empty());
            self.open = self.memory.closed.clone();
            self.save();
        }
    }

    /// Three windows; the front one is split and has several tabs.
    fn three_windows() -> [Session; 3] {
        let tab = |path: &str| TabSession {
            path: path.into(),
            ..Default::default()
        };
        let split = Session {
            panes: vec![
                PaneSession {
                    active_tab: 1,
                    tabs: vec![tab("/a"), tab("/b"), tab("/c")],
                },
                PaneSession {
                    active_tab: 0,
                    tabs: vec![tab("/d")],
                },
            ],
            active_pane: 1,
            split_ratio: 0.3,
            ..window("/a", 0.0)
        };
        [split, window("/e", 24.0), window("/f", 48.0)]
    }

    #[test]
    fn close_all_keeps_every_window_at_every_moment() {
        let windows = three_windows();
        let mut app = App::with(&windows);
        let mut looks = 0;
        app.close_all(|at_launch| {
            assert_eq!(at_launch, windows);
            looks += 1;
        });
        assert_eq!(looks, 4);
        // The checks once per second and quitting change nothing.
        app.save();
        assert_eq!(app.at_next_launch(), windows);
        app.reopen();
        assert_eq!(app.open, windows);
        assert_eq!(app.at_next_launch(), windows);
    }

    #[test]
    fn windows_closed_one_by_one_leave_only_the_last() {
        let windows = three_windows();
        let mut app = App::with(&windows);
        app.close(0);
        assert_eq!(app.at_next_launch(), windows[1..]);
        app.close(1);
        app.close(0);
        assert_eq!(app.at_next_launch(), [windows[1].clone()]);
        app.reopen();
        assert_eq!(app.open, [windows[1].clone()]);
    }

    #[test]
    fn close_all_forgets_what_was_closed_before_it() {
        let windows = three_windows();
        let mut app = App::with(&windows);
        app.close(1);
        app.close_all(|_| {});
        let left = [windows[0].clone(), windows[2].clone()];
        assert_eq!(app.at_next_launch(), left);
        // Brought back and closed one by one, only the last one stays.
        app.reopen();
        app.close(0);
        app.close(0);
        assert_eq!(app.at_next_launch(), [windows[2].clone()]);
        // And a single window is what Close All closes.
        app.reopen();
        app.close_all(|_| {});
        assert_eq!(app.at_next_launch(), [windows[2].clone()]);
    }
}
