//! Quick Actions and Services (docs/specs/26-scripts-and-image-tools.md),
//! offered for a single local item in the item menu
//! (`image_tools::menu_entries`). Handlers: `image_tools/mod.rs`.

use std::path::PathBuf;

use gpui::Action;

/// The formats Quick Actions convert to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ImageFormat {
    Jpeg,
    Png,
    Heic,
}

/// Rotate an image file in place by 90°.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = image_tools, no_json)]
pub struct RotateImage {
    pub path: PathBuf,
    /// Rotate Right; false is Rotate Left.
    pub clockwise: bool,
}

/// Write a copy of an image in another format beside it (free name).
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = image_tools, no_json)]
pub struct ConvertImage {
    pub path: PathBuf,
    pub format: ImageFormat,
}

/// Write "<stem>.pdf" beside an image (free name).
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = image_tools, no_json)]
pub struct CreatePdf {
    pub path: PathBuf,
}

/// Write "<stem> (no background).png" beside an image with the bundled
/// `nf-cutout` helper.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = image_tools, no_json)]
pub struct RemoveBackground {
    pub path: PathBuf,
}

/// Open an image or PDF in Preview (Markup).
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = image_tools, no_json)]
pub struct OpenInPreview {
    pub path: PathBuf,
}

/// Services › Set Desktop Picture: the image on every display.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = image_tools, no_json)]
pub struct SetDesktopPicture {
    pub path: PathBuf,
}

/// Services › Open in <Terminal>: a folder in a terminal app.
#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = image_tools, no_json)]
pub struct OpenInTerminal {
    /// The terminal's id in `image_tools::terminals::TERMINALS`.
    pub terminal: &'static str,
    /// Where the app is installed.
    pub app: PathBuf,
    /// The folder to open.
    pub folder: PathBuf,
}
