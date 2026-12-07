//! A keyboard smoke test for development and for agents that can't click:
//!
//! ```sh
//! NF_SMOKE_KEYS="down,down,shift-down,cmd-a,cmd-t,ctrl-tab,cmd-w" cargo run -- ~/Documents
//! ```
//!
//! After the window opens, each keystroke (GPUI syntax) is dispatched to the
//! main window like a real key press, the workspace state is logged
//! (`Workspace::debug_state`), and the app quits at the end. Set
//! `NF_SMOKE_DELAY_MS` to wait longer between keys (default 300).

use std::time::Duration;

use gpui::{App, AppContext, Keystroke};

use crate::workspace::Workspace;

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
        let Some(window) = cx.update(|cx| cx.windows().first().copied()).ok().flatten() else {
            log::error!("smoke test: no window");
            return;
        };
        let log_state = |label: &str, cx: &mut gpui::AsyncApp| {
            let state = window
                .downcast::<Workspace>()
                .and_then(|ws| ws.read_with(cx, |ws, cx| ws.debug_state(cx)).ok())
                .unwrap_or_default();
            log::info!("smoke {label}: {state}");
        };
        log_state("start", cx);
        for key in keys.split(',').map(str::trim).filter(|k| !k.is_empty()) {
            let Ok(keystroke) = Keystroke::parse(key) else {
                log::error!("smoke test: bad keystroke {key:?}");
                continue;
            };
            cx.update_window(window, |_, window, cx| {
                window.dispatch_keystroke(keystroke, cx);
            })
            .ok();
            cx.background_executor()
                .timer(Duration::from_millis(delay))
                .await;
            log_state(key, cx);
        }
        cx.update(|cx| cx.quit()).ok();
    })
    .detach();
}
