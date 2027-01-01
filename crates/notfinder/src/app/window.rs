//! Opening main windows (spec 10 "Main window", "Several windows").

use std::ffi::CStr;

use gpui::{
    point, prelude::*, px, size, App, Bounds, DisplayId, Pixels, Size, TitlebarOptions,
    WindowBounds, WindowHandle, WindowKind, WindowOptions,
};

use crate::pane::TabLocation;
use crate::workspace::session::{self, WindowFrame};
use crate::workspace::session_store::{self, Start};
use crate::workspace::{windows, Workspace};

const DEFAULT_SIZE: (f32, f32) = (1100.0, 720.0);
const MIN_SIZE: (f32, f32) = (640.0, 400.0);
/// How far a new window is moved from the front one, down and right.
const CASCADE: f32 = 24.0;
/// Room for the menu bar at the top of a display.
const MENU_BAR: f32 = 40.0;

/// Open the main windows of the saved session (spec 11), plus `location` in
/// a new tab of the front one if given. At launch, and when a window is
/// needed while none is open.
pub fn restore_windows(mut location: Option<TabLocation>, cx: &mut App) {
    let mut opened = Vec::new();
    let mut without_place = 0;
    // The front one first: the first workspace also reconnects the servers.
    for (start, frame) in session_store::load(cx) {
        let bounds = frame
            .and_then(|frame| session::window_bounds(&frame, cx))
            .unwrap_or_else(|| {
                without_place += 1;
                centred(without_place - 1, cx)
            });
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

/// File › New Window: another window on the front window's folder, a step
/// down and to the right of it. Without an open window the last one comes
/// back, or all that Close All closed, as with a click on the Dock icon.
pub fn new_window(cx: &mut App) {
    let location = windows::front(cx).and_then(|front| {
        front
            .update(cx, |ws, _, cx| {
                ws.active_pane().read(cx).new_tab_location(cx)
            })
            .ok()
    });
    match location {
        Some(location) => open_in_new_window(location, cx),
        None => restore_windows(None, cx),
    }
    // The Dock menu leaves the app in the background. Only now that the
    // window is there: without one in the current Space, macOS would switch
    // to the Space of another window.
    cx.activate(true);
}

/// "Open in New Window": a window on `location`, placed as in
/// [`new_window`].
pub fn open_in_new_window(location: TabLocation, cx: &mut App) {
    let Some(front) = windows::front(cx) else {
        restore_windows(Some(location), cx);
        return;
    };
    let now = front.update(cx, |ws, window, cx| {
        (session::window_frame(window, cx), ws.inspector_width())
    });
    let Ok((frame, inspector_width)) = now else {
        return;
    };
    let taken: Vec<WindowFrame> = windows::all(cx)
        .into_iter()
        .filter_map(|w| {
            w.update(cx, |_, window, cx| session::window_frame(window, cx))
                .ok()
        })
        .collect();
    let display = match frame.display {
        Some(id) => cx.displays().into_iter().find(|d| u32::from(d.id()) == id),
        None => cx.primary_display(),
    };
    let bounds = display
        .map(|display| cascade(&frame, &taken, display.bounds().size))
        .and_then(|frame| session::window_bounds(&frame, cx))
        .unwrap_or_else(|| centred(taken.len(), cx));
    if let Some(handle) = open_window(Start::default(), Some(location), bounds, cx) {
        handle
            .update(cx, |ws, _, cx| ws.set_inspector_width(inspector_width, cx))
            .ok();
    }
}

/// The frame of a new window: `front`'s, moved by [`CASCADE`] until no
/// window in `taken` starts there. It goes back to the left or top edge
/// when it would leave the display; one that fills the display gets smaller
/// instead.
fn cascade(front: &WindowFrame, taken: &[WindowFrame], display: Size<Pixels>) -> WindowFrame {
    let (width, height) = (f32::from(display.width), f32::from(display.height));
    // (start, length) one step on, inside `room`; `edge` is where it starts over.
    let step = |start: f32, length: f32, edge: f32, room: f32| {
        let next = start + CASCADE;
        if next + length <= room {
            (next, length)
        } else if edge + CASCADE + length <= room {
            (edge, length)
        } else {
            (next, room - next)
        }
    };
    let mut frame = WindowFrame {
        maximized: false,
        ..*front
    };
    for _ in 0..=taken.len() {
        (frame.x, frame.width) = step(frame.x, frame.width, 0.0, width);
        (frame.y, frame.height) = step(frame.y, frame.height, MENU_BAR, height);
        let free = |other: &WindowFrame| {
            other.display != frame.display
                || (other.x - frame.x).abs() >= 1.0
                || (other.y - frame.y).abs() >= 1.0
        };
        if taken.iter().all(free) {
            break;
        }
    }
    frame
}

/// The place of a window without a saved one (or whose display is gone):
/// the middle of the main display, `steps` further down and to the right so
/// that several don't cover each other.
fn centred(steps: usize, cx: &App) -> (WindowBounds, Option<DisplayId>) {
    let mut bounds = Bounds::centered(None, size(px(DEFAULT_SIZE.0), px(DEFAULT_SIZE.1)), cx);
    let shift = px(CASCADE * (steps % 8) as f32);
    bounds.origin += point(shift, shift);
    (WindowBounds::Windowed(bounds), None)
}

/// GPUI's window classes: normal windows and pop-ups (`NF_DEV_ON_TOP`).
const WINDOW_CLASSES: [&CStr; 2] = [c"GPUIWindow", c"GPUIPanel"];

/// Keep GPUI 0.2.2 from freezing the app when a window comes to the front
/// while another app is active (see [`nf_macos::key_window`]). Call it once,
/// before the first window opens.
pub fn prevent_key_window_freeze() {
    for class in WINDOW_CLASSES {
        if !nf_macos::key_window::answer_false_key_windows(class) {
            log::error!("no window class {class:?}: the app may freeze when windows change");
        }
    }
}

fn open_window(
    start: Start,
    location: Option<TabLocation>,
    (window_bounds, display_id): (WindowBounds, Option<DisplayId>),
    cx: &mut App,
) -> Option<WindowHandle<Workspace>> {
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
            unsafe {
                nf_macos::drag::install_drop_badge_hook(view);
                nf_macos::promises::accept(view);
            }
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

#[cfg(test)]
mod tests {
    use super::*;

    const DISPLAY: Size<Pixels> = size(px(1440.), px(900.));

    fn frame(x: f32, y: f32, width: f32, height: f32) -> WindowFrame {
        WindowFrame {
            x,
            y,
            width,
            height,
            ..Default::default()
        }
    }

    /// GPUI registers its classes before `main`. If an update renames them
    /// or its handler, `nf_macos::key_window` does nothing: check whether
    /// GPUI has the fix by then, and remove ours if so.
    #[test]
    fn the_key_window_fix_finds_the_windows_of_gpui() {
        for class in WINDOW_CLASSES {
            assert!(
                nf_macos::key_window::answer_false_key_windows(class),
                "{class:?}"
            );
        }
    }

    #[test]
    fn a_new_window_is_a_step_down_and_right() {
        let front = WindowFrame {
            maximized: true,
            ..frame(100., 100., 1100., 700.)
        };
        assert_eq!(
            cascade(&front, &[front], DISPLAY),
            frame(124., 124., 1100., 700.)
        );
    }

    #[test]
    fn it_never_covers_another_window_exactly() {
        let front = frame(100., 100., 800., 500.);
        let taken = [front, frame(124., 124., 800., 500.)];
        assert_eq!(
            cascade(&front, &taken, DISPLAY),
            frame(148., 148., 800., 500.)
        );
        // On another display it doesn't.
        let elsewhere = WindowFrame {
            display: Some(7),
            ..taken[1]
        };
        assert_eq!(
            cascade(&front, &[front, elsewhere], DISPLAY),
            frame(124., 124., 800., 500.)
        );
    }

    #[test]
    fn it_starts_over_at_the_edge_of_the_display() {
        let front = frame(630., 380., 800., 500.);
        assert_eq!(
            cascade(&front, &[front], DISPLAY),
            frame(0., MENU_BAR, 800., 500.)
        );
    }

    #[test]
    fn next_to_a_window_that_fills_the_display_it_is_smaller() {
        let front = frame(0., MENU_BAR, 1440., 900. - MENU_BAR);
        let new = cascade(&front, &[front], DISPLAY);
        assert_eq!((new.x, new.y), (CASCADE, MENU_BAR + CASCADE));
        assert_eq!((new.x + new.width, new.y + new.height), (1440., 900.));
        assert!(session::frame_fits(&new, DISPLAY));
    }
}
