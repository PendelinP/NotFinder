//! What is saved of one main window, and rebuilding it: the tab layout and
//! the window frame (spec 11 "Session save and restore", spec 10 "Main
//! window"). `session_store.rs` keeps the file.

use std::path::{Path, PathBuf};

use gpui::{
    point, px, size, App, AppContext, Bounds, Context, DisplayId, Pixels, Size, Window,
    WindowBounds,
};
use nf_core::SortSpec;
use serde::{Deserialize, Serialize};

use super::session_store::Start;
use super::Workspace;
use crate::folder_views::FolderView;
use crate::listing::ViewMode;
use crate::pane::split::{clamp_ratio, MAX_PANES};
use crate::pane::tab::Tab;
use crate::pane::{Pane, TabLocation};

pub const DEFAULT_INSPECTOR_WIDTH: f32 = 380.0;
pub const INSPECTOR_WIDTH_RANGE: (f32, f32) = (260.0, 1100.0);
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
    fn capture(workspace: &Workspace, frame: WindowFrame, cx: &App) -> Session {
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
            window: Some(frame),
            last_folder: workspace.chrome.last_folder.clone(),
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

/// The bounds and display to open a window at `frame` with: `None` (centred
/// default) when the display isn't connected any more or the frame doesn't
/// fit on it.
pub fn window_bounds(frame: &WindowFrame, cx: &App) -> Option<(WindowBounds, Option<DisplayId>)> {
    let display = match frame.display {
        Some(id) => cx.displays().into_iter().find(|d| u32::from(d.id()) == id),
        None => cx.primary_display(),
    }?;
    if !frame_fits(frame, display.bounds().size) {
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
pub fn window_frame(window: &Window, cx: &App) -> WindowFrame {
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

impl Workspace {
    /// Build the panes from what the window had (or one tab on its last
    /// folder / home), then open `extra` (a folder handed over at launch)
    /// in a new tab.
    pub(super) fn restore_session(
        &mut self,
        start: Start,
        extra: Option<TabLocation>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Start {
            session,
            last_folder,
        } = start;
        self.chrome.last_folder = last_folder.clone();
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
        self.keep_session_on_close(window, cx);
    }

    /// The window as it is now, to be saved.
    pub(super) fn capture_session(&self, window: &Window, cx: &App) -> Session {
        Session::capture(self, window_frame(window, cx), cx)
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
            if self.chrome.last_folder.as_deref() != Some(path) {
                self.chrome.last_folder = Some(path.to_path_buf());
            }
        }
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
