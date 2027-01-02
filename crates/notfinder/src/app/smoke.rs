//! A keyboard smoke test for development and for agents that can't click:
//!
//! ```sh
//! NF_SMOKE_KEYS="down,down,shift-down,cmd-a,cmd-t,ctrl-tab,cmd-w" cargo run -- ~/Documents
//! ```
//!
//! After the window opens, each keystroke (GPUI syntax) is dispatched to the
//! main window like a real key press, the workspace state is logged
//! (`Workspace::debug_state`), and the app quits at the end. Set
//! `NF_SMOKE_DELAY_MS` to wait longer between keys (default 300). A step
//! `size:700x500` resizes the window instead of pressing a key;
//! `action:file::NewFolder` dispatches an action by name,
//! `action:sort-menu` / `action:view-menu` open the toolbar's menus,
//! `action:columns-menu` the column header's,
//! `action:eject:<mount point>` ejects that volume, and
//! `click:x:y`, `dblclick:x:y` and `rightclick:x:y` click at a point of the
//! window (in points, from its top left). `press:x:y`, `drag:x:y` and
//! `release:x:y` press the left button, move with it held and let go, one
//! step each, so a drag is drawn like a real one. `move:x:y` moves the
//! pointer there without a button (hover). `back:x:y` and `forward:x:y`
//! press the back and forward buttons of a mouse. `opt-` in front of a
//! mouse step holds ⌥ (`opt-dblclick:x:y`). `f19` is bound to nothing, so
//! it works as a pause; `pause:3000` waits that many milliseconds without
//! touching the window (to measure the app at rest).
//!
//! `file-enter:x:y`, `file-move:x:y` and `file-leave:x:y` drag files over
//! the window without dropping them, as the native drag does that a `press:`
//! and `drag:` on a name would have started. They carry the files of such a
//! drag, else those of `NF_SMOKE_FILES` (paths separated by `:`, like files
//! from another app), else some file. `file-move` rests there for half a
//! second and logs how often the drop highlight changed: more than once is a
//! flicker. `file-drop:x:y` lets go. It really moves or copies the files, so
//! use it with throwaway folders only; without a drag or `NF_SMOKE_FILES` it
//! does nothing. `NF_SMOKE_PROMISES=Hello.eml:Bye.eml` drags files that the
//! other app writes only after the drop, as Mail does with messages; one
//! whose name starts with `broken` never arrives. `NF_SMOKE_LINK` drags a web
//! address from a browser: `https://example.com|Its title`.
//!
//! With several main windows, `window:2` sends the next steps to the second
//! one opened (they start at the first) and brings it to the front.
//! `window:close` closes it as its red button does; an `action:` then goes to
//! the app, as from the menu bar without a window. `window:opt-close` clicks
//! that button with ⌥ held. `keycode:13:alt-cmd` presses a hardware key
//! (13 is W) as the keyboard does, so that it also reaches the menu bar; it
//! goes to the window in front. `menu:Window` logs the items of a menu, and
//! which of them are greyed. `open:/some/folder` hands
//! over a folder as macOS does for `open` and drops on the Dock icon,
//! `dock-click` clicks that icon, and `dock-quit` quits as its menu does.
//! `dock-menu` logs the items of its
//! right-click menu, `dock-menu:New Window` chooses one. `contrast:on` and
//! `contrast:off` turn "Increase contrast" of macOS on and off for this app
//! only (the setting of the Mac stays as it is).
//!
//! The question of the very first start (spec 40 F42) would take the keys of
//! every test with a new settings folder, so it doesn't come up here. Set
//! `NF_FIRST_START=1` to see it, also with settings that exist.

use std::time::Duration;

use gpui::{AnyWindowHandle, App, AppContext, Keystroke, WindowHandle};
use nf_macos::synthetic::{Dragged, FileDrag};

use crate::workspace::Workspace;

/// Whether to ask what the user is used to. `first_start`: nothing is saved
/// yet.
pub fn asks_at_first_start(first_start: bool) -> bool {
    let set = |name| std::env::var_os(name).is_some();
    set("NF_FIRST_START") || (first_start && !set("NF_SMOKE_KEYS"))
}

pub fn run_if_requested(cx: &mut App) {
    let Ok(keys) = std::env::var("NF_SMOKE_KEYS") else {
        return;
    };
    let delay = std::env::var("NF_SMOKE_DELAY_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(300);
    cx.spawn(async move |cx| {
        cx.background_executor()
            .timer(Duration::from_millis(1000))
            .await;
        // Every main window seen so far, in the order they were opened.
        let mut opened: Vec<WindowHandle<Workspace>> = Vec::new();
        note_opened(&mut opened, cx);
        let Some(mut window) = opened.first().map(|w| AnyWindowHandle::from(*w)) else {
            log::error!("smoke test: no window");
            return;
        };
        log_states("start", window, &opened, cx);
        for key in keys.split(',').map(str::trim).filter(|k| !k.is_empty()) {
            if let Some(ms) = key.strip_prefix("pause:").and_then(|ms| ms.parse().ok()) {
                cx.background_executor()
                    .timer(Duration::from_millis(ms))
                    .await;
                continue;
            } else if key == "window:close" {
                let view = cx
                    .update_window(window, |_, window, _| crate::ops::ns_view(window))
                    .ok()
                    .flatten();
                if let Some(view) = view {
                    // SAFETY: the window's own view, on the main thread.
                    unsafe { nf_macos::synthetic::close(view) };
                }
            } else if key == "window:opt-close" {
                let view = cx
                    .update_window(window, |_, window, _| crate::ops::ns_view(window))
                    .ok()
                    .flatten();
                if let Some(view) = view {
                    // SAFETY: the window's own view, on the main thread.
                    unsafe { nf_macos::synthetic::option_close(view) };
                }
            } else if let Some((code, modifiers)) = parse_keycode(key) {
                nf_macos::synthetic::press_key(code, modifiers);
            } else if let Some(number) = key.strip_prefix("window:") {
                let chosen = number.parse::<usize>().ok().and_then(|n| n.checked_sub(1));
                let Some(chosen) = chosen.and_then(|ix| opened.get(ix)) else {
                    log::error!("smoke test: no window {number:?}");
                    continue;
                };
                window = (*chosen).into();
                cx.update_window(window, |_, window, _| window.activate_window())
                    .ok();
            } else if let Some(state) = key.strip_prefix("contrast:") {
                crate::theme::pretend_increase_contrast(state == "on");
                nf_macos::synthetic::display_options_changed();
            } else if key == "dock-click" {
                nf_macos::synthetic::dock_click();
            } else if key == "dock-quit" {
                nf_macos::synthetic::terminate();
            } else if key == "dock-menu" {
                let items = nf_macos::synthetic::dock_menu_items();
                log::info!("smoke {key}: {}", items.join(" | "));
                continue;
            } else if let Some(title) = key.strip_prefix("dock-menu:") {
                if !nf_macos::synthetic::choose_in_dock_menu(title) {
                    log::error!("smoke test: no {title:?} in the Dock menu");
                }
            } else if let Some(path) = key.strip_prefix("open:") {
                nf_macos::synthetic::open_from_outside(std::path::Path::new(path));
            } else if let Some(title) = key.strip_prefix("menu:") {
                let items = nf_macos::synthetic::menu_items(title);
                log::info!("smoke {key}: {}", items.join(" | "));
                continue;
            } else if key.starts_with("action:") {
                let Some(action) = cx.update(|cx| parse_action(key, cx)).ok().flatten() else {
                    continue;
                };
                let sent = cx.update_window(window, |_, window, cx| {
                    window.dispatch_action(action.boxed_clone(), cx);
                });
                if sent.is_err() {
                    cx.update(|cx| cx.dispatch_action(&*action)).ok();
                }
            } else if let Some(step) = parse_mouse(key) {
                // Sent outside the GPUI update: AppKit hands it to GPUI at once.
                let view = cx
                    .update_window(window, |_, window, _| crate::ops::ns_view(window))
                    .ok()
                    .flatten();
                if let Some(view) = view {
                    use nf_macos::synthetic;
                    let MouseStep { kind, x, y, option } = step;
                    // SAFETY: the main window's own view, on the main thread.
                    unsafe {
                        match kind {
                            MouseKind::Click(clicks) => {
                                synthetic::click(view, x, y, clicks, option)
                            }
                            MouseKind::Button(event) => {
                                synthetic::mouse(view, event, x, y, 1, option)
                            }
                        }
                    }
                }
            } else if let Some((kind, x, y)) = parse_file_drag(key) {
                drag_file(window, kind, x, y, cx).await;
                // No redraw: it would hide a highlight that is left behind.
                cx.background_executor()
                    .timer(Duration::from_millis(delay))
                    .await;
                log_states(key, window, &opened, cx);
                continue;
            } else if let Some(size) = parse_size(key) {
                // "size:700x500" resizes the window (narrow-pane layouts).
                cx.update_window(window, |_, window, _| window.resize(size))
                    .ok();
                // AppKit applies the new size asynchronously.
                cx.background_executor()
                    .timer(Duration::from_millis(250))
                    .await;
            } else {
                let Ok(keystroke) = Keystroke::parse(key) else {
                    log::error!("smoke test: bad keystroke {key:?}");
                    continue;
                };
                cx.update_window(window, |_, window, cx| {
                    window.dispatch_keystroke(keystroke, cx);
                })
                .ok();
            }
            redraw_even_if_hidden(window, cx).await;
            cx.background_executor()
                .timer(Duration::from_millis(delay))
                .await;
            note_opened(&mut opened, cx);
            log_states(key, window, &opened, cx);
        }
        cx.update(super::quit::now).ok();
    })
    .detach();
}

/// Add the main windows that were opened since the last step.
fn note_opened(opened: &mut Vec<WindowHandle<Workspace>>, cx: &mut gpui::AsyncApp) {
    let all = cx.update(|cx| cx.windows()).unwrap_or_default();
    for window in all.iter().filter_map(|w| w.downcast::<Workspace>()) {
        if !opened.contains(&window) {
            opened.push(window);
        }
    }
}

/// Log the state of the window the steps go to; with several, of each one
/// that is open.
fn log_states(
    step: &str,
    target: AnyWindowHandle,
    opened: &[WindowHandle<Workspace>],
    cx: &mut gpui::AsyncApp,
) {
    let mut open = 0;
    for (ix, window) in opened.iter().enumerate() {
        let Ok(state) = window.read_with(cx, |ws, cx| ws.debug_state(cx)) else {
            continue;
        };
        open += 1;
        if opened.len() == 1 {
            log::info!("smoke {step}: {state}");
        } else {
            let to = if AnyWindowHandle::from(*window) == target {
                "*"
            } else {
                ""
            };
            log::info!("smoke {step}: window {}{to}: {state}", ix + 1);
        }
    }
    if open == 0 {
        log::info!("smoke {step}: no window");
    }
}

/// `action:<name>` → the action to dispatch: a registered action by its
/// name (`file::NewFolder`), or `sort-menu` / `view-menu` / `columns-menu`
/// for the toolbar's and the column header's menus (opened near the top
/// right of the window).
fn parse_action(key: &str, cx: &App) -> Option<Box<dyn gpui::Action>> {
    let name = key.strip_prefix("action:")?;
    let position = gpui::point(gpui::px(800.), gpui::px(80.));
    match name {
        "sort-menu" => Some(Box::new(crate::actions::listing::ShowSortMenu { position })),
        "view-menu" => Some(Box::new(crate::actions::listing::ShowViewMenu { position })),
        "columns-menu" => Some(Box::new(crate::actions::listing::ShowColumnsMenu {
            position,
        })),
        _ if name.starts_with("eject:") => {
            let path = std::path::PathBuf::from(name.strip_prefix("eject:")?);
            let name = nf_core::entry::display_name(&path);
            Some(Box::new(crate::actions::sidebar::EjectVolume {
                name,
                path,
            }))
        }
        _ => cx
            .build_action(name, None)
            .map_err(|e| log::error!("smoke test: action {name:?}: {e}"))
            .ok(),
    }
}

/// A mouse step: what, where (window points from the top left) and
/// whether ⌥ is held.
#[derive(Debug, PartialEq)]
struct MouseStep {
    kind: MouseKind,
    x: f64,
    y: f64,
    option: bool,
}

#[derive(Debug, PartialEq)]
enum MouseKind {
    /// That many clicks.
    Click(isize),
    /// A move, one press, move or release of a drag, or another button.
    Button(nf_macos::synthetic::Mouse),
}

/// `click:x:y`, `dblclick:x:y`, `move:x:y`, `press:x:y`, `drag:x:y`,
/// `release:x:y`, `rightclick:x:y`, `back:x:y`, `forward:x:y`, each
/// optionally with `opt-` in front (⌥ held; the other buttons ignore it).
fn parse_mouse(key: &str) -> Option<MouseStep> {
    use nf_macos::synthetic::Mouse;
    let (option, key) = match key.strip_prefix("opt-") {
        Some(rest) => (true, rest),
        None => (false, key),
    };
    let mut parts = key.split(':');
    let kind = match parts.next()? {
        "click" => MouseKind::Click(1),
        "dblclick" => MouseKind::Click(2),
        "move" => MouseKind::Button(Mouse::Move),
        "press" => MouseKind::Button(Mouse::Press),
        "drag" => MouseKind::Button(Mouse::Drag),
        "release" => MouseKind::Button(Mouse::Release),
        "rightclick" => MouseKind::Button(Mouse::Right),
        "back" => MouseKind::Button(Mouse::Back),
        "forward" => MouseKind::Button(Mouse::Forward),
        _ => return None,
    };
    let x = parts.next()?.trim().parse().ok()?;
    let y = parts.next()?.trim().parse().ok()?;
    Some(MouseStep { kind, x, y, option })
}

/// `keycode:13:alt-cmd` → the hardware key and its modifiers.
fn parse_keycode(key: &str) -> Option<(u16, nf_macos::synthetic::Modifiers)> {
    use nf_macos::synthetic::Modifiers;
    let (code, names) = key.strip_prefix("keycode:")?.split_once(':')?;
    let mut modifiers = Modifiers::empty();
    for name in names.split('-').filter(|name| !name.is_empty()) {
        modifiers |= match name {
            "cmd" => Modifiers::Command,
            "alt" => Modifiers::Option,
            "shift" => Modifiers::Shift,
            "ctrl" => Modifiers::Control,
            _ => return None,
        };
    }
    Some((code.parse().ok()?, modifiers))
}

/// `file-enter:x:y`, `file-move:x:y`, `file-leave:x:y`, `file-drop:x:y`.
fn parse_file_drag(key: &str) -> Option<(FileDrag, f64, f64)> {
    let (kind, point) = key.strip_prefix("file-")?.split_once(':')?;
    let (x, y) = point.split_once(':')?;
    let kind = match kind {
        "enter" => FileDrag::Enter,
        "move" => FileDrag::Move,
        "leave" => FileDrag::Leave,
        "drop" => FileDrag::Drop,
        _ => return None,
    };
    Some((kind, x.parse().ok()?, y.parse().ok()?))
}

/// One step of a file drag over `window`. A move is repeated for half a
/// second, as AppKit does while the pointer rests, and the drop highlights
/// of the sidebar and the panes are read before and after each repetition.
async fn drag_file(
    window: AnyWindowHandle,
    kind: FileDrag,
    x: f64,
    y: f64,
    cx: &mut gpui::AsyncApp,
) {
    let Some(dragged) = dragged(kind) else {
        log::error!("smoke test: nothing to drop; start a drag or set NF_SMOKE_FILES");
        return;
    };
    let highlights = |cx: &mut gpui::AsyncApp| {
        window
            .downcast::<Workspace>()
            .and_then(|ws| ws.read_with(cx, |ws, cx| ws.drop_highlights(cx)).ok())
            .unwrap_or_default()
    };
    let mut seen = vec![highlights(cx)];
    let mut operation = 0;
    for _ in 0..if kind == FileDrag::Move { 30 } else { 1 } {
        let view = cx
            .update_window(window, |_, window, _| crate::ops::ns_view(window))
            .ok()
            .flatten();
        if let Some(view) = view {
            // SAFETY: the main window's own view, on the main thread.
            operation = unsafe { nf_macos::synthetic::file_drag(view, kind, x, y, &dragged) };
        }
        seen.push(highlights(cx));
        cx.background_executor()
            .timer(Duration::from_millis(16))
            .await;
        seen.push(highlights(cx));
    }
    let changes = seen.windows(2).filter(|w| w[0] != w[1]).count();
    seen.dedup();
    seen.truncate(4);
    log::info!(
        "smoke file drag {kind:?}: {changes} highlight changes: {seen:?}, operation {operation}"
    );
}

/// The files a step of a file drag carries. Only a drop needs to know
/// which: for the others any file will do.
fn dragged(kind: FileDrag) -> Option<Dragged> {
    let dragged = nf_macos::drag::dragged_paths();
    if !dragged.is_empty() {
        return Some(Dragged::Files(dragged));
    }
    if let Some(names) = std::env::var("NF_SMOKE_PROMISES")
        .ok()
        .filter(|n| !n.is_empty())
    {
        return Some(Dragged::Promised(
            names.split(':').map(str::to_string).collect(),
        ));
    }
    if let Some(link) = std::env::var("NF_SMOKE_LINK")
        .ok()
        .filter(|l| !l.is_empty())
    {
        let (address, title) = link.split_once('|').unwrap_or((&link, ""));
        return Some(Dragged::Links(vec![(address.into(), title.into())]));
    }
    if let Some(files) = std::env::var_os("NF_SMOKE_FILES").filter(|f| !f.is_empty()) {
        return Some(Dragged::Files(std::env::split_paths(&files).collect()));
    }
    (kind != FileDrag::Drop).then(|| Dragged::Files(std::env::current_exe().into_iter().collect()))
}

/// `size:WxH` → a window content size.
fn parse_size(key: &str) -> Option<gpui::Size<gpui::Pixels>> {
    let (w, h) = key.strip_prefix("size:")?.split_once('x')?;
    Some(gpui::size(
        gpui::px(w.parse().ok()?),
        gpui::px(h.parse().ok()?),
    ))
}

/// macOS stops drawing windows that are covered or behind a locked screen,
/// so screenshots taken during a smoke run would show the first frame only.
/// Nudging the window size by a pixel and back makes AppKit redraw it.
async fn redraw_even_if_hidden(window: AnyWindowHandle, cx: &mut gpui::AsyncApp) {
    let Ok(original) = cx.update_window(window, |_, window, _| window.viewport_size()) else {
        return;
    };
    let nudged = gpui::size(original.width + gpui::px(1.), original.height);
    for size in [nudged, original] {
        cx.background_executor()
            .timer(Duration::from_millis(150))
            .await;
        cx.update_window(window, |_, window, _| window.resize(size))
            .ok();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nf_macos::synthetic::Mouse;

    fn step(kind: MouseKind, x: f64, y: f64, option: bool) -> Option<MouseStep> {
        Some(MouseStep { kind, x, y, option })
    }

    #[test]
    fn mouse_steps_parse() {
        assert_eq!(
            parse_mouse("click:10:20"),
            step(MouseKind::Click(1), 10.0, 20.0, false)
        );
        assert_eq!(
            parse_mouse("opt-dblclick:450:400"),
            step(MouseKind::Click(2), 450.0, 400.0, true)
        );
        assert_eq!(
            parse_mouse("press:1.5:2"),
            step(MouseKind::Button(Mouse::Press), 1.5, 2.0, false)
        );
        assert_eq!(
            parse_mouse("move:30:40"),
            step(MouseKind::Button(Mouse::Move), 30.0, 40.0, false)
        );
        assert_eq!(
            parse_mouse("opt-drag:500:400"),
            step(MouseKind::Button(Mouse::Drag), 500.0, 400.0, true)
        );
        assert_eq!(
            parse_mouse("release:500:400"),
            step(MouseKind::Button(Mouse::Release), 500.0, 400.0, false)
        );
        assert_eq!(
            parse_mouse("rightclick:80:680"),
            step(MouseKind::Button(Mouse::Right), 80.0, 680.0, false)
        );
        assert_eq!(
            parse_mouse("back:500:400"),
            step(MouseKind::Button(Mouse::Back), 500.0, 400.0, false)
        );
        assert_eq!(
            parse_mouse("forward:500:400"),
            step(MouseKind::Button(Mouse::Forward), 500.0, 400.0, false)
        );
    }

    #[test]
    fn file_drag_steps_parse() {
        assert_eq!(
            parse_file_drag("file-enter:10:20.5"),
            Some((FileDrag::Enter, 10.0, 20.5))
        );
        assert_eq!(
            parse_file_drag("file-leave:0:0"),
            Some((FileDrag::Leave, 0.0, 0.0))
        );
        assert_eq!(
            parse_file_drag("file-drop:1:2"),
            Some((FileDrag::Drop, 1.0, 2.0))
        );
        assert_eq!(parse_file_drag("file-throw:1:2"), None);
        assert_eq!(parse_file_drag("drag:1:2"), None);
    }

    #[test]
    fn hardware_keys_parse() {
        use nf_macos::synthetic::Modifiers;
        let (option, command) = (Modifiers::Option, Modifiers::Command);
        assert_eq!(
            parse_keycode("keycode:13:alt-cmd"),
            Some((13, option | command))
        );
        assert_eq!(parse_keycode("keycode:36:"), Some((36, Modifiers::empty())));
        assert_eq!(parse_keycode("keycode:13:super"), None);
        assert_eq!(parse_keycode("cmd-w"), None);
    }

    #[test]
    fn keys_are_not_mouse_steps() {
        assert_eq!(parse_mouse("down"), None);
        assert_eq!(parse_mouse("cmd-a"), None);
        assert_eq!(parse_mouse("size:700x500"), None);
        assert_eq!(parse_mouse("click:10"), None);
        assert_eq!(parse_mouse("opt-click:x:1"), None);
    }
}
