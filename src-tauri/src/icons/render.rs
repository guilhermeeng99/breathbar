//! One app icon → a 40 × 40 px PNG `data:` URL (SPEC-0011 §3.4 step 4).
//! AppKit drawing: call on the main thread only (AGENTS.md).

use std::path::Path;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use objc2::AllocAnyThread;
use objc2::rc::autoreleasepool;
use objc2_app_kit::{
    NSBitmapFormat, NSBitmapImageFileType, NSBitmapImageRep, NSCompositingOperation,
    NSDeviceRGBColorSpace, NSGraphicsContext, NSImageInterpolation, NSWorkspace,
};
use objc2_foundation::{NSDictionary, NSPoint, NSRect, NSSize, NSString};

/// Pixels per side (20 pt at 2×).
pub const PIXELS: isize = 40;
/// Points per side.
const POINTS: f64 = 20.0;

pub const DATA_URL_PREFIX: &str = "data:image/png;base64,";

/// `data:image/png;base64,…` of `path`'s Finder icon; `None` on any failure.
pub fn data_url(path: &Path) -> Option<String> {
    png(path).map(|bytes| encode(&bytes))
}

/// PNG bytes as a `data:` URL (base64 `STANDARD`).
pub fn encode(png: &[u8]) -> String {
    format!("{DATA_URL_PREFIX}{}", STANDARD.encode(png))
}

/// The icon as PNG bytes, drawn into a new bitmap rep.
pub fn png(path: &Path) -> Option<Vec<u8>> {
    let path = path.to_str()?;
    autoreleasepool(|_| {
        let image = NSWorkspace::sharedWorkspace().iconForFile(&NSString::from_str(path));
        // SAFETY: a null `planes` pointer makes AppKit allocate the buffer;
        // 8 bits × 4 samples with alpha, non-planar, in a valid colour space
        // name, with 0 for "compute bytes per row / bits per pixel".
        let rep = unsafe {
            NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bitmapFormat_bytesPerRow_bitsPerPixel(
                NSBitmapImageRep::alloc(),
                std::ptr::null_mut(),
                PIXELS,
                PIXELS,
                8,
                4,
                true,
                false,
                NSDeviceRGBColorSpace,
                NSBitmapFormat(0),
                0,
                0,
            )
        }?;
        rep.setSize(NSSize::new(POINTS, POINTS));
        let context = NSGraphicsContext::graphicsContextWithBitmapImageRep(&rep)?;
        NSGraphicsContext::saveGraphicsState_class();
        NSGraphicsContext::setCurrentContext(Some(&context));
        context.setImageInterpolation(NSImageInterpolation::High);
        let rect = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(POINTS, POINTS));
        let whole = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(0.0, 0.0));
        image.drawInRect_fromRect_operation_fraction(
            rect,
            whole,
            NSCompositingOperation::SourceOver,
            1.0,
        );
        NSGraphicsContext::restoreGraphicsState_class();
        // SAFETY: an empty dictionary is a valid properties argument.
        let data = unsafe {
            rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
        }?;
        Some(data.to_vec())
    })
}
