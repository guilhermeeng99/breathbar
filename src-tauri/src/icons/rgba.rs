//! PURE: what comes before the PNG of an icon on Windows (SPEC-0032 §3.8).

/// Which `bundle_path` may be handed to the shell: a program on a drive, or an
/// app of the store. Not a share (`\\server\…`), which would use the network,
/// and not the bare name of a process.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn shell_name(path: &str) -> Option<&str> {
    let apps = "shell:appsfolder\\";
    let is_app = path.len() > apps.len() && path.to_lowercase().starts_with(apps);
    let mut chars = path.chars();
    let on_drive =
        chars.next().is_some_and(|c| c.is_ascii_alphabetic()) && chars.as_str().starts_with(":\\");
    (is_app || on_drive).then_some(path)
}

/// The pixels of a Windows image, `BGRA`, as `RGBA` with straight alpha, in
/// place. Windows does not say which of three forms it gave:
/// - no alpha at all (every one is 0): the image is opaque;
/// - colours already multiplied by alpha: none is larger than its alpha;
/// - straight alpha: otherwise.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn to_rgba(pixels: &mut [u8]) {
    let (pixels, _) = pixels.as_chunks_mut::<4>();
    let opaque = pixels.iter().all(|p| p[3] == 0);
    let straight = pixels.iter().any(|&[b, g, r, a]| b.max(g).max(r) > a);
    for p in pixels {
        let [b, g, r, a] = *p;
        *p = if opaque {
            [r, g, b, 255]
        } else if straight || a == 0 {
            [r, g, b, a]
        } else {
            [divided(r, a), divided(g, a), divided(b, a), a]
        };
    }
}

/// `alpha` is not 0.
fn divided(channel: u8, alpha: u8) -> u8 {
    let (channel, alpha) = (u32::from(channel), u32::from(alpha));
    u8::try_from((channel * 255 + alpha / 2) / alpha).unwrap_or(255)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn converted(bgra: &[[u8; 4]]) -> Vec<[u8; 4]> {
        let mut bytes: Vec<u8> = bgra.concat();
        to_rgba(&mut bytes);
        let (pixels, rest) = bytes.as_chunks::<4>();
        assert!(rest.is_empty());
        pixels.to_vec()
    }

    /// AC-13: straight, premultiplied and missing alpha.
    #[test]
    fn three_kinds_of_alpha() {
        // One blue channel is larger than its alpha: straight, only swapped.
        assert_eq!(
            converted(&[[200, 100, 50, 128], [1, 2, 3, 4], [9, 8, 7, 0]]),
            [[50, 100, 200, 128], [3, 2, 1, 4], [7, 8, 9, 0]]
        );
        // Any one channel of any one pixel is enough.
        for [b, g, r] in [[129, 0, 9], [0, 129, 9], [9, 0, 129]] {
            let image = [[64, 64, 64, 128], [b, g, r, 128]];
            let want = [[64, 64, 64, 128], [r, g, b, 128]];
            assert_eq!(converted(&image), want);
        }
        // Multiplied: half-transparent white, orange, and clear.
        assert_eq!(
            converted(&[
                [128, 128, 128, 128],
                [0, 64, 128, 128],
                [0, 0, 0, 0],
                [10, 20, 30, 255]
            ]),
            [
                [255, 255, 255, 128],
                [255, 128, 0, 128],
                [0, 0, 0, 0],
                [30, 20, 10, 255]
            ]
        );
        // No alpha: opaque, also where it is black.
        assert_eq!(
            converted(&[[1, 2, 3, 0], [0, 0, 0, 0]]),
            [[3, 2, 1, 255], [0, 0, 0, 255]]
        );
    }

    #[test]
    fn a_cut_buffer_is_left_alone() {
        let mut bytes = [1, 2, 3, 255, 9, 9];
        to_rgba(&mut bytes);
        assert_eq!(bytes, [3, 2, 1, 255, 9, 9]);
        to_rgba(&mut []);
    }

    #[test]
    fn only_local_programs_and_store_apps() {
        for path in [
            "C:\\Program Files\\Editor\\editor.exe",
            "shell:AppsFolder\\Publisher.App_8wekyb3d8bbwe!App",
        ] {
            assert_eq!(shell_name(path), Some(path));
        }
        for path in [
            "\\\\server\\share\\x.exe",
            "\\\\?\\C:\\x.exe",
            "chrome",
            "C:x.exe",
            "shell:AppsFolder\\",
            "shell:Startup",
            "https://example.com/x.exe",
            "",
        ] {
            assert_eq!(shell_name(path), None, "{path}");
        }
    }
}
