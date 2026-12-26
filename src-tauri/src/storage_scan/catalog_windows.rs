//! PURE: the category table of Windows (SPEC-0034 §3.5), in scan order. Places
//! outside the user's folders are also listed in `privacy::gate_other`.

use super::catalog::{
    Root::{self, Each, In},
    Unit,
};
use super::{CategoryId as C, PartId as P};
use crate::privacy::bases::Base::{Downloads, Home, Local, ProgramData, Roaming, System};

const fn unit(category: C, part: Option<P>, roots: &'static [Root]) -> Unit {
    Unit {
        category,
        part,
        roots,
    }
}

const fn package(part: P, roots: &'static [Root]) -> Unit {
    unit(C::PackageCaches, Some(part), roots)
}

const CHROME: &str = "Google/Chrome/User Data";
const EDGE: &str = "Microsoft/Edge/User Data";
const BRAVE: &str = "BraveSoftware/Brave-Browser/User Data";
const CACHE_STORAGE: &str = "Service Worker/CacheStorage";

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub const CATALOG: &[Unit] = &[
    // One folder per user; those of the others do not open.
    unit(C::Trash, None, &[Each(System, "$Recycle.Bin", "")]),
    unit(C::Downloads, None, &[In(Downloads, "")]),
    unit(
        C::AppCaches,
        None,
        &[
            In(Local, "Temp"),
            // One folder per browser profile.
            Each(Local, CHROME, "Cache"),
            Each(Local, CHROME, "Code Cache"),
            Each(Local, CHROME, CACHE_STORAGE),
            Each(Local, EDGE, "Cache"),
            Each(Local, EDGE, "Code Cache"),
            Each(Local, EDGE, CACHE_STORAGE),
            Each(Local, BRAVE, "Cache"),
            Each(Local, BRAVE, "Code Cache"),
            Each(Local, BRAVE, CACHE_STORAGE),
            Each(Local, "Mozilla/Firefox/Profiles", "cache2"),
            // Electron apps.
            Each(Roaming, "", "Cache"),
            Each(Roaming, "", "Code Cache"),
            In(Local, "Microsoft/Windows/INetCache"),
            In(Local, "D3DSCache"),
            In(Local, "NVIDIA/DXCache"),
            In(Local, "CrashDumps"),
        ],
    ),
    unit(
        C::SystemUpdates,
        None,
        &[
            In(System, "Windows/SoftwareDistribution/Download"),
            In(System, "Windows.old"),
            In(System, "$WINDOWS.~BT"),
        ],
    ),
    package(P::Npm, &[In(Local, "npm-cache")]),
    package(P::Yarn, &[In(Local, "Yarn/Cache")]),
    package(P::Pnpm, &[In(Local, "pnpm/store")]),
    package(P::Bun, &[In(Home, ".bun/install/cache")]),
    package(
        P::Cargo,
        &[In(Home, ".cargo/registry"), In(Home, ".cargo/git")],
    ),
    package(
        P::Gradle,
        &[
            In(Home, ".gradle/caches"),
            In(Home, ".gradle/wrapper/dists"),
        ],
    ),
    package(P::Maven, &[In(Home, ".m2/repository")]),
    package(P::Pip, &[In(Local, "pip/Cache")]),
    package(P::Uv, &[In(Local, "uv/cache")]),
    package(P::Go, &[In(Home, "go/pkg/mod"), In(Local, "go-build")]),
    package(
        P::Nuget,
        &[In(Home, ".nuget/packages"), In(Local, "NuGet/v3-cache")],
    ),
    package(
        P::VisualStudio,
        &[In(ProgramData, "Microsoft/VisualStudio/Packages")],
    ),
    unit(
        C::Docker,
        None,
        &[
            In(Local, "Docker/wsl"),
            In(Local, "Docker/vm-data"),
            In(ProgramData, "DockerDesktop/vm-data"),
        ],
    ),
    unit(C::Wsl, None, &[Root::WslDisks]),
    unit(
        C::DeviceBackups,
        None,
        &[
            In(Home, "Apple/MobileSync/Backup"),
            In(Roaming, "Apple Computer/MobileSync/Backup"),
        ],
    ),
    unit(C::NodeModules, None, &[]),
];
