//! "Increase contrast" of macOS (docs/specs/33-themes.md §9): the theme gets
//! stronger while it is on, in every window, as soon as it is turned on.

use std::sync::Mutex;

use futures::StreamExt;
use gpui::{App, BorrowAppContext};

use super::ThemeGlobal;

/// What developers want it to be instead, so that nobody has to change the
/// setting of their Mac: `NF_INCREASE_CONTRAST=1` (or `0`) at launch, then
/// the smoke steps `contrast:on` and `contrast:off`.
static PRETENDED: Mutex<Option<bool>> = Mutex::new(None);

pub(super) fn init(cx: &mut App) {
    if let Ok(value) = std::env::var("NF_INCREASE_CONTRAST") {
        pretend(value == "1");
    }
    follow(cx);
    let (sender, mut changes) = futures::channel::mpsc::unbounded::<()>();
    nf_macos::workspace::on_display_options_change(move || {
        let _ = sender.unbounded_send(());
    });
    cx.spawn(async move |cx| {
        while changes.next().await.is_some() {
            if cx.update(follow).is_err() {
                break;
            }
        }
    })
    .detach();
}

/// Act as if macOS had it on or off, from the next change on.
pub fn pretend(on: bool) {
    *PRETENDED.lock().unwrap() = Some(on);
}

/// Paint with the contrast macOS asks for now.
fn follow(cx: &mut App) {
    let pretended = *PRETENDED.lock().unwrap();
    let on = pretended.unwrap_or_else(nf_macos::workspace::increase_contrast);
    if cx.global::<ThemeGlobal>().increase_contrast != on {
        log::info!("increase contrast: {on}");
        cx.update_global(|global: &mut ThemeGlobal, _| {
            *global = ThemeGlobal::new(global.custom.clone(), on);
        });
        cx.refresh_windows();
    }
}
