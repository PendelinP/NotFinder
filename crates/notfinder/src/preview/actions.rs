//! Handlers for the preview commands (spec 32 §5, spec 29) and for zooming,
//! which Icon view shares with the PDF preview (spec 12): registered on
//! the workspace root by one line in `workspace/actions.rs`.

use gpui::{prelude::*, App, Context, Div, Stateful};

use crate::actions::preview::*;
use crate::listing::ViewMode;
use crate::workspace::Workspace;

/// Pixels ⌥↑ / ⌥↓ scroll the preview.
const SCROLL_STEP: f32 = 120.0;

/// Show or hide the preview, and the inspector with it: flips the Preview
/// setting, or Column view's own one while a tab in that view is active.
pub fn toggle_preview(view: ViewMode, cx: &mut App) {
    crate::prefs::update(cx, |p| p.inspector.toggle_preview(view));
}

/// The view of the active tab; List for one without a listing, such as
/// Disk Usage.
fn active_view(ws: &Workspace, cx: &App) -> ViewMode {
    ws.active_listing(cx)
        .map(|listing| listing.read(cx).view_mode())
        .unwrap_or_default()
}

pub fn register(element: Stateful<Div>, cx: &mut Context<Workspace>) -> Stateful<Div> {
    element
        .on_action(
            cx.listener(|ws, _: &TogglePreview, _, cx| toggle_preview(active_view(ws, cx), cx)),
        )
        .on_action(cx.listener(|ws, _: &ToggleInformation, _, cx| {
            let view = active_view(ws, cx);
            crate::prefs::update(cx, |p| p.inspector.toggle_information(view));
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
        .on_action(cx.listener(|ws, _: &ZoomPreviewIn, _, cx| zoom(ws, 1, cx)))
        .on_action(cx.listener(|ws, _: &ZoomPreviewOut, _, cx| zoom(ws, -1, cx)))
        .on_action(cx.listener(|ws, _: &ZoomPreviewFit, _, cx| zoom(ws, 0, cx)))
        .on_action(cx.listener(|ws, _: &GetInfo, window, cx| {
            crate::dialogs::get_info::open(ws, window, cx);
        }))
}

/// Zoom the PDF in the inspector or, when there is none, the icons of Icon
/// view (spec 12).
fn zoom(ws: &mut Workspace, steps: isize, cx: &mut Context<Workspace>) {
    let inspector = ws.inspector().clone();
    if inspector.update(cx, |i, cx| i.zoom_preview(steps, cx)) {
        return;
    }
    if let Some(listing) = ws.active_listing(cx) {
        listing.update(cx, |l, cx| l.zoom_icons(steps, cx));
    }
}
