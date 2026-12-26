//! PURE parser of a `FileIdExtdDirectoryInfo` buffer (SPEC-0034 §3.4). Checks
//! every offset against the buffer, with no `unsafe`.

use std::ffi::CStr;
use std::path::Path;

use super::entry::{DATALESS, Entry, Kind};

/// `FILE_ID_EXTD_DIR_INFO`: the fields used, at their offsets. The name, in
/// UTF-16 without a NUL, follows the fixed part.
const NEXT: usize = 0;
const ALLOCATION: usize = 48;
const ATTRIBUTES: usize = 56;
const NAME_LENGTH: usize = 60;
const EA_SIZE: usize = 64;
const TAG: usize = 68;
const ID: usize = 72;
const NAME: usize = 88;
/// The fixed part of an entry.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub const HEADER: usize = NAME;

#[cfg(target_os = "windows")]
const _: () = {
    use std::mem::offset_of;
    use windows::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS,
        FILE_ATTRIBUTE_RECALL_ON_OPEN, FILE_ATTRIBUTE_REPARSE_POINT, FILE_ID_EXTD_DIR_INFO as Info,
    };
    assert!(offset_of!(Info, NextEntryOffset) == NEXT);
    assert!(offset_of!(Info, AllocationSize) == ALLOCATION);
    assert!(offset_of!(Info, FileAttributes) == ATTRIBUTES);
    assert!(offset_of!(Info, FileNameLength) == NAME_LENGTH);
    assert!(offset_of!(Info, EaSize) == EA_SIZE);
    assert!(offset_of!(Info, ReparsePointTag) == TAG);
    assert!(offset_of!(Info, FileId) == ID);
    assert!(offset_of!(Info, FileName) == NAME);
    assert!(FILE_ATTRIBUTE_DIRECTORY.0 == DIRECTORY);
    assert!(FILE_ATTRIBUTE_REPARSE_POINT.0 == REPARSE_POINT);
    assert!(FILE_ATTRIBUTE_OFFLINE.0 == OFFLINE);
    assert!(FILE_ATTRIBUTE_RECALL_ON_OPEN.0 == VIRTUAL);
    assert!(FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS.0 == RECALL);
};

const DIRECTORY: u32 = 0x10;
const REPARSE_POINT: u32 = 0x400;
/// `OFFLINE` and `RECALL_ON_DATA_ACCESS`: the content is on a tape or in the
/// cloud, and listing or reading it may fetch it.
const OFFLINE: u32 = 0x1000;
const RECALL: u32 = 0x40_0000;
/// `RECALL_ON_OPEN`: nothing of it is here, not even the entry. Only a listing
/// can say so. Of something that is open, the same bit says that it has extended
/// attributes (`FILE_ATTRIBUTE_EA`). Linux on Windows can give them to its folders.
const VIRTUAL: u32 = 0x4_0000;
/// Of a tag: the entry stands for another file or folder. Junctions have it,
/// cloud and compressed files do not.
const NAME_SURROGATE: u32 = 0x2000_0000;

/// Folders where the same file is in many places: hard links are normal there,
/// and the listing does not say so.
const LINKED: [&str; 5] = [
    "node_modules",
    "pnpm",
    ".bun",
    // A whole Windows: most of System32 is a second name of a file in WinSxS.
    "Windows.old",
    "$WINDOWS.~BT",
];

/// The buffer is not the listing this code knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParseError;

/// Whether `dir` is, or is below, a folder where hard links are normal.
pub fn is_linked(dir: &Path) -> bool {
    let bytes = dir.as_os_str().as_encoded_bytes();
    bytes.split(|b| matches!(b, b'\\' | b'/')).any(|part| {
        LINKED
            .iter()
            .any(|name| part.eq_ignore_ascii_case(name.as_bytes()))
    })
}

/// Whether what is open with these attributes has its content elsewhere, or is a
/// link.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn is_elsewhere(attributes: u32) -> bool {
    attributes & (REPARSE_POINT | OFFLINE | RECALL) != 0
}

/// The disk of a virtual machine (WSL, Docker). It is open for days, and the
/// listing has the size of a file from the last time that it was closed.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub fn is_disk_file(e: &Entry) -> bool {
    const END: &[u8] = b".vhdx";
    let name = e.name.to_bytes();
    let end = name.len().checked_sub(END.len()).map(|at| &name[at..]);
    e.kind == Kind::File
        && e.flags & DATALESS == 0
        && end.is_some_and(|end| end.eq_ignore_ascii_case(END))
}

fn bytes<const N: usize>(entry: &[u8], at: usize) -> Result<[u8; N], ParseError> {
    let field = entry.get(at..at + N).ok_or(ParseError)?;
    field.try_into().map_err(|_| ParseError)
}

fn u32_at(entry: &[u8], at: usize) -> Result<u32, ParseError> {
    bytes(entry, at).map(u32::from_le_bytes)
}

fn u64_at(entry: &[u8], at: usize) -> Result<u64, ParseError> {
    bytes(entry, at).map(u64::from_le_bytes)
}

/// `out` = the name in UTF-8 with a NUL. `false`: not valid text, or a NUL in it.
fn read_name(raw: &[u8], out: &mut Vec<u8>) -> bool {
    out.clear();
    let (units, _) = raw.as_chunks::<2>();
    let units = units.iter().map(|c| u16::from_le_bytes(*c));
    for c in char::decode_utf16(units) {
        match c {
            Ok(c) if c != '\0' => {
                out.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
            }
            _ => return false,
        }
    }
    out.push(0);
    true
}

/// Calls `f` for every entry of `buf`, which one call filled. `linked`: see
/// [`is_linked`]; each file then counts as "maybe linked".
pub fn parse(buf: &[u8], linked: bool, mut f: impl FnMut(&Entry)) -> Result<(), ParseError> {
    let mut name = Vec::with_capacity(256);
    let mut rest = buf;
    loop {
        let name_length = u32_at(rest, NAME_LENGTH)? as usize;
        let raw_end = NAME.checked_add(name_length).ok_or(ParseError)?;
        let raw = rest.get(NAME..raw_end).ok_or(ParseError)?;
        if name_length == 0 || !name_length.is_multiple_of(2) {
            return Err(ParseError);
        }
        // Signed in the system's structure; a size below zero is no size.
        let alloc = u64_at(rest, ALLOCATION)?;
        if i64::try_from(alloc).is_err() {
            return Err(ParseError);
        }
        let attributes = u32_at(rest, ATTRIBUTES)?;
        let tag = u32_at(rest, TAG)?;
        let id = u64_at(rest, ID)? ^ u64_at(rest, ID + 8)?;
        let valid = read_name(raw, &mut name);
        // A NUL ends the text of a name that is not valid; it is only counted.
        let text = CStr::from_bytes_until_nul(&name).ok().filter(|_| valid);

        let is_dir = attributes & DIRECTORY != 0;
        let is_reparse = attributes & REPARSE_POINT != 0;
        // What is not here has no attributes here either.
        let is_virtual = attributes & VIRTUAL != 0 && (is_reparse || u32_at(rest, EA_SIZE)? == 0);
        let is_away = is_virtual || attributes & (OFFLINE | RECALL) != 0;
        let kind = if is_reparse && (is_dir || tag & NAME_SURROGATE != 0) {
            Kind::Symlink
        } else if is_dir {
            Kind::Dir
        } else {
            Kind::File
        };
        if !text.is_some_and(|t| matches!(t.to_bytes(), b"." | b"..")) {
            f(&Entry {
                name: text.unwrap_or(c""),
                kind,
                dev: 0,
                ino: id,
                flags: if is_away { DATALESS } else { 0 },
                mount_status: 0,
                links: if linked { 2 } else { 1 },
                alloc,
                // A folder without a usable name cannot be opened; a file still
                // has its size.
                error: u32::from(text.is_none() && is_dir),
            });
        }
        let next = u32_at(rest, NEXT)? as usize;
        if next == 0 {
            return Ok(());
        }
        // An offset into this entry would read it as another one, or forever.
        if next < raw_end {
            return Err(ParseError);
        }
        rest = rest.get(next..).ok_or(ParseError)?;
    }
}

#[cfg(test)]
#[path = "parse_windows_tests.rs"]
mod tests;
