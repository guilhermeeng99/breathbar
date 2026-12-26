//! SPEC-0034 AC-4 and AC-11 on Windows: folders whose content is elsewhere are
//! never listed, because that could already contact a server. And the local ones
//! that look alike are.

use std::fs::OpenOptions;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::path::Path;

use windows::Wdk::Storage::FileSystem::{NtSetEaFile, RtlSetThreadPlaceholderCompatibilityMode};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_OFFLINE, FILE_FLAG_BACKUP_SEMANTICS, FILE_WRITE_EA, SetFileAttributesW,
};
use windows::Win32::System::IO::IO_STATUS_BLOCK;
use windows::core::HSTRING;

use super::reader::DirReader;
use super::reader_tests::{Fixture, allocated, category, list, options};
use super::walk::DirError;
use super::{CategoryId, PartId, os};

/// Neither as the root nor as a folder inside one.
#[test]
fn folders_marked_offline_are_never_listed() {
    let home = Fixture::new("offline");
    home.file(".cargo/registry/big", 3_000_000);
    home.file(".gradle/caches/away/big", 3_000_000);
    let near = home.file(".gradle/caches/near", 5000);
    for rel in [".cargo/registry", ".gradle/caches/away"] {
        let path = HSTRING::from(home.at(rel).as_path());
        // SAFETY: the string ends with a NUL and lives for the call.
        unsafe { SetFileAttributesW(&path, FILE_ATTRIBUTE_OFFLINE) }.unwrap();
    }
    let mut io = DirReader::new(&home.0);
    assert_eq!(io.root_dev(&home.at(".cargo/registry")), Err(4395));
    let away = home.at(".gradle/caches/away");
    assert!(matches!(list(&mut io, &away), Err(DirError::Open(4395))));

    let out = home.scan(&options(false), false);
    let packages = category(&out, CategoryId::PackageCaches).unwrap();
    assert_eq!(packages.parts, [(PartId::Gradle, allocated(&near))]);
    assert!(!out.attempted.contains(&away));
}

/// A thread on which cloud folders look like local ones opens nothing.
#[test]
fn a_thread_that_does_not_see_cloud_files_reads_nothing() {
    /// `PHCM_DISGUISE_PLACEHOLDERS` of `ntifs.h`.
    const DISGUISE: i8 = 1;

    let home = Fixture::new("hidden");
    home.file("place/x", 1);
    let place = home.at("place");
    assert!(DirReader::new(&home.0).root_dev(&place).is_ok());
    // SAFETY: changes one number of the calling thread.
    let former = unsafe { RtlSetThreadPlaceholderCompatibilityMode(DISGUISE) };
    assert_eq!(former, 2);
    assert!(!os::cloud_files_are_visible());
    let mut io = DirReader::new(&home.0);
    assert!(io.root_dev(&place).is_err());
    assert!(matches!(list(&mut io, &home.0), Err(DirError::Open(_))));
}

/// Gives `dir` an extended attribute, like Linux on Windows does.
fn mark(dir: &Path) {
    let open = OpenOptions::new()
        .access_mode(FILE_WRITE_EA.0)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0)
        .open(dir)
        .unwrap();
    // `FILE_FULL_EA_INFORMATION`: no next one, no flags, the length of the name
    // and of the value, then the name with a NUL and the value.
    let (name, value) = (b"BREATHBAR", b"test");
    let mut entry = vec![0u8; 4];
    entry.extend([0, name.len() as u8, value.len() as u8, 0]);
    entry.extend(name);
    entry.push(0);
    entry.extend(value);
    // It must start at a multiple of 4.
    let words: Vec<u32> = entry
        .chunks(4)
        .map(|c| u32::from_le_bytes(std::array::from_fn(|i| c.get(i).copied().unwrap_or(0))))
        .collect();
    let mut status = IO_STATUS_BLOCK::default();
    // SAFETY: `open` lives for the call, and `words` is aligned and not shorter
    // than the given length.
    let set = unsafe {
        NtSetEaFile(
            HANDLE(open.as_raw_handle()),
            &raw mut status,
            words.as_ptr().cast(),
            entry.len() as u32,
        )
    };
    assert!(set.is_ok(), "{set:?}");
}

/// As the root, and as a folder inside one.
#[test]
fn folders_with_extended_attributes_are_listed() {
    let home = Fixture::new("attributes");
    let root = home.file(".cargo/registry/big", 3_000_000);
    let inside = home.file(".gradle/caches/near/big", 3_000_000);
    for rel in [".cargo/registry", ".gradle/caches/near"] {
        mark(&home.at(rel));
    }
    let out = home.scan(&options(false), false);
    let packages = category(&out, CategoryId::PackageCaches).unwrap();
    let want = [
        (PartId::Cargo, allocated(&root)),
        (PartId::Gradle, allocated(&inside)),
    ];
    assert_eq!(packages.parts, want);
    assert_eq!(packages.unreadable_dirs, 0);
}
