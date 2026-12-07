//! Creating the main window (spec 10 "Main window").

use gpui::{
    point, prelude::*, px, size, App, Bounds, TitlebarOptions, WindowBounds, WindowKind,
    WindowOptions,
};

use crate::pane::TabLocation;
use crate::workspace::Workspace;

const DEFAULT_SIZE: (f32, f32) = (1100.0, 720.0);
const MIN_SIZE: (f32, f32) = (640.0, 400.0);

/// Open the main window showing `location`.
pub fn open_main_window(location: TabLocation, cx: &mut App) {
    let bounds = Bounds::centered(None, size(px(DEFAULT_SIZE.0), px(DEFAULT_SIZE.1)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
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
        let workspace = cx.new(|cx| Workspace::new(location, window, cx));
        workspace
            .read(cx)
            .active_pane()
            .read(cx)
            .focus_active(window, cx);
        workspace
    });
    if let Err(e) = result {
        log::error!("can't open the main window: {e:#}");
    }
}
