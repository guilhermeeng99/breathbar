//! SPEC-0034 AC-4 and AC-11 on Windows: folders whose content is elsewhere are
//! never listed, because that could already contact a server.

use windows::Wdk::Storage::FileSystem::RtlSetThreadPlaceholderCompatibilityMode;
use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_OFFLINE, SetFileAttributesW};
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
