//! Developer tools for agents and tests that can't use a mouse:
//!
//! ```sh
//! NF_SETTINGS_PAGE=keybinds NF_SETTINGS_SCRIPT="record:tab.new;key:cmd-shift-y;reopen:" cargo run
//! ```
//!
//! * `NF_SETTINGS_PAGE=<page>[:<section>]` opens Settings on that page at
//!   launch (see `SettingsView::open_requested_page`).
//! * `NF_SETTINGS_STATE=record:<id>` or `hex:<target>` starts Settings with
//!   that shortcut being recorded or that colour field being edited.
//! * `NF_SETTINGS_SCRIPT` runs steps once the first Settings view is drawn,
//!   separated by `;`, each logged: `page:<General|Keybinds|Customization>`,
//!   `section:<n>`, `search:<query>` (type into the search field),
//!   `record:<action id>` (click that shortcut chip),
//!   `hex:<background|text|hover|row|alternate-row|menu-background|menu-text>`
//!   (click that field), `preset:<name>` (click a preset card), `key:<keystroke>` (a key
//!   press in the Settings view's window, GPUI syntax), `open:` (⌘, outside
//!   a main window), `reopen:` (close the Settings window and open it again,
//!   so its first frame shows the current state even when macOS doesn't
//!   redraw covered windows), `log:` (the main window's state) and
//!   `wait:<ms>`.

use std::time::Duration;

use gpui::{App, AppContext, Entity, Keystroke};

use super::capture::{Capture, HexTarget};
use super::{Page, SettingsView};

#[derive(Clone, Debug, PartialEq)]
enum Step {
    Page(String),
    Section(usize),
    Search(String),
    Record(String),
    Hex(HexTarget),
    Preset(String),
    Key(String),
    Open,
    Reopen,
    CheckUpdate,
    About,
    Reference,
    Log,
    Wait(u64),
}

fn hex_target(name: &str) -> Option<HexTarget> {
    Some(match name {
        "background" => HexTarget::Background,
        "text" => HexTarget::Text,
        "hover" => HexTarget::Hover,
        "row" => HexTarget::Row,
        "alternate-row" => HexTarget::AlternateRow,
        "menu-background" => HexTarget::MenuBackground,
        "menu-text" => HexTarget::MenuText,
        _ => return None,
    })
}

fn parse(script: &str) -> Vec<Step> {
    script
        .split(';')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .filter_map(|step| {
            let (kind, arg) = step.split_once(':')?;
            let parsed = match kind {
                "page" => Some(Step::Page(arg.to_string())),
                "section" => arg.parse().ok().map(Step::Section),
                "search" => Some(Step::Search(arg.to_string())),
                "record" => Some(Step::Record(arg.to_string())),
                "hex" => hex_target(arg).map(Step::Hex),
                "preset" => Some(Step::Preset(arg.to_string())),
                "key" => Some(Step::Key(arg.to_string())),
                "open" => Some(Step::Open),
                "reopen" => Some(Step::Reopen),
                "check-update" => Some(Step::CheckUpdate),
                "about" => Some(Step::About),
                "reference" => Some(Step::Reference),
                "log" => Some(Step::Log),
                "wait" => arg.parse().ok().map(Step::Wait),
                _ => None,
            };
            if parsed.is_none() {
                log::error!("settings script: bad step {step:?}");
            }
            parsed
        })
        .collect()
}

/// The capture `NF_SETTINGS_STATE` asks for.
pub fn requested_state() -> Option<Capture> {
    let state = std::env::var("NF_SETTINGS_STATE").ok()?;
    let (kind, arg) = state.split_once(':')?;
    match kind {
        "record" => {
            let id = crate::actions::registry()
                .into_iter()
                .find(|a| a.id == arg)?
                .id;
            Some(Capture::Record { id })
        }
        "hex" => Some(Capture::Hex {
            target: hex_target(arg)?,
            typed: String::new(),
            error: false,
        }),
        _ => None,
    }
}

fn with_view(
    cx: &mut App,
    f: impl FnOnce(Entity<SettingsView>, &mut gpui::Window, &mut App) -> bool,
) -> bool {
    let Some((view, window)) = super::window::current_view(cx) else {
        return false;
    };
    cx.update_window(window, |_, window, cx| f(view, window, cx))
        .unwrap_or(false)
}

fn run_step(step: &Step, cx: &mut App) -> bool {
    match step {
        Step::Page(name) => {
            let Some(page) = Page::ALL
                .into_iter()
                .find(|p| p.title().eq_ignore_ascii_case(name))
            else {
                return false;
            };
            with_view(cx, |view, _, cx| {
                view.update(cx, |v, cx| v.show_page(page, cx));
                true
            })
        }
        Step::Section(i) => with_view(cx, |view, _, cx| {
            view.update(cx, |v, cx| v.show_section(*i, cx));
            true
        }),
        Step::Search(query) => with_view(cx, |view, _, cx| {
            view.update(cx, |v, cx| {
                v.search
                    .update(cx, |input, cx| input.set_text(query.clone(), cx));
                v.query = query.clone();
                cx.notify();
            });
            true
        }),
        Step::Record(id) => {
            let Some(id) = crate::actions::registry()
                .into_iter()
                .find(|a| a.id == id)
                .map(|a| a.id)
            else {
                return false;
            };
            with_view(cx, |view, window, cx| {
                view.update(cx, |v, cx| {
                    v.start_capture(Capture::Record { id }, window, cx)
                });
                true
            })
        }
        Step::Hex(target) => with_view(cx, |view, window, cx| {
            let capture = Capture::Hex {
                target: *target,
                typed: String::new(),
                error: false,
            };
            view.update(cx, |v, cx| v.start_capture(capture, window, cx));
            true
        }),
        Step::Preset(name) => {
            crate::theme::choose_preset(name, cx);
            true
        }
        Step::Key(key) => {
            let Ok(keystroke) = Keystroke::parse(key) else {
                return false;
            };
            with_view(cx, |_, window, cx| {
                window.dispatch_keystroke(keystroke, cx);
                true
            })
        }
        Step::Open => {
            super::open(cx);
            true
        }
        Step::Reopen => {
            // The new view starts on the same page and section (a covered
            // window only shows its first frame).
            if let Some((view, _)) = super::window::current_view(cx) {
                let view = view.read(cx);
                let section = view.section.map(|s| s.to_string()).unwrap_or_default();
                std::env::set_var(
                    "NF_SETTINGS_PAGE",
                    format!("{}:{section}", view.page.title()),
                );
            }
            super::window::close_window(cx);
            super::window::open_window(cx);
            true
        }
        Step::About => {
            crate::workspace::about::show(cx);
            true
        }
        Step::Reference => {
            // The F1 reference in a window of its own, to look at it.
            let options = gpui::WindowOptions {
                window_bounds: Some(gpui::WindowBounds::Windowed(gpui::Bounds::centered(
                    None,
                    gpui::size(gpui::px(540.), gpui::px(580.)),
                    cx,
                ))),
                ..Default::default()
            };
            cx.open_window(options, |window, cx| {
                cx.new(|cx| super::shortcuts::ShortcutReference::new(window, cx))
            })
            .is_ok()
        }
        Step::CheckUpdate => {
            crate::updater::check(true, cx);
            true
        }
        Step::Log => {
            for window in cx.windows() {
                if let Some(ws) = window.downcast::<crate::workspace::Workspace>() {
                    if let Ok(state) = ws.read_with(cx, |ws, cx| ws.debug_state(cx)) {
                        log::info!("settings script: main window: {state}");
                    }
                }
            }
            true
        }
        Step::Wait(_) => true,
    }
}

/// Run `NF_SETTINGS_SCRIPT`, if set (once per process).
pub fn run_if_requested(cx: &mut App) {
    static STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    let Ok(script) = std::env::var("NF_SETTINGS_SCRIPT") else {
        return;
    };
    if STARTED.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    let steps = parse(&script);
    cx.spawn(async move |cx| {
        cx.background_executor()
            .timer(Duration::from_millis(800))
            .await;
        for step in steps {
            if let Step::Wait(ms) = step {
                cx.background_executor()
                    .timer(Duration::from_millis(ms))
                    .await;
                continue;
            }
            let ok = cx.update(|cx| run_step(&step, cx)).unwrap_or(false);
            log::info!(
                "settings script: {step:?} ({})",
                if ok { "ok" } else { "failed" }
            );
            cx.background_executor()
                .timer(Duration::from_millis(150))
                .await;
        }
        log::info!("settings script: done");
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_steps() {
        assert_eq!(
            parse("page:keybinds; record:tab.new ;key:cmd-shift-n;wait:300;hex:menu-text;reopen:;bogus:1"),
            vec![
                Step::Page("keybinds".into()),
                Step::Record("tab.new".into()),
                Step::Key("cmd-shift-n".into()),
                Step::Wait(300),
                Step::Hex(HexTarget::MenuText),
                Step::Reopen,
            ]
        );
    }
}
