//! Quitting (spec 20 "Progress and cancellation"): while files are copied or
//! moved, NotFinder asks first, and stops them properly, so that nothing
//! half-copied stays behind. It doesn't matter how the app is asked to quit:
//! ⌘Q, the menu of its Dock icon, logging out.

use std::ffi::CStr;
use std::time::{Duration, Instant};

use gpui::{App, AppContext, Global, SharedString};
use nf_i18n::{tf, tr};

use crate::dialogs::confirm::ConfirmDialog;
use crate::ops::jobs;
use crate::workspace::overlays::Placement;
use crate::workspace::windows;

/// The class of GPUI's app delegate.
const DELEGATE: &CStr = c"GPUIApplicationDelegate";
/// Jobs that are done within this time need no question.
const PATIENCE: Duration = Duration::from_millis(500);
/// Quit at the latest this long after the jobs were stopped: one that waits
/// for a drive that is gone may never answer.
const STOP_LIMIT: Duration = Duration::from_secs(10);
const POLL: Duration = Duration::from_millis(50);

/// Nothing keeps the app open any more.
struct Decided;

impl Global for Decided {}

pub fn init(cx: &mut App) {
    let app = cx.to_async();
    let may_quit = move || app.update(may_quit).unwrap_or(true);
    if !nf_macos::quit::ask_first(DELEGATE, may_quit) {
        log::error!("can't ask before quitting");
    }
}

/// Quit without asking.
pub fn now(cx: &mut App) {
    cx.set_global(Decided);
    cx.quit();
}

/// Whether the app can quit right now. If not, this sees to the rest.
fn may_quit(cx: &mut App) -> bool {
    if cx.has_global::<Decided>() || jobs::running(cx).is_empty() {
        return true;
    }
    cx.spawn(async move |cx| {
        let done = wait_for_jobs(PATIENCE, cx).await;
        cx.update(|cx| if done { now(cx) } else { ask(cx) }).ok();
    })
    .detach();
    false
}

/// Wait until no job runs, at most for `limit`. Returns whether that is so.
async fn wait_for_jobs(limit: Duration, cx: &mut gpui::AsyncApp) -> bool {
    let started = Instant::now();
    loop {
        let done = cx.update(|cx| jobs::running(cx).is_empty()).unwrap_or(true);
        if done || started.elapsed() >= limit {
            return done;
        }
        cx.background_executor().timer(POLL).await;
    }
}

fn ask(cx: &mut App) {
    let Some(message) = question(&jobs::running(cx)) else {
        return now(cx);
    };
    // Copies go on after the last window is closed.
    if windows::front(cx).is_none() {
        super::window::restore_windows(None, cx);
    }
    let Some(front) = windows::front(cx) else {
        return;
    };
    cx.activate(true);
    front
        .update(cx, |ws, window, cx| {
            window.activate_window();
            let dialog = cx.new(|cx| {
                ConfirmDialog::new(
                    tr("Stop and quit?"),
                    message,
                    tr("Stop and Quit"),
                    true,
                    |_, cx| stop_and_quit(cx),
                    cx,
                )
            });
            ws.show_overlay(dialog, Placement::Modal, window, cx);
        })
        .ok();
}

/// What the question says about the jobs called `running`; `None` without any.
fn question(running: &[SharedString]) -> Option<String> {
    match running {
        [] => None,
        [label] => Some(tf!(
            "“{label}” is still running. Finished items stay, a half-copied one \
             is removed again."
        )),
        _ => {
            let n = running.len();
            Some(tf!(
                "{n} operations are still running. Finished items stay, \
                 half-copied ones are removed again."
            ))
        }
    }
}

fn stop_and_quit(cx: &mut App) {
    jobs::stop_all(cx);
    cx.spawn(async move |cx| {
        if !wait_for_jobs(STOP_LIMIT, cx).await {
            log::warn!("quitting although a job didn't stop");
        }
        cx.update(now).ok();
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_question_names_what_is_running() {
        assert_eq!(question(&[]), None);
        let one = question(&["Copying 1 item to Backup".into()]).unwrap();
        assert!(one.starts_with("“Copying 1 item to Backup” is still running."));
        let two = question(&["Copying 1 item to A".into(), "Deleting 3 items".into()]);
        assert!(two.unwrap().starts_with("2 operations are still running."));
    }
}
