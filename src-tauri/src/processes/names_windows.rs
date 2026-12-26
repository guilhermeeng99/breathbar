//! The name that a program of Windows gives itself (SPEC-0032 §3.5). Reads the
//! file or the package, so the sampler asks once per program.

use windows::ApplicationModel::AppInfo;
use windows::Win32::Storage::FileSystem::{
    GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW,
};
use windows::core::HSTRING;

/// The display name of the package. Needs Windows 10 version 2004.
pub fn of_package(app_id: &str) -> Option<String> {
    let info = AppInfo::GetFromAppUserModelId(&HSTRING::from(app_id)).ok()?;
    let name = info.DisplayInfo().ok()?.DisplayName().ok()?;
    Some(name.to_string_lossy())
}

/// The version part of a program is a few kilobytes.
const MAX_VERSION: u32 = 1 << 20;

/// `FileDescription` in the first language that the file has. Not asked for a
/// program on another computer, which could keep us waiting.
pub fn description(path: &str) -> Option<String> {
    if path.starts_with(r"\\") {
        return None;
    }
    let file = HSTRING::from(path);
    // SAFETY: the path is a string that ends with 0 and lives through the call.
    let size = unsafe { GetFileVersionInfoSizeW(&file, None) };
    if size == 0 || size > MAX_VERSION {
        return None;
    }
    let mut block = vec![0u32; (size as usize).div_ceil(4)];
    // SAFETY: `block` is writable for `size` bytes.
    unsafe { GetFileVersionInfoW(&file, None, size, block.as_mut_ptr().cast()) }.ok()?;
    // Pairs of a language and a code page, 2 bytes each.
    let (pairs, bytes) = value(&block, r"\VarFileInfo\Translation")?;
    if bytes < 4 {
        return None;
    }
    // SAFETY: `value` gave a pointer into `block` with at least 4 bytes behind it.
    let [language, page] = unsafe { pairs.cast::<[u16; 2]>().read_unaligned() };
    let key = format!(r"\StringFileInfo\{language:04x}{page:04x}\FileDescription");
    let (text, units) = value(&block, &key)?;
    // The length is in characters, with or without the 0 at the end.
    let text: Vec<u16> = (0..units as usize)
        // SAFETY: `value` gave a pointer into `block` with `units` characters.
        .map(|i| unsafe { text.cast::<u16>().add(i).read_unaligned() })
        .take_while(|&unit| unit != 0)
        .collect();
    Some(String::from_utf16_lossy(&text))
}

/// A value of the version block, with its length in the unit of its kind.
fn value(block: &[u32], key: &str) -> Option<(*const u8, u32)> {
    let mut found = std::ptr::null_mut();
    let mut len = 0u32;
    // SAFETY: `block` was filled by `GetFileVersionInfoW`; the key ends with 0;
    // both results live through the call, and `found` points into `block`.
    let ok = unsafe {
        VerQueryValueW(
            block.as_ptr().cast(),
            &HSTRING::from(key),
            &mut found,
            &mut len,
        )
    };
    (ok.as_bool() && !found.is_null() && len > 0).then_some((found.cast_const().cast(), len))
}
