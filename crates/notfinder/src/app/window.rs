//! Opening main windows (spec 10 "Main window").

use gpui::{
    point, prelude::*, px, size, App, Bounds, DisplayId, TitlebarOptions, WindowBounds,
    WindowHandle, WindowKind, WindowOptions,
};

use crate::pane::TabLocation;
use crate::workspace::session;
use crate::workspace::session_store::{self, Start};
use crate::workspace::{windows, Workspace};

const DEFAULT_SIZE: (f32, f32) = (1100.0, 720.0);
const MIN_SIZE: (f32, f32) = (640.0, 400.0);

/// Open the main windows of the saved session (spec 11), plus `location` in
/// a new tab of the front one if given. At launch, and when a window is
/// needed while none is open.
pub fn restore_windows(mut location: Option<TabLocation>, cx: &mut App) {
    let mut opened = Vec::new();
    // The front one first: the first workspace also reconnects the servers.
    for (start, frame) in session_store::load(cx) {
        let bounds = frame.and_then(|frame| session::window_bounds(&frame, cx));
        opened.extend(open_window(start, location.take(), bounds, cx));
    }
    if opened.len() > 1 {
        // Each window came up in front of the one before.
        windows::arrange(&opened, cx);
        for handle in opened.iter().rev() {
            handle
                .update(cx, |_, window, _| window.activate_window())
                .ok();
        }
    }
}

/// Open a main window. `bounds`: where, else centred.
fn open_window(
    start: Start,
    location: Option<TabLocation>,
    bounds: Option<(WindowBounds, Option<DisplayId>)>,
    cx: &mut App,
) -> Option<WindowHandle<Workspace>> {
    let centred = Bounds::centered(None, size(px(DEFAULT_SIZE.0), px(DEFAULT_SIZE.1)), cx);
    let (window_bounds, display_id) = bounds.unwrap_or((WindowBounds::Windowed(centred), None));
    let options = WindowOptions {
        window_bounds: Some(window_bounds),
        display_id,
        titlebar: Some(TitlebarOptions {
            title: Some("NotFinder".into()),
            appears_transparent: true,
            // Centered vertically in the 34 px title strip.
            traffic_light_position: Some(point(px(12.), px(11.))),
        }),
        focus: true,
        show: true,
        // NF_DEV_ON_TOP=1 floats the window above others so it keeps drawing
        // (macOS stops redrawing covered windows) while tests take screenshots.
        kind: if std::env::var_os("NF_DEV_ON_TOP").is_some() {
            WindowKind::PopUp
        } else {
            WindowKind::Normal
        },
        is_movable: true,
        app_id: Some("io.github.pendelinp.notfinder".into()),
        window_min_size: Some(size(px(MIN_SIZE.0), px(MIN_SIZE.1))),
        ..Default::default()
    };
    let result = cx.open_window(options, |window, cx| {
        if let Some(view) = crate::ops::ns_view(window) {
            // SAFETY: the window's own content view, on the main thread.
            unsafe { nf_macos::drag::install_drop_badge_hook(view) };
        }
        let workspace = cx.new(|cx| Workspace::new(start, location, window, cx));
        workspace
            .read(cx)
            .active_pane()
            .read(cx)
            .focus_active(window, cx);
        workspace
    });
    result
        .map_err(|e| log::error!("can't open the main window: {e:#}"))
        .ok()
}
