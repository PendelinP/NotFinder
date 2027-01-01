//! Quick Look thumbnails, generated in-process with the QuickLook
//! Thumbnailing framework (docs/specs/32-preview-and-inspector.md §4.1).
//! Covers images, video poster frames, PDFs, Office/iWork documents, fonts,
//! 3D models and anything with a Quick Look generator.
//!
//! Blocking: call from a background thread. The framework answers on its
//! own queue; this module waits for it with a timeout.

use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use block2::RcBlock;
use objc2::rc::autoreleasepool;
use objc2::AllocAnyThread;
use objc2_core_foundation::CGSize;
use objc2_core_graphics::CGImage;
use objc2_foundation::{NSError, NSString, NSURL};
use objc2_quick_look_thumbnailing::{
    QLThumbnailGenerationRequest, QLThumbnailGenerationRequestRepresentationTypes,
    QLThumbnailGenerator, QLThumbnailRepresentation,
};

use crate::bitmap::{png, rasterize, ImagePixels};

/// How long to wait for a thumbnail before giving up (spec 32 §2).
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(8);

/// A thumbnail of `path` whose longest side is at most `max_side_px`
/// pixels (requested at Retina scale ×2). With `on_white`, transparent
/// areas are drawn on white (document pages stay readable on dark
/// themes). `None` if Quick Look can't make one in time.
pub fn thumbnail(
    path: &Path,
    max_side_px: u32,
    on_white: bool,
    timeout: Duration,
) -> Option<ImagePixels> {
    generate(path, max_side_px, timeout, move |image| {
        rasterize(image, on_white)
    })
}

/// The same as a PNG file, for other apps.
pub fn thumbnail_png(path: &Path, max_side_px: u32, timeout: Duration) -> Option<Vec<u8>> {
    generate(path, max_side_px, timeout, png)
}

/// Ask Quick Look for a thumbnail and turn it into what the caller needs.
fn generate<T: Send + 'static>(
    path: &Path,
    max_side_px: u32,
    timeout: Duration,
    convert: impl Fn(&CGImage) -> Option<T> + 'static,
) -> Option<T> {
    let (tx, rx) = mpsc::channel::<Option<T>>();
    let request = autoreleasepool(|_| {
        let url = NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()));
        let points = (max_side_px.max(2) / 2) as f64;
        // SAFETY: plain initializer with valid arguments.
        let request = unsafe {
            QLThumbnailGenerationRequest::initWithFileAtURL_size_scale_representationTypes(
                QLThumbnailGenerationRequest::alloc(),
                &url,
                CGSize::new(points, points),
                2.0,
                QLThumbnailGenerationRequestRepresentationTypes::Thumbnail,
            )
        };
        let handler = RcBlock::new(
            move |representation: *mut QLThumbnailRepresentation, _error: *mut NSError| {
                // SAFETY: the framework passes a valid representation or nil.
                let converted = unsafe { representation.as_ref() }.and_then(|rep| {
                    autoreleasepool(|_| {
                        // SAFETY: CGImage is available on every representation.
                        let image = unsafe { rep.CGImage() };
                        convert(&image)
                    })
                });
                let _ = tx.send(converted);
            },
        );
        // SAFETY: the request and handler are valid; the framework copies
        // the block.
        unsafe {
            QLThumbnailGenerator::sharedGenerator()
                .generateBestRepresentationForRequest_completionHandler(&request, &handler);
        }
        request
    });
    match rx.recv_timeout(timeout) {
        Ok(converted) => converted,
        Err(_) => {
            log::debug!("thumbnail of {} timed out", path.display());
            // SAFETY: cancelling a request we started.
            unsafe { QLThumbnailGenerator::sharedGenerator().cancelRequest(&request) };
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thumbnails_an_app_icon() {
        let pixels = thumbnail(
            Path::new("/System/Applications/Calculator.app"),
            256,
            false,
            DEFAULT_TIMEOUT,
        );
        // Headless CI machines may have no thumbnail service; only check
        // what came back.
        if let Some(pixels) = pixels {
            assert!(pixels.width <= 256 && pixels.height <= 256);
            assert_eq!(
                pixels.bgra.len(),
                (pixels.width * pixels.height * 4) as usize
            );
        }
    }

    #[test]
    fn missing_file_gives_none() {
        assert!(thumbnail(
            Path::new("/does/not/exist/nf.png"),
            128,
            false,
            Duration::from_secs(3)
        )
        .is_none());
    }
}
