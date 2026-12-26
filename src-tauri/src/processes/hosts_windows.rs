//! PURE: terminals and code editors of Windows, whose children get their own rows
//! (SPEC-0032 §3.5).

/// `id` is an app row's `bundle_id`: the program's file name in lower case (`code.exe`).
// SPEC-0032 fills this: the list of §3.5. Until then no app counts as one.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn is_dev_host(_id: &str) -> bool {
    false
}
