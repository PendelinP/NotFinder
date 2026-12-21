//! File icons from NSWorkspace as plain RGBA pixels.
//!
//! The app decides what to cache (see `nf_core::icon_key`); this module only
//! renders. Safe to call from background threads: each call draws into its
//! own bitmap context inside its own autorelease pool.

use std::path::Path;
use std::ptr;

use objc2::rc::{autoreleasepool, Retained};
use objc2::AllocAnyThread;
use objc2_app_kit::{
    NSBitmapFormat, NSBitmapImageRep, NSCompositingOperation, NSDeviceRGBColorSpace,
    NSGraphicsContext, NSImage, NSImageInterpolation, NSWorkspace,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

/// Square icon pixels, RGBA with straight (not premultiplied) alpha, rows
/// top to bottom.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IconPixels {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// The Finder icon of `path` rendered at `size_px` × `size_px` pixels.
pub fn icon_for_path(path: &Path, size_px: u32) -> Option<IconPixels> {
    autoreleasepool(|_| {
        let image = NSWorkspace::sharedWorkspace()
            .iconForFile(&NSString::from_str(&path.to_string_lossy()));
        let pixels = render(&image, size_px);
        if pixels.is_none() {
            log::debug!("could not render the icon of {}", path.display());
        }
        pixels
    })
}

/// The icon macOS shows for files with extension `ext` (without the dot),
/// for items that don't exist locally (archive entries).
pub fn icon_for_extension(ext: &str, size_px: u32) -> Option<IconPixels> {
    autoreleasepool(|_| {
        #[allow(deprecated)] // iconForContentType needs a UTType; this is equivalent
        let image = NSWorkspace::sharedWorkspace().iconForFileType(&NSString::from_str(ext));
        render(&image, size_px)
    })
}

/// The type macOS gives computers it has no model for (and Windows
/// PCs): the generic PC icon.
pub const GENERIC_COMPUTER_TYPE: &str = "public.generic-pc";

/// The content type (UTI) of a computer model, from the model code a
/// Bonjour `_device-info._tcp` record carries ("MacBookAir10,1" →
/// `com.apple.macbookair-late-2020`, "Xserve" → `com.apple.xserve`).
/// `None` when macOS doesn't know the model.
pub fn device_model_type(model: &str) -> Option<String> {
    #[link(name = "CoreServices", kind = "framework")]
    extern "C" {
        fn UTTypeCreatePreferredIdentifierForTag(
            tag_class: *const std::ffi::c_void,
            tag: *const std::ffi::c_void,
            conforming_to: *const std::ffi::c_void,
        ) -> *mut NSString;
    }
    if model.trim().is_empty() {
        return None;
    }
    autoreleasepool(|_| {
        let class = NSString::from_str("com.apple.device-model-code");
        let tag = NSString::from_str(model);
        // SAFETY: both strings are valid CFStrings (toll-free bridged);
        // the result is a +1 CFString or NULL.
        let raw = unsafe {
            UTTypeCreatePreferredIdentifierForTag(
                Retained::as_ptr(&class).cast(),
                Retained::as_ptr(&tag).cast(),
                ptr::null(),
            )
        };
        // SAFETY: a +1 reference (or NULL) from a Create function.
        let uti = unsafe { Retained::from_raw(raw) }?.to_string();
        // Unknown tags get a dynamic type with a generic document icon.
        (!uti.starts_with("dyn.")).then_some(uti)
    })
}

/// The icon of a content type (UTI) that no file stands for, such as a
/// computer model's.
pub fn icon_for_type(type_id: &str, size_px: u32) -> Option<IconPixels> {
    // iconForFileType takes UTIs as well as extensions.
    icon_for_extension(type_id, size_px)
}

fn render(image: &NSImage, size: u32) -> Option<IconPixels> {
    if size == 0 || size > 1024 {
        return None;
    }
    let side = size as isize;
    // SAFETY: a null plane pointer asks AppKit to allocate the buffer; the
    // other arguments describe a valid 8-bit RGBA meshed layout.
    let rep = unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bitmapFormat_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),
            ptr::null_mut(),
            side,
            side,
            8,
            4,
            true,
            false,
            NSDeviceRGBColorSpace,
            NSBitmapFormat::empty(),
            0,
            32,
        )
    }?;
    let ctx = NSGraphicsContext::graphicsContextWithBitmapImageRep(&rep)?;
    NSGraphicsContext::saveGraphicsState_class();
    NSGraphicsContext::setCurrentContext(Some(&ctx));
    ctx.setImageInterpolation(NSImageInterpolation::High);
    let rect = NSRect::new(
        NSPoint::new(0.0, 0.0),
        NSSize::new(size as f64, size as f64),
    );
    image.drawInRect_fromRect_operation_fraction(
        rect,
        NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(0.0, 0.0)),
        NSCompositingOperation::Copy,
        1.0,
    );
    ctx.flushGraphics();
    NSGraphicsContext::restoreGraphicsState_class();

    let data = rep.bitmapData();
    if data.is_null() {
        return None;
    }
    let bytes_per_row = rep.bytesPerRow() as usize;
    let row_len = size as usize * 4;
    let mut rgba = Vec::with_capacity(row_len * size as usize);
    for row in 0..size as usize {
        // SAFETY: the rep owns `bytes_per_row * size` bytes and is alive.
        let src = unsafe { std::slice::from_raw_parts(data.add(row * bytes_per_row), row_len) };
        rgba.extend_from_slice(src);
    }
    unpremultiply(&mut rgba);
    Some(IconPixels {
        width: size,
        height: size,
        rgba,
    })
}

/// Convert premultiplied RGBA to straight alpha in place.
pub fn unpremultiply(rgba: &mut [u8]) {
    let (pixels, _) = rgba.as_chunks_mut::<4>();
    for px in pixels {
        let a = px[3] as u32;
        if a != 0 && a != 255 {
            for c in &mut px[..3] {
                *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unpremultiply_restores_color() {
        let mut px = [64, 0, 32, 128];
        unpremultiply(&mut px);
        assert_eq!(px, [128, 0, 64, 128]);
        let mut clear = [0, 0, 0, 0];
        unpremultiply(&mut clear);
        assert_eq!(clear, [0, 0, 0, 0]);
    }

    #[test]
    fn renders_a_folder_icon() {
        let icon = icon_for_path(Path::new("/Applications"), 32).expect("icon");
        assert_eq!((icon.width, icon.height), (32, 32));
        assert_eq!(icon.rgba.len(), 32 * 32 * 4);
        assert!(
            icon.rgba.as_chunks::<4>().0.iter().any(|p| p[3] > 0),
            "icon is fully transparent"
        );
    }

    #[test]
    fn computer_models_have_types_and_icons() {
        assert_eq!(
            device_model_type("Xserve").as_deref(),
            Some("com.apple.xserve")
        );
        assert!(device_model_type("MacBookAir10,1").is_some_and(|t| t.starts_with("com.apple.")));
        assert_eq!(device_model_type("NoSuchModel1,2"), None);
        assert_eq!(device_model_type(" "), None);
        let icon = icon_for_type(GENERIC_COMPUTER_TYPE, 32).expect("icon");
        assert_eq!(icon.width, 32);
    }

    #[test]
    fn renders_on_a_background_thread() {
        let handle = std::thread::spawn(|| icon_for_path(Path::new("/"), 16));
        let icon = handle.join().unwrap().expect("icon");
        assert_eq!(icon.width, 16);
    }
}
