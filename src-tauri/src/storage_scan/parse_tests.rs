//! AC-1: hand-built buffers and one recorded from a real `getattrlistbulk` on
//! `/System/Volumes` (macOS 27.0.1, 2026-12-20).

use super::*;

/// Builds one entry the way the kernel packs it (only returned attributes).
struct B {
    common: u32,
    dir: u32,
    file: u32,
    error: u32,
    name: &'static [u8],
    dev: u32,
    objtype: u32,
    flags: u32,
    ino: u64,
    mount: u32,
    links: u32,
    alloc: u64,
}

fn base(objtype: u32, name: &'static [u8]) -> B {
    let (dir, file) = match objtype {
        VDIR => (DIR, 0),
        _ => (0, FILE),
    };
    B {
        common: COMMON,
        dir,
        file,
        error: 0,
        name,
        dev: 0x0100_000f,
        objtype,
        flags: 0,
        ino: 42,
        mount: 0,
        links: 1,
        alloc: 4096,
    }
}

fn pack(b: &B) -> Vec<u8> {
    let mut fixed: Vec<u8> = Vec::new();
    let w = |v: &mut Vec<u8>, x: u32| v.extend_from_slice(&x.to_ne_bytes());
    for x in [b.common, 0, b.dir, b.file, 0] {
        w(&mut fixed, x);
    }
    if b.common & ATTR_CMN_ERROR != 0 {
        w(&mut fixed, b.error);
    }
    let name_ref_at = fixed.len() + 4;
    if b.common & libc::ATTR_CMN_NAME != 0 {
        w(&mut fixed, 0); // patched below
        w(&mut fixed, b.name.len() as u32 + 1);
    }
    if b.common & libc::ATTR_CMN_DEVID != 0 {
        w(&mut fixed, b.dev);
    }
    if b.common & libc::ATTR_CMN_OBJTYPE != 0 {
        w(&mut fixed, b.objtype);
    }
    if b.common & libc::ATTR_CMN_FLAGS != 0 {
        w(&mut fixed, b.flags);
    }
    if b.common & libc::ATTR_CMN_FILEID != 0 {
        fixed.extend_from_slice(&b.ino.to_ne_bytes());
    }
    if b.dir != 0 {
        w(&mut fixed, b.mount);
    }
    if b.file != 0 {
        w(&mut fixed, b.links);
        fixed.extend_from_slice(&b.alloc.to_ne_bytes());
    }
    let name_at = fixed.len() + 4;
    if b.common & libc::ATTR_CMN_NAME != 0 {
        let off = (name_at - name_ref_at) as u32;
        fixed[name_ref_at - 4..name_ref_at].copy_from_slice(&off.to_ne_bytes());
        fixed.extend_from_slice(b.name);
        fixed.push(0);
    }
    while !fixed.len().is_multiple_of(4) {
        fixed.push(0);
    }
    let mut out = ((fixed.len() + 4) as u32).to_ne_bytes().to_vec();
    out.extend(fixed);
    out
}

fn one(b: &B) -> Entry<'static> {
    let buf: &'static [u8] = Box::leak(pack(b).into_boxed_slice());
    parse(buf, 1).unwrap()[0]
}

#[test]
fn file_dir_symlink_other() {
    let f = one(&base(VREG, b"f"));
    assert_eq!(
        (f.kind, f.name.to_bytes(), f.links, f.alloc, f.ino),
        (Kind::File, &b"f"[..], 1, 4096, 42)
    );
    assert_eq!(f.mount_status, 0, "no mount status on a file");
    let d = one(&base(VDIR, b"dir"));
    assert_eq!(
        (d.kind, d.links, d.alloc, d.mount_status),
        (Kind::Dir, 0, 0, 0)
    );
    assert_eq!(one(&base(VLNK, b"l")).kind, Kind::Symlink);
    let mut fifo = base(7, b"p");
    fifo.alloc = 0;
    assert_eq!(one(&fifo).kind, Kind::Other);
}

#[test]
fn error_entry_precedes_name() {
    let mut b = base(VDIR, b"bad");
    b.error = libc::EACCES as u32;
    let e = one(&b);
    assert_eq!(
        (e.error, e.name.to_bytes()),
        (libc::EACCES as u32, &b"bad"[..])
    );
    // An entry that returned only the error (no name, no type).
    let mut bare = base(VREG, b"");
    bare.common = libc::ATTR_CMN_RETURNED_ATTRS | ATTR_CMN_ERROR;
    bare.file = 0;
    bare.error = 5;
    let e = one(&bare);
    assert_eq!(
        (e.error, e.kind, e.name.to_bytes()),
        (5, Kind::Other, &b""[..])
    );
}

#[test]
fn mount_point_and_trigger_dirs() {
    let mut m = base(VDIR, b"mnt");
    m.mount = libc::DIR_MNTSTATUS_MNTPOINT;
    assert_eq!(one(&m).mount_status, libc::DIR_MNTSTATUS_MNTPOINT);
    m.mount = DIR_MNTSTATUS_TRIGGER;
    assert_eq!(one(&m).mount_status, DIR_MNTSTATUS_TRIGGER);
}

#[test]
fn two_entries_back_to_back() {
    let mut buf = pack(&base(VREG, b"a"));
    let mut d = base(VDIR, b"bb");
    d.flags = SF_DATALESS;
    buf.extend(pack(&d));
    let v = parse(&buf, 2).unwrap();
    assert_eq!(v[0].name.to_bytes(), b"a");
    assert_eq!(
        (v[1].name.to_bytes(), v[1].flags),
        (&b"bb"[..], SF_DATALESS)
    );
}

#[test]
fn truncated_and_overrunning_lengths_are_errors() {
    let buf = pack(&base(VREG, b"file"));
    for cut in [0, 3, 10, buf.len() - 1] {
        assert!(parse(&buf[..cut], 1).is_err(), "cut at {cut}");
    }
    let mut long = buf.clone();
    long[0..4].copy_from_slice(&1000u32.to_ne_bytes());
    assert_eq!(parse(&long, 1), Err(ParseError::Overrun));
    let mut zero = buf.clone();
    zero[0..4].copy_from_slice(&0u32.to_ne_bytes());
    assert_eq!(parse(&zero, 1), Err(ParseError::Overrun));
    // Name reference pointing outside the entry.
    let mut bad_name = buf.clone();
    bad_name[28..32].copy_from_slice(&9999u32.to_ne_bytes());
    assert_eq!(parse(&bad_name, 1), Err(ParseError::Overrun));
    // More entries asked than present.
    assert!(parse(&buf, 2).is_err());
    // An attribute that was not requested.
    let mut extra = buf;
    extra[4..8].copy_from_slice(&(COMMON | 0x400).to_ne_bytes());
    assert_eq!(parse(&extra, 1), Err(ParseError::Unexpected));
}

#[test]
fn recorded_system_volumes_buffer() {
    let buf = include_bytes!("testdata/system_volumes.bin");
    let entries = parse(buf, 12).unwrap();
    let mounted: Vec<&[u8]> = entries
        .iter()
        .filter(|e| e.mount_status & libc::DIR_MNTSTATUS_MNTPOINT != 0)
        .map(|e| e.name.to_bytes())
        .collect();
    assert_eq!(
        mounted,
        [
            &b"Hardware"[..],
            b"Update",
            b"Preboot",
            b"xarts",
            b"VM",
            b"Data",
            b"iSCPreboot"
        ]
    );
    assert!(entries.iter().all(|e| e.kind == Kind::Dir && e.error == 0));
    // The bulk device of a mounted entry is the parent volume's (§3.2).
    assert!(entries.iter().all(|e| e.dev == entries[0].dev));
}
