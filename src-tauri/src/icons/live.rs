//! AC-6 (agent, on this Mac): `cargo test -- --ignored icons::live`.

use std::path::Path;
use std::ptr::NonNull;

use objc2_app_kit::NSBitmapImageRep;
use objc2_foundation::NSData;

use super::render::{DATA_URL_PREFIX, PIXELS, data_url, png};

const CALCULATOR: &str = "/System/Applications/Calculator.app";

#[test]
#[ignore = "renders with AppKit on this Mac"]
fn calculator_is_a_40px_png_with_pixels() {
    // The test thread is the only AppKit user in this process.
    let bytes = png(Path::new(CALCULATOR)).expect("png");
    assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    // IHDR width and height, big-endian, at bytes 16..24.
    let w = u32::from_be_bytes(bytes[16..20].try_into().unwrap());
    let h = u32::from_be_bytes(bytes[20..24].try_into().unwrap());
    assert_eq!((w, h), (40, 40));
    let rep = NSBitmapImageRep::imageRepWithData(&NSData::with_bytes(&bytes)).expect("decodes");
    let mut opaque = 0;
    for x in 0..PIXELS {
        for y in 0..PIXELS {
            let mut px = [0usize; 4];
            // SAFETY: `px` has room for the rep's 4 samples per pixel.
            unsafe { rep.getPixel_atX_y(NonNull::from(&mut px).cast(), x, y) };
            if px[3] > 0 {
                opaque += 1;
            }
        }
    }
    assert!(opaque > 0, "some non-transparent pixels");
    assert!(
        data_url(Path::new(CALCULATOR))
            .unwrap()
            .starts_with(DATA_URL_PREFIX)
    );
}
