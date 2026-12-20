//! `getattrlistbulk` buffer → `Entry` (SPEC-0018 §3.5), pure. Each entry is a
//! `u32` length, the returned `attribute_set_t`, then the returned attributes
//! in bit order: `ATTR_CMN_ERROR` first (it precedes the name), the name
//! `attrreference_t`, the other common attributes, `ATTR_DIR_MOUNTSTATUS`, the
//! file attributes. The layout follows the returned set (attributes not valid
//! for an entry, such as mount status on a file, are not in it). Every read
//! is bounds-checked.

use std::ffi::CStr;

/// `sys/attr.h` values missing from `libc`.
pub const ATTR_CMN_ERROR: u32 = 0x2000_0000;
pub const DIR_MNTSTATUS_TRIGGER: u32 = 0x2;
/// `sys/stat.h`.
pub const SF_DATALESS: u32 = 0x4000_0000;
/// `sys/vnode.h` `enum vtype`.
pub const VREG: u32 = 1;
pub const VDIR: u32 = 2;
pub const VLNK: u32 = 5;

/// The requested attributes (the walker's `attrlist`).
pub const COMMON: u32 = libc::ATTR_CMN_RETURNED_ATTRS
    | libc::ATTR_CMN_NAME
    | libc::ATTR_CMN_DEVID
    | libc::ATTR_CMN_OBJTYPE
    | libc::ATTR_CMN_FLAGS
    | libc::ATTR_CMN_FILEID
    | ATTR_CMN_ERROR;
pub const DIR: u32 = libc::ATTR_DIR_MOUNTSTATUS;
pub const FILE: u32 = libc::ATTR_FILE_LINKCOUNT | libc::ATTR_FILE_ALLOCSIZE;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    File,
    Dir,
    Symlink,
    /// Sockets, fifos, devices; also an entry without a returned type.
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry<'a> {
    pub name: &'a CStr,
    pub kind: Kind,
    pub dev: u32,
    pub ino: u64,
    pub flags: u32,
    pub mount_status: u32,
    pub links: u32,
    pub alloc: u64,
    pub error: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParseError {
    /// A length or reference that overruns the buffer or its entry.
    Overrun,
    /// The returned set has an attribute that was not requested.
    Unexpected,
    /// A name without its NUL terminator.
    BadName,
}

struct Cursor<'a> {
    entry: &'a [u8],
    at: usize,
}

impl<'a> Cursor<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], ParseError> {
        let end = self.at.checked_add(n).ok_or(ParseError::Overrun)?;
        let s = self.entry.get(self.at..end).ok_or(ParseError::Overrun)?;
        self.at = end;
        Ok(s)
    }
    fn u32(&mut self) -> Result<u32, ParseError> {
        let b = self.take(4)?;
        Ok(u32::from_ne_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn u64(&mut self) -> Result<u64, ParseError> {
        let b = self.take(8)?;
        let mut a = [0u8; 8];
        a.copy_from_slice(b);
        Ok(u64::from_ne_bytes(a))
    }
}

/// Decodes `count` entries of `buf`. Any overrun is an error, never a panic.
pub fn parse(buf: &[u8], count: usize) -> Result<Vec<Entry<'_>>, ParseError> {
    let mut out = Vec::with_capacity(count);
    let mut pos = 0usize;
    for _ in 0..count {
        let len_bytes = buf.get(pos..pos + 4).ok_or(ParseError::Overrun)?;
        let len =
            u32::from_ne_bytes([len_bytes[0], len_bytes[1], len_bytes[2], len_bytes[3]]) as usize;
        if len < 4 {
            return Err(ParseError::Overrun);
        }
        let end = pos.checked_add(len).ok_or(ParseError::Overrun)?;
        let entry = buf.get(pos..end).ok_or(ParseError::Overrun)?;
        out.push(parse_entry(entry)?);
        pos = end;
    }
    Ok(out)
}

fn parse_entry(entry: &[u8]) -> Result<Entry<'_>, ParseError> {
    let mut c = Cursor { entry, at: 4 };
    let (common, vol, dir, file, fork) = (c.u32()?, c.u32()?, c.u32()?, c.u32()?, c.u32()?);
    if common & !COMMON != 0 || dir & !DIR != 0 || file & !FILE != 0 || vol != 0 || fork != 0 {
        return Err(ParseError::Unexpected);
    }
    let mut e = Entry {
        name: c"",
        kind: Kind::Other,
        dev: 0,
        ino: 0,
        flags: 0,
        mount_status: 0,
        links: 0,
        alloc: 0,
        error: 0,
    };
    if common & ATTR_CMN_ERROR != 0 {
        e.error = c.u32()?;
    }
    if common & libc::ATTR_CMN_NAME != 0 {
        let base = c.at;
        let offset = c.u32()? as i32;
        let length = c.u32()? as usize;
        let start =
            usize::try_from(base as i64 + i64::from(offset)).map_err(|_| ParseError::Overrun)?;
        let end = start.checked_add(length).ok_or(ParseError::Overrun)?;
        let bytes = entry.get(start..end).ok_or(ParseError::Overrun)?;
        e.name = CStr::from_bytes_until_nul(bytes).map_err(|_| ParseError::BadName)?;
    }
    if common & libc::ATTR_CMN_DEVID != 0 {
        e.dev = c.u32()?;
    }
    if common & libc::ATTR_CMN_OBJTYPE != 0 {
        e.kind = match c.u32()? {
            VREG => Kind::File,
            VDIR => Kind::Dir,
            VLNK => Kind::Symlink,
            _ => Kind::Other,
        };
    }
    if common & libc::ATTR_CMN_FLAGS != 0 {
        e.flags = c.u32()?;
    }
    if common & libc::ATTR_CMN_FILEID != 0 {
        e.ino = c.u64()?;
    }
    if dir & libc::ATTR_DIR_MOUNTSTATUS != 0 {
        e.mount_status = c.u32()?;
    }
    if file & libc::ATTR_FILE_LINKCOUNT != 0 {
        e.links = c.u32()?;
    }
    if file & libc::ATTR_FILE_ALLOCSIZE != 0 {
        e.alloc = c.u64()?;
    }
    Ok(e)
}

#[cfg(test)]
#[path = "parse_tests.rs"]
mod tests;
