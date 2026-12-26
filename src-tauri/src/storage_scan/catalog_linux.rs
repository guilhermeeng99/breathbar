//! PURE: the category table of Linux (SPEC-0034 §3.5), in scan order. Places
//! outside the user's folders are also listed in `privacy::gate_other`.

use super::catalog::{
    Root::{self, Each, In},
    Unit,
};
use super::{CategoryId as C, PartId as P};
use crate::privacy::bases::Base::{Cache, Data, Downloads, Home, System};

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

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub const CATALOG: &[Unit] = &[
    unit(C::Trash, None, &[In(Data, "Trash")]),
    unit(C::Downloads, None, &[In(Downloads, "")]),
    unit(
        C::AppCaches,
        None,
        &[
            In(Cache, ""),
            Each(Home, ".var/app", "cache"),
            Each(Home, "snap", "common/.cache"),
        ],
    ),
    unit(
        C::SandboxedApps,
        None,
        &[
            In(System, "lib/flatpak"),
            In(Data, "flatpak"),
            In(System, "lib/snapd/snaps"),
        ],
    ),
    unit(
        C::SystemUpdates,
        None,
        &[
            In(System, "cache/apt/archives"),
            In(System, "cache/dnf"),
            In(System, "cache/libdnf5"),
            In(System, "cache/pacman/pkg"),
        ],
    ),
    unit(
        C::SystemLogs,
        None,
        &[
            In(System, "log/journal"),
            In(System, "lib/systemd/coredump"),
        ],
    ),
    package(P::Npm, &[In(Home, ".npm")]),
    package(P::Yarn, &[In(Cache, "yarn")]),
    package(P::Pnpm, &[In(Data, "pnpm/store")]),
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
    package(P::Pip, &[In(Cache, "pip")]),
    package(P::Uv, &[In(Cache, "uv")]),
    package(P::Go, &[In(Home, "go/pkg/mod")]),
    package(
        P::Nuget,
        &[In(Home, ".nuget/packages"), In(Data, "NuGet/v3-cache")],
    ),
    unit(
        C::Docker,
        None,
        &[
            In(System, "lib/docker"),
            In(Data, "docker"),
            In(Home, ".docker/desktop/vms/0/data"),
            In(Data, "containers/storage"),
        ],
    ),
    unit(C::NodeModules, None, &[]),
];
