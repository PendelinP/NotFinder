//! Saving and restoring the tab layout and the window frame (spec 11
//! "Session save and restore", spec 10 "Main window").
//!
//! The layout is captured once per second and written only when it changed;
//! it is also written when the window closes, on quit and when the divider
//! is reset. At launch [`Workspace::restore_session`] rebuilds the panes,
//! dropping tabs whose folder is gone.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;

use gpui::{
    point, px, size, App, AppContext, Bounds, Context, DisplayId, Pixels, Size, Task, Window,
    WindowBounds,
};
use nf_core::SortSpec;
use serde::{Deserialize, Serialize};

use super::Workspace;
use crate::folder_views::FolderView;
use crate::listing::ViewMode;
use crate::pane::split::{clamp_ratio, MAX_PANES};
use crate::pane::tab::Tab;
use crate::pane::{Pane, TabLocation};

pub const DEFAULT_INSPECTOR_WIDTH: f32 = 380.0;
pub const INSPECTOR_WIDTH_RANGE: (f32, f32) = (260.0, 1100.0);
/// How often the layout is checked for changes.
const SAVE_INTERVAL: Duration = Duration::from_secs(1);
/// How long launch waits for the "does this folder still exist" checks.
const RESTORE_CHECK_WAIT: Duration = Duration::from_millis(500);
const MIN_WINDOW: (f32, f32) = (640.0, 400.0);

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    pub panes: Vec<PaneSession>,
    pub active_pane: usize,
    pub split_ratio: f32,
    pub inspector_width: f32,
    /// The window's frame in screen coordinates.
    pub window: Option<WindowFrame>,
    /// The last local folder the active tab showed (fallback at launch).
    pub last_folder: Option<PathBuf>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PaneSession {
    pub active_tab: usize,
    pub tabs: Vec<TabSession>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TabSession {
    pub path: PathBuf,
    /// The tab's own view and sort, also while the folder's are shown
    /// (spec 40 F41).
    pub view: ViewMode,
    pub sort: SortSpec,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WindowFrame {
    /// Position relative to its display's top-left corner.
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub maximized: bool,
    /// The display the window was on (`None`: the main display).
    pub display: Option<u32>,
}

impl Session {
    /// The current layout. Remote, Settings and search tabs are not saved.
    pub fn capture(workspace: &Workspace, cx: &App) -> Session {
        let mut active_pane = workspace.active_pane;
        let mut panes = Vec::new();
        for (ix, pane) in workspace.panes.iter().enumerate() {
            let pane = pane.read(cx);
            let mut active_tab = 0;
            let mut tabs = Vec::new();
            for (tab_ix, tab) in pane.tabs().enumerate() {
                let tab = tab.read(cx);
                let (TabLocation::Local(path), Some(listing)) = (tab.location(), tab.listing())
                else {
                    continue;
                };
                if tab_ix <= pane.active_index() {
                    active_tab = tabs.len();
                }
                let FolderView { view, sort } = listing.read(cx).tab_view();
                tabs.push(TabSession {
                    path: path.clone(),
                    view,
                    sort,
                });
            }
            if tabs.is_empty() {
                if ix < workspace.active_pane {
                    active_pane = active_pane.saturating_sub(1);
                }
                continue;
            }
            panes.push(PaneSession { active_tab, tabs });
        }
        Session {
            active_pane: active_pane.min(panes.len().saturating_sub(1)),
            panes,
            split_ratio: workspace.chrome.split.ratio,
            inspector_width: workspace.chrome.inspector_width,
            window: workspace.chrome.session.window,
            last_folder: workspace.chrome.session.last_folder.clone(),
        }
    }

    /// Keep what can be restored: tabs whose folder `exists`, panes that
    /// still have tabs (at most two), indices, ratio and inspector width in
    /// range. `None` when no tab is left.
    pub fn sanitize(mut self, exists: impl Fn(&Path) -> bool) -> Option<Session> {
        let active_pane = self.active_pane;
        let mut kept_before_active = 0;
        let mut panes = Vec::new();
        for (ix, mut pane) in std::mem::take(&mut self.panes).into_iter().enumerate() {
            let active_path = pane.tabs.get(pane.active_tab).map(|t| t.path.clone());
            pane.tabs.retain(|t| exists(&t.path));
            if pane.tabs.is_empty() {
                continue;
            }
            pane.active_tab = active_path
                .and_then(|p| pane.tabs.iter().position(|t| t.path == p))
                .unwrap_or(pane.active_tab)
                .min(pane.tabs.len() - 1);
            if ix < active_pane {
                kept_before_active += 1;
            }
            panes.push(pane);
        }
        panes.truncate(MAX_PANES);
        if panes.is_empty() {
            return None;
        }
        self.active_pane = kept_before_active.min(panes.len() - 1);
        self.panes = panes;
        self.split_ratio = clamp_ratio(if self.split_ratio == 0.0 {
            0.5
        } else {
            self.split_ratio
        });
        self.inspector_width = clamp_inspector_width(self.inspector_width);
        Some(self)
    }

    pub fn load() -> Option<Session> {
        crate::paths::read_json(&crate::paths::session_file())
    }

    /// Write `session.json`. Saves run on background threads as well as at
    /// quit; `seq` (from [`next_save_seq`], taken when the layout was
    /// captured) keeps an older capture from overwriting a newer one.
    pub fn save(&self, seq: u64) -> std::io::Result<()> {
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

/// Order of captured layouts, for [`Session::save`].
fn next_save_seq() -> u64 {
    static SEQ: AtomicU64 = AtomicU64::new(1);
    SEQ.fetch_add(1, Ordering::Relaxed)
}

pub fn clamp_inspector_width(width: f32) -> f32 {
    if width.is_nan() || width == 0.0 {
        DEFAULT_INSPECTOR_WIDTH
    } else {
        width.clamp(INSPECTOR_WIDTH_RANGE.0, INSPECTOR_WIDTH_RANGE.1)
    }
}

/// Whether a saved frame is still usable on a display of `display_size`
/// (frames are relative to their display): its top strip is visible (at
/// least 100 × 20 px of it) and it is not too small.
pub fn frame_fits(frame: &WindowFrame, display_size: Size<Pixels>) -> bool {
    if frame.width < MIN_WINDOW.0 || frame.height < MIN_WINDOW.1 {
        return false;
    }
    let strip = Bounds::new(
        point(px(frame.x), px(frame.y)),
        size(px(frame.width), px(34.)),
    );
    let visible = strip.intersect(&Bounds::new(point(px(0.), px(0.)), display_size));
    visible.size.width >= px(100.) && visible.size.height >= px(20.)
}

/// The window frame and display to open with: the saved ones when the
/// display is still connected and the frame fits on it, otherwise `None`
/// (centred default).
pub fn initial_window(cx: &App) -> Option<(WindowBounds, Option<DisplayId>)> {
    let frame = Session::load()?.window?;
    let display = match frame.display {
        Some(id) => cx.displays().into_iter().find(|d| u32::from(d.id()) == id),
        None => cx.primary_display(),
    }?;
    if !frame_fits(&frame, display.bounds().size) {
        return None;
    }
    let bounds = Bounds::new(
        point(px(frame.x), px(frame.y)),
        size(px(frame.width), px(frame.height)),
    );
    let bounds = if frame.maximized {
        WindowBounds::Maximized(bounds)
    } else {
        WindowBounds::Windowed(bounds)
    };
    Some((bounds, frame.display.map(|_| display.id())))
}

/// The window's frame now (the restore frame when maximized or full screen).
fn window_frame(window: &Window, cx: &App) -> WindowFrame {
    let (bounds, maximized) = match window.window_bounds() {
        WindowBounds::Windowed(b) => (b, false),
        WindowBounds::Maximized(b) => (b, true),
        WindowBounds::Fullscreen(b) => (b, false),
    };
    WindowFrame {
        x: f32::from(bounds.origin.x),
        y: f32::from(bounds.origin.y),
        width: f32::from(bounds.size.width),
        height: f32::from(bounds.size.height),
        maximized,
        display: window.display(cx).map(|d| u32::from(d.id())),
    }
}

/// The periodic saver's state.
#[derive(Default)]
pub struct SessionSaver {
    last_saved: Option<Session>,
    pub(super) window: Option<WindowFrame>,
    pub(super) last_folder: Option<PathBuf>,
    _tick: Option<Task<()>>,
    _quit: Option<gpui::Subscription>,
}

impl Workspace {
    /// Build the panes from the saved session (or one tab on the last
    /// folder / home), then open `extra` (a folder handed over at launch)
    /// in a new tab. Starts the periodic saver.
    pub(super) fn restore_session(
        &mut self,
        extra: Option<TabLocation>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let saved = Session::load();
        let last_folder = saved.as_ref().and_then(|s| s.last_folder.clone());
        let check = saved.clone();
        let check_last = last_folder.clone();
        // A dead network mount must not freeze the launch.
        let task = cx.background_executor().spawn(async move {
            let session = check.and_then(|s| s.sanitize(|p| p.is_dir()));
            let last = check_last.filter(|p| p.is_dir());
            (session, last)
        });
        let (session, last_folder) = cx
            .background_executor()
            .block_with_timeout(RESTORE_CHECK_WAIT, task)
            .unwrap_or_else(|_| (saved.and_then(|s| s.sanitize(|_| true)), last_folder));

        self.chrome.session.last_folder = last_folder.clone();
        match session {
            Some(session) => {
                self.build_panes(&session, window, cx);
                if let Some(extra) = extra {
                    self.open_in_new_tab(extra, None, window, cx);
                }
            }
            None => {
                let location = extra.unwrap_or_else(|| {
                    TabLocation::Local(last_folder.unwrap_or_else(nf_core::places::home_dir))
                });
                let pane = cx.new(|cx| Pane::new(location, window, cx));
                self.insert_pane(0, pane, window, cx);
                self.activate_pane(0, window, cx);
            }
        }
        self.start_session_saver(window, cx);
    }

    fn build_panes(&mut self, session: &Session, window: &mut Window, cx: &mut Context<Self>) {
        for pane_session in &session.panes {
            let tabs: Vec<_> = pane_session
                .tabs
                .iter()
                .map(|t| {
                    let location = TabLocation::Local(t.path.clone());
                    let (view, sort) = (t.view, t.sort);
                    cx.new(|cx| Tab::restored(location, FolderView { view, sort }, cx))
                })
                .collect();
            let active = pane_session.active_tab;
            let pane = cx.new(|cx| Pane::with_tabs(tabs, active, window, cx));
            self.insert_pane(self.panes.len(), pane, window, cx);
        }
        self.chrome.split.ratio = session.split_ratio;
        self.chrome.inspector_width = session.inspector_width;
        self.activate_pane(session.active_pane, window, cx);
    }

    fn start_session_saver(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.chrome.session.window = Some(window_frame(window, cx));
        self.chrome.session._tick = Some(cx.spawn_in(window, async move |this, cx| loop {
            cx.background_executor().timer(SAVE_INTERVAL).await;
            let alive = this.update_in(cx, |ws, window, cx| {
                ws.chrome.session.window = Some(window_frame(window, cx));
                ws.save_session_if_changed(cx);
            });
            if alive.is_err() {
                break;
            }
        }));
        self.chrome.session._quit = Some(cx.on_app_quit(|ws, cx| {
            ws.save_session_now(cx, true);
            async {}
        }));
        let workspace = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            workspace
                .update(cx, |ws, cx| {
                    ws.chrome.session.window = Some(window_frame(window, cx));
                    ws.save_session_now(cx, true);
                })
                .ok();
            true
        });
    }

    /// The inspector's width, restored from the session (260–1100 px).
    pub fn inspector_width(&self) -> f32 {
        self.chrome.inspector_width
    }

    /// Set the inspector's width (saved with the session); a double-click
    /// on its grip resets it to [`DEFAULT_INSPECTOR_WIDTH`].
    pub fn set_inspector_width(&mut self, width: f32, cx: &mut Context<Self>) {
        self.chrome.inspector_width = clamp_inspector_width(width);
        cx.notify();
    }

    /// Remember the active tab's folder as the launch fallback.
    pub(super) fn note_last_folder(&mut self, cx: &App) {
        if let Some(path) = self.active_tab(cx).read(cx).location().local_path() {
            if self.chrome.session.last_folder.as_deref() != Some(path) {
                self.chrome.session.last_folder = Some(path.to_path_buf());
            }
        }
    }

    fn save_session_if_changed(&mut self, cx: &mut Context<Self>) {
        let session = Session::capture(self, cx);
        if self.chrome.session.last_saved.as_ref() == Some(&session) {
            return;
        }
        self.chrome.session.last_saved = Some(session.clone());
        let seq = next_save_seq();
        cx.background_executor()
            .spawn(async move {
                if let Err(e) = session.save(seq) {
                    log::error!("can't save the session: {e}");
                }
            })
            .detach();
    }

    /// Write the layout now (divider reset, window closing, quit).
    /// `blocking` writes on this thread, for when the app is going away.
    pub fn save_session_now(&mut self, cx: &mut Context<Self>, blocking: bool) {
        if !blocking {
            self.chrome.session.last_saved = None;
            self.save_session_if_changed(cx);
            return;
        }
        let session = Session::capture(self, cx);
        if let Err(e) = session.save(next_save_seq()) {
            log::error!("can't save the session: {e}");
        }
        self.chrome.session.last_saved = Some(session);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tab(path: &str) -> TabSession {
        TabSession {
            path: PathBuf::from(path),
            ..Default::default()
        }
    }

    #[test]
    fn format_tolerates_missing_fields() {
        let s: Session =
            serde_json::from_str(r#"{ "panes": [ { "tabs": [ { "path": "/tmp" } ] } ] }"#).unwrap();
        assert_eq!(s.panes[0].tabs[0].path, PathBuf::from("/tmp"));
        assert_eq!(s.panes[0].tabs[0].view, ViewMode::List);
        assert_eq!(s.window, None);
    }

    #[test]
    fn sanitize_drops_missing_folders_and_empty_panes() {
        let session = Session {
            panes: vec![
                PaneSession {
                    active_tab: 1,
                    tabs: vec![tab("/gone"), tab("/gone2")],
                },
                PaneSession {
                    active_tab: 2,
                    tabs: vec![tab("/a"), tab("/gone"), tab("/b")],
                },
            ],
            active_pane: 1,
            split_ratio: 0.95,
            inspector_width: 5000.0,
            ..Default::default()
        };
        let s = session
            .sanitize(|p| !p.to_string_lossy().starts_with("/gone"))
            .unwrap();
        assert_eq!(s.panes.len(), 1);
        assert_eq!(s.panes[0].tabs.len(), 2);
        // The active tab (/b) is still the active one.
        assert_eq!(s.panes[0].active_tab, 1);
        assert_eq!(s.active_pane, 0);
        assert_eq!(s.split_ratio, 0.8);
        assert_eq!(s.inspector_width, 1100.0);
    }

    #[test]
    fn sanitize_keeps_at_most_two_panes() {
        let pane = |p: &str| PaneSession {
            active_tab: 7,
            tabs: vec![tab(p)],
        };
        let session = Session {
            panes: vec![pane("/a"), pane("/b"), pane("/c")],
            active_pane: 9,
            ..Default::default()
        };
        let s = session.sanitize(|_| true).unwrap();
        assert_eq!(s.panes.len(), 2);
        assert_eq!(s.active_pane, 1);
        assert_eq!(s.panes[0].active_tab, 0);
        assert_eq!(s.split_ratio, 0.5);
        assert_eq!(s.inspector_width, DEFAULT_INSPECTOR_WIDTH);
        assert!(Session::default().sanitize(|_| true).is_none());
    }

    #[test]
    fn frames_must_be_visible() {
        let display = size(px(1440.), px(900.));
        let frame = WindowFrame {
            x: 100.0,
            y: 100.0,
            width: 1100.0,
            height: 720.0,
            maximized: false,
            display: None,
        };
        assert!(frame_fits(&frame, display));
        let off_screen = WindowFrame { x: 3000.0, ..frame };
        assert!(!frame_fits(&off_screen, display));
        let tiny = WindowFrame {
            width: 200.0,
            ..frame
        };
        assert!(!frame_fits(&tiny, display));
        let mostly_off = WindowFrame { x: 1400.0, ..frame };
        assert!(!frame_fits(&mostly_off, display));
    }
}
