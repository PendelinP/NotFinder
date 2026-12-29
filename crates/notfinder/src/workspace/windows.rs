//! The open main windows, the most recently used first (spec 10 "Several
//! windows").
//!
//! Whoever needs "the" main window asks here. [`front`] is the one the user
//! worked in last. It stays the same while the Settings window or another
//! app is in front, so toasts, folders from outside and Settings land where
//! the user expects them. `App::active_window` can't tell: it is empty while
//! NotFinder is in the background, and `App::windows` is in no useful order.

use gpui::{App, Context, Entity, Global, Subscription, WeakEntity, Window, WindowHandle};

use super::Workspace;

struct MainWindow {
    handle: WindowHandle<Workspace>,
    workspace: WeakEntity<Workspace>,
}

/// Front to back.
#[derive(Default)]
struct MainWindows(Vec<MainWindow>);

impl Global for MainWindows {}

/// Forget windows when they are closed. Call once at launch.
pub fn init(cx: &mut App) {
    cx.set_global(MainWindows::default());
    cx.on_window_closed(|cx| {
        let open = cx.windows();
        let list = &mut cx.global_mut::<MainWindows>().0;
        let before = list.len();
        list.retain(|w| open.contains(&w.handle.into()));
        if list.len() != before {
            front_changed(cx);
        }
    })
    .detach();
}

/// Add the window of a new workspace, in front of the others. Keep the
/// subscription as long as the workspace.
pub(super) fn register(window: &mut Window, cx: &mut Context<Workspace>) -> Subscription {
    let subscription = cx.observe_window_activation(window, |_, window, cx| {
        if window.is_window_active() {
            bring_to_front(window, cx);
        }
    });
    if let Some(handle) = window.window_handle().downcast::<Workspace>() {
        let workspace = cx.weak_entity();
        let new = MainWindow { handle, workspace };
        cx.default_global::<MainWindows>().0.insert(0, new);
        front_changed(cx);
    }
    subscription
}

fn bring_to_front(window: &Window, cx: &mut App) {
    let handle = window.window_handle();
    let list = &mut cx.default_global::<MainWindows>().0;
    if move_to_front(list, |w| handle == w.handle.into()) {
        front_changed(cx);
    }
}

/// Put the windows in `order`, front to back (after restoring them).
pub fn arrange(order: &[WindowHandle<Workspace>], cx: &mut App) {
    cx.default_global::<MainWindows>().0.sort_by_key(|w| {
        order
            .iter()
            .position(|handle| *handle == w.handle)
            .unwrap_or(usize::MAX)
    });
    front_changed(cx);
}

/// Move the item `is_it` accepts to the front; whether that changed
/// anything.
fn move_to_front<T>(list: &mut [T], is_it: impl Fn(&T) -> bool) -> bool {
    match list.iter().position(is_it) {
        Some(index) if index > 0 => {
            list[..=index].rotate_right(1);
            true
        }
        _ => false,
    }
}

/// The toasts move to the new front window.
fn front_changed(cx: &mut App) {
    crate::toasts::moved(cx);
    cx.defer(|cx| cx.refresh_windows());
}

/// The main window the user worked in last, if one is open.
pub fn front(cx: &App) -> Option<WindowHandle<Workspace>> {
    all(cx).into_iter().next()
}

/// Whether `window` is the [`front`] main window.
pub fn is_front(window: &Window, cx: &App) -> bool {
    front(cx).is_some_and(|front| window.window_handle() == front.into())
}

/// Every open main window, front to back.
pub fn all(cx: &App) -> Vec<WindowHandle<Workspace>> {
    cx.try_global::<MainWindows>()
        .map(|list| list.0.iter().map(|w| w.handle).collect())
        .unwrap_or_default()
}

/// The workspaces of every open main window, front to back. Unlike the
/// window handles they can also be read from inside one of the windows.
pub fn workspaces(cx: &App) -> Vec<Entity<Workspace>> {
    cx.try_global::<MainWindows>()
        .map(|list| {
            list.0
                .iter()
                .filter_map(|w| w.workspace.upgrade())
                .collect()
        })
        .unwrap_or_default()
}

/// The window `workspace` is shown in.
pub fn window_of(workspace: &WeakEntity<Workspace>, cx: &App) -> Option<WindowHandle<Workspace>> {
    cx.try_global::<MainWindows>()?
        .0
        .iter()
        .find(|w| w.workspace == *workspace)
        .map(|w| w.handle)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_used_window_moves_to_the_front() {
        let mut list = ["a", "b", "c", "d"];
        assert!(move_to_front(&mut list, |w| *w == "c"));
        assert_eq!(list, ["c", "a", "b", "d"]);
        assert!(!move_to_front(&mut list, |w| *w == "c"));
        assert!(!move_to_front(&mut list, |w| *w == "gone"));
        assert_eq!(list, ["c", "a", "b", "d"]);
    }
}
