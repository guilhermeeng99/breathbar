//! SPEC-0034 AC-2: listings built byte by byte, as Windows writes them.

use super::*;

const FILE: u32 = 0x20;
const JUNCTION_TAG: u32 = 0xA000_0003;
const SYMLINK_TAG: u32 = 0xA000_000C;
/// OneDrive.
const CLOUD_TAG: u32 = 0x9000_601A;
/// A compressed system file.
const WOF_TAG: u32 = 0x8000_0017;

#[derive(Clone)]
struct Item {
    name: Vec<u16>,
    attributes: u32,
    /// The size of the extended attributes.
    ea: u32,
    tag: u32,
    alloc: i64,
    id: u128,
}

fn item(name: &str, attributes: u32) -> Item {
    Item {
        name: name.encode_utf16().collect(),
        attributes,
        ea: 0,
        tag: 0,
        alloc: 4096,
        id: 7,
    }
}

/// Entries start at 8-byte boundaries; the last one has the offset 0.
fn listing(items: &[Item]) -> Vec<u8> {
    let mut buf = Vec::new();
    for (i, it) in items.iter().enumerate() {
        let start = buf.len();
        buf.resize(start + NAME, 0);
        let mut put = |at: usize, bytes: &[u8]| {
            buf[start + at..start + at + bytes.len()].copy_from_slice(bytes);
        };
        put(40, &123i64.to_le_bytes()); // EndOfFile, not used
        put(ALLOCATION, &it.alloc.to_le_bytes());
        put(ATTRIBUTES, &it.attributes.to_le_bytes());
        put(NAME_LENGTH, &(it.name.len() as u32 * 2).to_le_bytes());
        put(EA_SIZE, &it.ea.to_le_bytes());
        put(TAG, &it.tag.to_le_bytes());
        put(ID, &it.id.to_le_bytes());
        buf.extend(it.name.iter().flat_map(|u| u.to_le_bytes()));
        if i + 1 < items.len() {
            buf.resize(buf.len().next_multiple_of(8), 0);
            let next = (buf.len() - start) as u32;
            buf[start..start + 4].copy_from_slice(&next.to_le_bytes());
        }
    }
    buf
}

#[derive(Debug, PartialEq)]
struct Seen {
    name: String,
    kind: Kind,
    flags: u32,
    error: u32,
}

fn seen(buf: &[u8]) -> Result<Vec<Seen>, ParseError> {
    let mut out = Vec::new();
    parse(buf, false, |e| {
        out.push(Seen {
            name: e.name.to_str().unwrap().to_owned(),
            kind: e.kind,
            flags: e.flags,
            error: e.error,
        });
    })
    .map(|()| out)
}

fn one(attributes: u32, tag: u32) -> (Kind, u32) {
    let buf = listing(&[Item {
        tag,
        ..item("x", attributes)
    }]);
    let all = seen(&buf).unwrap();
    assert_eq!((all.len(), all[0].error), (1, 0));
    (all[0].kind, all[0].flags)
}

#[test]
fn kinds_and_flags() {
    assert_eq!(one(FILE, 0), (Kind::File, 0));
    assert_eq!(one(DIRECTORY, 0), (Kind::Dir, 0));
    // Never entered: junctions, mounted volumes, folder links, cloud folders.
    let link = DIRECTORY | REPARSE_POINT;
    assert_eq!(one(link, JUNCTION_TAG), (Kind::Symlink, 0));
    assert_eq!(one(link, SYMLINK_TAG), (Kind::Symlink, 0));
    assert_eq!(one(link, CLOUD_TAG), (Kind::Symlink, 0));
    assert_eq!(one(FILE | REPARSE_POINT, SYMLINK_TAG), (Kind::Symlink, 0));
    // A compressed or a cloud file that is on this disk has a size here.
    assert_eq!(one(FILE | REPARSE_POINT, WOF_TAG), (Kind::File, 0));
    assert_eq!(one(FILE | REPARSE_POINT, CLOUD_TAG), (Kind::File, 0));
    for cloud in [0x1000, 0x4_0000, 0x40_0000] {
        assert_eq!(one(DIRECTORY | cloud, 0), (Kind::Dir, DATALESS));
        assert_eq!(one(FILE | cloud, 0), (Kind::File, DATALESS));
    }
    // Without the reparse attribute the tag means nothing.
    assert_eq!(one(DIRECTORY, SYMLINK_TAG), (Kind::Dir, 0));
}

/// With its option `metadata`, Linux on Windows gives extended attributes to the
/// folders that it makes. They share a bit with "nothing of it is here".
#[test]
fn folders_with_extended_attributes_are_here() {
    // Open, the bit has only the first meaning.
    assert!(!is_elsewhere(DIRECTORY | VIRTUAL));
    assert!(!is_elsewhere(DIRECTORY));
    for away in [REPARSE_POINT, 0x1000, 0x40_0000] {
        assert!(is_elsewhere(DIRECTORY | away), "{away:#x}");
        assert!(is_elsewhere(DIRECTORY | VIRTUAL | away), "{away:#x}");
    }
    // In a listing it has the second one, unless the attributes are there.
    let flags = |attributes, ea| {
        let folder = item("code", attributes);
        seen(&listing(&[Item { ea, ..folder }])).unwrap()[0].flags
    };
    assert_eq!(flags(DIRECTORY | VIRTUAL, 0), DATALESS);
    assert_eq!(flags(DIRECTORY | VIRTUAL, 48), 0);
    assert_eq!(flags(DIRECTORY | VIRTUAL | REPARSE_POINT, 48), DATALESS);
    for away in [0x1000, 0x40_0000] {
        assert_eq!(flags(DIRECTORY | away, 48), DATALESS, "{away:#x}");
    }
}

/// Only for these the system is asked a second time, by name.
#[test]
fn disks_of_virtual_machines() {
    let is_disk = |name: &str, attributes: u32| {
        let mut disk = None;
        parse(&listing(&[item(name, attributes)]), false, |e| {
            disk = Some(is_disk_file(e));
        })
        .unwrap();
        disk.unwrap()
    };
    for name in ["ext4.vhdx", "docker_data.VHDX", ".vhdx"] {
        assert!(is_disk(name, FILE), "{name}");
        assert!(!is_disk(name, DIRECTORY), "{name}");
        assert!(!is_disk(name, FILE | 0x40_0000), "{name} in the cloud");
    }
    for name in ["ext4.vhdx.zip", "vhdx", "é", "x"] {
        assert!(!is_disk(name, FILE), "{name}");
    }
}

#[test]
fn sizes_ids_and_links() {
    let buf = listing(&[
        Item {
            alloc: 5 << 30,
            id: (3 << 64) | 5,
            ..item("a", FILE)
        },
        Item {
            alloc: 0,
            ..item("resident", FILE)
        },
    ]);
    for (linked, links) in [(false, 1), (true, 2)] {
        let mut all = Vec::new();
        parse(&buf, linked, |e| {
            all.push((e.alloc, e.ino, e.dev, e.links, e.mount_status));
        })
        .unwrap();
        assert_eq!(all, [(5 << 30, 6, 0, links, 0), (0, 7, 0, links, 0)]);
    }
}

#[test]
fn names() {
    let all = seen(&listing(&[
        item(".", DIRECTORY),
        item("..", DIRECTORY),
        item("Relatório da Júlia 📁.txt", FILE),
        item("...", DIRECTORY),
    ]))
    .unwrap();
    let names: Vec<&str> = all.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Relatório da Júlia 📁.txt", "..."]);

    // Half of a surrogate pair, and a NUL: a folder is not entered, a file
    // still counts.
    for bad in [vec![0x61, 0xD83D], vec![0x61, 0, 0x62]] {
        let with = |attributes| Item {
            name: bad.clone(),
            ..item("", attributes)
        };
        let all = seen(&listing(&[with(DIRECTORY), with(FILE), item("next", FILE)])).unwrap();
        let shown: Vec<_> = all.iter().map(|s| (s.name.as_str(), s.error)).collect();
        assert_eq!(shown, [("", 1), ("", 0), ("next", 0)]);
    }
}

#[test]
fn bad_buffers_are_errors() {
    let good = listing(&[item("first", FILE), item("second", DIRECTORY)]);
    assert_eq!(seen(&good).unwrap().len(), 2);
    // Every cut is an error, and none panics.
    for len in 0..good.len() {
        assert_eq!(seen(&good[..len]), Err(ParseError), "cut at {len}");
    }
    let patched = |at: usize, value: &[u8]| {
        let mut buf = good.clone();
        buf[at..at + value.len()].copy_from_slice(value);
        seen(&buf)
    };
    // The next entry: inside this one, outside the buffer, far away.
    for next in [1u32, 8, 88, 97, 4096, u32::MAX] {
        assert_eq!(
            patched(NEXT, &next.to_le_bytes()),
            Err(ParseError),
            "{next}"
        );
    }
    // Inside this one, where the name happens to look like a listing.
    let mut trap = item("", FILE);
    trap.name = listing(&[item("fake", FILE)])
        .chunks(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    let mut trap = listing(&[trap]);
    trap[..4].copy_from_slice(&(NAME as u32).to_le_bytes());
    assert_eq!(seen(&trap), Err(ParseError));
    // The name: none, half a unit, longer than the buffer.
    for length in [0u32, 3, 4096, u32::MAX] {
        let got = patched(NAME_LENGTH, &length.to_le_bytes());
        assert_eq!(got, Err(ParseError), "{length}");
    }
    assert_eq!(patched(ALLOCATION, &(-1i64).to_le_bytes()), Err(ParseError));
    assert_eq!(seen(&[]), Err(ParseError));
}

/// Any 32-bit value in any field: an answer or an error, never a panic and
/// never an endless loop.
#[test]
fn wrong_fields_never_panic() {
    let good = listing(&[item("a", FILE), item("b", DIRECTORY), item("c", FILE)]);
    for at in (0..good.len() - 4).step_by(4) {
        for value in [
            0u32,
            1,
            2,
            7,
            0x60,
            0x68,
            0x7FFF_FFFF,
            0xFFFF_FFFE,
            u32::MAX,
        ] {
            let mut buf = good.clone();
            buf[at..at + 4].copy_from_slice(&value.to_le_bytes());
            assert!(seen(&buf).map_or(0, |all| all.len()) <= 3);
        }
    }
}

#[test]
fn folders_with_hard_links() {
    for dir in [
        r"C:\code\app\node_modules",
        r"C:\code\app\NODE_MODULES\react",
        r"C:\Users\ana\AppData\Local\pnpm\store\v3",
        r"C:\Users\ana\.bun\install\cache",
        r"C:\Windows.old\Windows\System32",
        r"C:\$WINDOWS.~BT\NewOS",
    ] {
        assert!(is_linked(Path::new(dir)), "{dir}");
    }
    for dir in [
        r"C:\code\app",
        r"C:\code\my-node_modules-copy",
        r"C:\pnpm2",
        r"C:\Windows\SoftwareDistribution\Download",
    ] {
        assert!(!is_linked(Path::new(dir)), "{dir}");
    }
}
