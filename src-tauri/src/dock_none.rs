//! Windows and Linux list the Settings window in the taskbar by themselves
//! (SPEC-0033 §3.1): the siblings of `dock.rs` do nothing.

use tauri::AppHandle;

pub fn show(_app: &AppHandle) {}

pub fn release(_app: &AppHandle, _closing: &str) {}
