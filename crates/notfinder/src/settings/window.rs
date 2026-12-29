//! Opening Settings (docs/specs/34-settings.md §1–2): a window of its own
//! (default) or a tab in the main window ("Open Settings in a tab").
//! Pressing ⌘, again focuses what is already open.

use gpui::{
    prelude::*, px, size, AnyWindowHandle, App, AppContext, Bounds, Entity, FocusHandle, Focusable,
    Global, TitlebarOptions, WeakEntity, Window, WindowBounds, WindowHandle, WindowKind,
    WindowOptions,
};
use nf_i18n::tr;

use super::SettingsView;
use crate::pane::TabLocation;
use crate::workspace::{windows, Workspace};

const WINDOW_SIZE: (f32, f32) = (760., 560.);
const MIN_SIZE: (f32, f32) = (600., 400.);

/// The open Settings window, if any.
#[derive(Default)]
struct SettingsWindow(Option<WindowHandle<SettingsView>>);

impl Global for SettingsWindow {}

/// The one view shown by every Settings tab.
#[derive(Default)]
struct TabView(Option<WeakEntity<SettingsView>>);

impl Global for TabView {}

fn in_tab(cx: &App) -> bool {
    crate::prefs::prefs(cx).explorer.open_settings_in_tab
}

/// ⌘, without a main window in focus (the Settings window or no window):
/// in tab mode, go to the Settings tab or add one to the front main window;
/// otherwise, or without a main window, the Settings window.
pub fn open(cx: &mut App) {
    if in_tab(cx) {
        if let Some(handle) = with_tab(cx).or_else(|| windows::front(cx)) {
            let opened = handle.update(cx, |ws, window, cx| {
                window.activate_window();
                ws.open_settings_tab(window, cx);
            });
            if opened.is_ok() {
                cx.activate(true);
                return;
            }
        }
    }
    open_window(cx);
}

/// The main window that has a Settings tab. Read it outside an update of a
/// main window.
fn with_tab(cx: &App) -> Option<WindowHandle<Workspace>> {
    windows::all(cx)
        .into_iter()
        .find(|handle| handle.read(cx).is_ok_and(|ws| ws.has_settings_tab(cx)))
}

/// ⌘, in a main window. There is one Settings tab for the app: its view
/// can only take keys in one window.
pub fn open_from_workspace(ws: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    if in_tab(cx) {
        if ws.has_settings_tab(cx) {
            ws.open_settings_tab(window, cx);
        } else {
            // Later: this window can't be read during its own update.
            cx.defer(open);
        }
    } else {
        open_window(cx);
    }
}

/// Bring the Settings window to the front, or open it centred on screen.
pub fn open_window(cx: &mut App) {
    if let Some(handle) = cx.try_global::<SettingsWindow>().and_then(|g| g.0) {
        if handle
            .update(cx, |_, window, _| window.activate_window())
            .is_ok()
        {
            cx.activate(true);
            return;
        }
    }
    let bounds = Bounds::centered(None, size(px(WINDOW_SIZE.0), px(WINDOW_SIZE.1)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some(tr("Settings").into()),
            appears_transparent: false,
            traffic_light_position: None,
        }),
        focus: true,
        show: true,
        kind: WindowKind::Normal,
        is_movable: true,
        is_resizable: true,
        is_minimizable: true,
        app_id: Some("io.github.pendelinp.notfinder".into()),
        window_min_size: Some(size(px(MIN_SIZE.0), px(MIN_SIZE.1))),
        ..Default::default()
    };
    let result = cx.open_window(options, |window, cx| {
        let view = cx.new(|cx| {
            cx.observe_global_in::<crate::language::LanguageGlobal>(window, |_, window, _| {
                window.set_window_title(tr("Settings"));
            })
            .detach();
            SettingsView::new(true, cx)
        });
        window.focus(&view.focus_handle(cx));
        view
    });
    match result {
        Ok(handle) => {
            cx.set_global(SettingsWindow(Some(handle)));
            cx.activate(true);
        }
        Err(e) => log::error!("can't open the Settings window: {e:#}"),
    }
}

/// The Settings window's view, else the Settings tab's view, with the
/// window it is drawn in.
pub(super) fn current_view(cx: &App) -> Option<(Entity<SettingsView>, AnyWindowHandle)> {
    if let Some(handle) = cx.try_global::<SettingsWindow>().and_then(|g| g.0) {
        if let Ok(view) = handle.entity(cx) {
            return Some((view, handle.into()));
        }
    }
    let view = cx
        .try_global::<TabView>()
        .and_then(|g| g.0.as_ref())
        .and_then(WeakEntity::upgrade)?;
    let window = view.read(cx).window?;
    Some((view, window))
}

/// Close the Settings window, if it is open.
pub(super) fn close_window(cx: &mut App) {
    if let Some(handle) = cx.try_global::<SettingsWindow>().and_then(|g| g.0) {
        handle
            .update(cx, |_, window, _| window.remove_window())
            .ok();
        cx.set_global(SettingsWindow(None));
    }
}

/// The view for a Settings tab (created on first use; all Settings tabs
/// share it).
pub fn tab_view(cx: &mut App) -> Entity<SettingsView> {
    if let Some(view) = cx
        .try_global::<TabView>()
        .and_then(|g| g.0.as_ref())
        .and_then(WeakEntity::upgrade)
    {
        return view;
    }
    let view = cx.new(|cx| SettingsView::new(false, cx));
    cx.set_global(TabView(Some(view.downgrade())));
    view
}

/// What to focus when a Settings tab is shown.
pub fn tab_focus_handle(location: &TabLocation, cx: &App) -> Option<FocusHandle> {
    if !matches!(location, TabLocation::Settings) {
        return None;
    }
    cx.try_global::<TabView>()
        .and_then(|g| g.0.as_ref())
        .and_then(WeakEntity::upgrade)
        .map(|view| view.focus_handle(cx))
}
