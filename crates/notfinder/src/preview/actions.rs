//! Handlers for the preview commands (spec 32 §5, spec 29): registered on
//! the workspace root by one line in `workspace/actions.rs`.

use gpui::{prelude::*, App, Context, Div, Stateful};

use crate::actions::preview::*;
use crate::workspace::Workspace;

/// Pixels ⌥↑ / ⌥↓ scroll the preview.
const SCROLL_STEP: f32 = 120.0;

/// Show or hide the preview: flips the Preview setting.
pub fn toggle_preview(cx: &mut App) {
    crate::prefs::update(cx, |p| p.inspector.preview = !p.inspector.preview);
}

pub fn register(element: Stateful<Div>, cx: &mut Context<Workspace>) -> Stateful<Div> {
    element
        .on_action(cx.listener(|_, _: &TogglePreview, _, cx| toggle_preview(cx)))
        .on_action(cx.listener(|_, _: &ToggleInformation, _, cx| {
            crate::prefs::update(cx, |p| p.inspector.information = !p.inspector.information);
        }))
        .on_action(cx.listener(|ws, _: &QuickLook, window, cx| {
            if let Some(listing) = ws.active_listing(cx) {
                crate::preview::quicklook::toggle(listing.read(cx), window, cx);
            }
        }))
        .on_action(cx.listener(|ws, _: &ScrollPreviewUp, _, cx| {
            ws.inspector()
                .clone()
                .update(cx, |i, cx| i.scroll_preview(-SCROLL_STEP, cx));
        }))
        .on_action(cx.listener(|ws, _: &ScrollPreviewDown, _, cx| {
            ws.inspector()
                .clone()
                .update(cx, |i, cx| i.scroll_preview(SCROLL_STEP, cx));
        }))
        .on_action(cx.listener(|ws, _: &ZoomPreviewIn, _, cx| {
            ws.inspector()
                .clone()
                .update(cx, |i, cx| i.zoom_preview(1, cx));
        }))
        .on_action(cx.listener(|ws, _: &ZoomPreviewOut, _, cx| {
            ws.inspector()
                .clone()
                .update(cx, |i, cx| i.zoom_preview(-1, cx));
        }))
        .on_action(cx.listener(|ws, _: &ZoomPreviewFit, _, cx| {
            ws.inspector()
                .clone()
                .update(cx, |i, cx| i.zoom_preview(0, cx));
        }))
        .on_action(cx.listener(|ws, _: &GetInfo, window, cx| {
            crate::dialogs::get_info::open(ws, window, cx);
        }))
}
