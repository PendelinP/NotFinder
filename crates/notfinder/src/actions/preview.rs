//! Preview, inspector, Quick Look and Get Info (spec 35 §2 "Preview",
//! `file.info`; spec 32 §5). Handlers: `preview/actions.rs`.

use gpui::actions;

use crate::keymap::{Category, KeyAction};

actions!(
    preview,
    [
        /// Show / hide the inspector with the preview, or Column view's
        /// preview column (flips the setting of that view).
        TogglePreview,
        /// Show / hide the Information section below the preview.
        ToggleInformation,
        /// The system Quick Look panel for the selection; the preview on
        /// servers and phones.
        QuickLook,
        /// Scroll the preview up by 120 px without moving the list focus.
        ScrollPreviewUp,
        /// Scroll the preview down by 120 px without moving the list focus.
        ScrollPreviewDown,
        /// Zoom in: the PDF in the preview, else the icons of Icon view.
        ZoomPreviewIn,
        /// Zoom out, likewise.
        ZoomPreviewOut,
        /// The PDF to fit the width (100 %), else the default icon size.
        ZoomPreviewFit,
        /// The Get Info card for the selection's first item.
        GetInfo,
    ]
);

const ZOOM_HINT: &str = "The PDF in the preview, or else the icons in Icon view";

pub fn key_actions() -> Vec<KeyAction> {
    use Category::Preview as C;
    vec![
        KeyAction::new::<GetInfo>("file.info", "Get Info", Category::FileOperations)
            .mac(&["cmd-i"])
            .windows(&["alt-enter", "cmd-i"]),
        // Space is Quick Look as in Finder; the Windows Explorer preset has
        // it on the preview.
        KeyAction::new::<QuickLook>("preview.quicklook", "Quick Look", C)
            .mac(&["cmd-y"])
            .mac_extra("space")
            .windows_extra("shift-space"),
        KeyAction::new::<TogglePreview>("preview.toggle", "Show / hide preview", C)
            .mac(&["cmd-shift-p"])
            .mac_extra("shift-space")
            .windows(&["space"])
            .gives_way(),
        // ⌥↑ is "Enclosing folder" in the Windows Explorer preset.
        KeyAction::new::<ScrollPreviewUp>("preview.scroll_up", "Scroll preview up", C)
            .mac(&["alt-up"])
            .windows(&[]),
        KeyAction::new::<ScrollPreviewDown>("preview.scroll_down", "Scroll preview down", C)
            .mac(&["alt-down"])
            .windows(&[]),
        // ⌘+ is ⇧⌘= on a US keyboard, and a key of its own on others.
        KeyAction::new::<ZoomPreviewIn>("preview.zoom_in", "Zoom in", C)
            .mac(&["cmd-=", "cmd-+"])
            .hint(ZOOM_HINT),
        KeyAction::new::<ZoomPreviewOut>("preview.zoom_out", "Zoom out", C)
            .mac(&["cmd--"])
            .hint(ZOOM_HINT),
        KeyAction::new::<ZoomPreviewFit>("preview.zoom_fit", "Reset zoom", C)
            .mac(&["cmd-0"])
            .hint(ZOOM_HINT),
    ]
}
