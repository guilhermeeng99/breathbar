//! What only a real Windows or Linux computer shows (SPEC-0034): one scan of
//! the user's own home, against a second source. CI runs it with `cargo test --
//! --ignored live_ci --nocapture --test-threads=1`. It prints no path and no
//! name, only places of our own catalog.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

use super::catalog::{self, CATALOG};
use super::reader::DirReader;
#[cfg(target_os = "windows")]
use super::reader_tests::{Fixture, allocated_of};
use super::reader_tests::{allocated, options};
use super::tally::Sums;
use super::walk::{Awake, Limits, RootOutcome, Walker, thread_cpu};
use super::{CategoryId, os, run};
use crate::privacy::bases::{Base, Bases};
use crate::privacy::{self, AccessContext, BlockReason, FdaState, Gate};

/// Like the scanner's thread: its priority and its view of cloud files last
/// until it ends.
fn on_scan_thread(job: impl FnOnce(&AccessContext) + Send + 'static) {
    std::thread::spawn(|| {
        assert_eq!(os::set_background_qos(), 0);
        assert_eq!(os::forbid_materialisation(), 0);
        let home = privacy::real_home().expect("a home on the drive of the system");
        job(&privacy::access_context(
            &home,
            FdaState::Granted,
            true,
            false,
            None,
        ));
    })
    .join()
    .unwrap();
}

/// Where the system itself says that `path` leads. Only for a test: on the
/// computers of CI no folder of the user leads to a server.
fn followed(path: &Path) -> Option<PathBuf> {
    let real = path.canonicalize().ok()?;
    #[cfg(target_os = "windows")]
    let real = privacy::bases::without_verbatim(real.to_str()?)?.into();
    Some(real)
}

#[test]
#[ignore = "real computer: CI"]
fn real_folders_are_found() {
    on_scan_thread(|ctx| {
        let bases = Bases::of(&ctx.home);
        for base in [
            Base::Cache,
            Base::Data,
            Base::Local,
            Base::Roaming,
            Base::ProgramData,
            Base::System,
            Base::Downloads,
        ] {
            println!("live_ci: {base:?} found={}", bases.join(base, "").is_some());
        }
        println!("live_ci: {} folders are never read", bases.never.len());
        // The two names that are always there, and more from the system.
        assert!(bases.never.len() >= 2);
        assert_eq!(privacy::gate(&ctx.home, ctx), Gate::Open);
        let closed = |path| privacy::gate(path, ctx) == Gate::Skip;
        assert!(bases.never.iter().all(|path| closed(path)));
        #[cfg(target_os = "windows")]
        for base in [Base::Local, Base::Roaming, Base::ProgramData, Base::System] {
            assert!(bases.join(base, "").is_some(), "{base:?}");
        }
        // The system finds them at the same place.
        #[cfg(target_os = "windows")]
        let theirs = [
            (Base::Local, dirs::data_local_dir()),
            (Base::Roaming, dirs::data_dir()),
            (Base::Downloads, dirs::download_dir()),
        ];
        #[cfg(target_os = "linux")]
        let theirs = [
            (Base::Cache, dirs::cache_dir()),
            (Base::Data, dirs::data_dir()),
        ];
        for (base, path) in theirs {
            let same = bases.join(base, "") == path.and_then(|p| followed(&p));
            assert!(same, "{base:?} is elsewhere");
        }
    });
}

/// Which places are on this computer and how those that refuse say so.
#[test]
#[ignore = "real computer: CI"]
fn places_of_the_catalog() {
    on_scan_thread(|ctx| {
        let mut io = DirReader::new(&ctx.home);
        let mut open = 0;
        for unit in CATALOG {
            for root in unit.roots {
                let Some(path) = catalog::anchor(root, &ctx.home) else {
                    println!("live_ci: {:?} {root:?}: no base here", unit.category);
                    continue;
                };
                let gate = privacy::gate(&path, ctx);
                assert_eq!(gate, Gate::Open, "{root:?}");
                let got = io.root_dev(&path);
                open += u32::from(got.is_ok());
                match (got, io.take_refused()) {
                    (Ok(_), _) => println!("live_ci: {:?} {root:?}: opens", unit.category),
                    (Err(code), None) if privacy::root_is_absent(code, &path) => {
                        println!("live_ci: {:?} {root:?}: not there", unit.category);
                    }
                    (Err(code), _) => {
                        let reason = privacy::classify_root_errno(code, &path, ctx);
                        println!(
                            "live_ci: {:?} {root:?}: code {code}, shown as {reason:?}",
                            unit.category
                        );
                    }
                }
            }
        }
        assert!(open >= 2, "{open} places open");
    });
}

#[test]
#[ignore = "real computer: CI"]
fn whole_scan() {
    on_scan_thread(|ctx| {
        let (wall, cpu) = (Awake::now(), thread_cpu());
        let out = run::scan(ctx, &options(true));
        let (wall, cpu) = (wall.elapsed(), thread_cpu() - cpu);
        for c in &out.categories {
            println!(
                "live_ci: {:?} {:?} {:.1} MB, {} unreadable, parts {:?}",
                c.id,
                c.status,
                c.bytes as f64 / 1e6,
                c.unreadable_dirs,
                c.parts
            );
        }
        println!(
            "live_ci: scan done in {} ms, cpu {} ms, {} opens, {} mounts skipped",
            wall.as_millis(),
            cpu.as_millis(),
            out.attempted.len(),
            out.mounts_skipped
        );
        assert!(!out.categories.is_empty());
        // ci.yml puts 3 MB in each: they are below the folders of the user.
        #[cfg(target_os = "linux")]
        for id in [CategoryId::Trash, CategoryId::AppCaches] {
            let bytes = out.categories.iter().find(|c| c.id == id).map(|c| c.bytes);
            assert!(bytes.is_some_and(|b| b >= 3_000_000), "{id:?}: {bytes:?}");
        }
        assert!(cpu <= Limits::default().cpu * 2);
        let reasons: Vec<_> = out.blocked.iter().map(|b| (b.category, b.reason)).collect();
        println!("live_ci: blocked {reasons:?}");
        for reason in reasons {
            assert_eq!(reason, (CategoryId::Docker, BlockReason::System));
        }
        // Nothing that the user calls theirs was even tried.
        let bases = Bases::of(&ctx.home);
        let own = |p: &Path| bases.never.iter().any(|n| bases.style.is_below(p, n));
        assert_eq!(out.attempted.iter().filter(|p| own(p)).count(), 0);
    });
}

/// The files below `dir`, one system call per file, links left out and (on
/// Linux, like the scan) hard links once: the slow way that the scan avoids.
fn second_source(dir: &Path, seen: &mut HashSet<(u64, u64)>) -> u64 {
    let mut sum = 0;
    for entry in fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        let meta = fs::symlink_metadata(&path).unwrap();
        if meta.is_dir() {
            sum += second_source(&path, seen);
        } else if meta.is_file() && link_id(&meta).is_none_or(|id| seen.insert(id)) {
            sum += allocated(&path);
        }
    }
    sum
}

/// Of a file with more than one name.
#[cfg(target_os = "linux")]
fn link_id(meta: &fs::Metadata) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    (meta.nlink() > 1).then(|| (meta.dev(), meta.ino()))
}

/// The scan does not know them in these folders on Windows (SPEC-0034 §3.4).
#[cfg(target_os = "windows")]
fn link_id(_: &fs::Metadata) -> Option<(u64, u64)> {
    None
}

/// The caches of packages that this computer has: many small files that nobody
/// changes meanwhile.
#[test]
#[ignore = "real computer: CI"]
fn sizes_agree_with_a_second_source() {
    on_scan_thread(|ctx| {
        let mut compared = 0;
        for root in catalog::roots(CategoryId::PackageCaches, None, &ctx.home) {
            let mut walker = Walker::new(ctx, Limits::default());
            let mut sums = Sums::default();
            let outcome = walker.walk_root(&root, &[], &mut sums);
            if outcome != RootOutcome::Read(None) || sums.bytes == 0 || sums.unreadable_dirs > 0 {
                continue;
            }
            let second = second_source(&root, &mut HashSet::new());
            println!(
                "live_ci: place {compared}: {} B, second source {second} B, {} entries",
                sums.bytes, sums.entries
            );
            // Windows may write the size of a folder's entry a little later.
            assert!(sums.bytes.abs_diff(second) <= second / 100, "over 1% apart");
            compared += 1;
        }
        assert!(compared > 0, "no package cache on this computer");
    });
}

/// A listing has the size of a file from the last time that it was closed, and the
/// disk of a virtual machine is open for days, by a program that shares it with
/// nobody.
#[cfg(target_os = "windows")]
#[test]
#[ignore = "real computer: CI"]
fn a_disk_file_in_use_has_the_size_of_now() {
    use std::io::Write;

    let home = Fixture::new("disk");
    let sizes = ["ext4.vhdx", "other.bin"].map(|name| {
        let mut open = home.hold(&format!("AppData/Local/Docker/wsl/disk/{name}"));
        let mut listed = Vec::new();
        for _ in 0..2 {
            open.write_all(&vec![7; 30_000_000]).unwrap();
            DirReader::new(&home.0)
                .read(&home.at("AppData/Local/Docker/wsl/disk"), |e| {
                    if e.name.to_bytes() == name.as_bytes() {
                        listed.push(e.alloc);
                    }
                })
                .unwrap();
        }
        (listed, allocated_of(&open))
    });
    let [(disk, disk_now), (other, other_now)] = sizes;
    println!("live_ci: a disk in use: {disk:?} B, at last {disk_now} B");
    println!("live_ci: another file in use: {other:?} B, at last {other_now} B");
    assert_eq!(disk.last(), Some(&disk_now));
    assert!(disk[0] >= 30_000_000 && disk_now >= 60_000_000);
}

/// The registry of WSL can be read, and only the usual folders pass.
#[cfg(target_os = "windows")]
#[test]
#[ignore = "real computer: CI"]
fn wsl_disks() {
    on_scan_thread(|ctx| {
        let known = os::wsl_base_paths();
        let mut io = DirReader::new(&ctx.home);
        let found = super::walk::expand(&mut io, ctx, &catalog::Root::WslDisks);
        println!("live_ci: {} WSL disks, {} read", known.len(), found.len());
        assert!(found.len() <= known.len());
        for path in found {
            assert_eq!(privacy::gate(&path, ctx), Gate::Open);
        }
    });
}
