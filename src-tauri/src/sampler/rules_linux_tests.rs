//! SPEC-0031 AC-2 to AC-4 for Linux. The files are short and made up, in the
//! format that the kernel documents; only `arcstats` comes from a real computer.

use super::*;

const MB: u64 = 1_000_000;
const GB: u64 = 1_000 * MB;
const GIB: u64 = 1 << 30;
const KIB: u64 = 1024;

const MEMINFO: &str = "\
MemTotal:       16303428 kB
MemFree:          712044 kB
MemAvailable:    9182364 kB
Buffers:          402560 kB
Cached:          8014932 kB
SwapCached:        11204 kB
SwapTotal:       8388604 kB
SwapFree:        8101116 kB
Zswap:             20480 kB
Zswapped:          71680 kB
Dirty:               412 kB
HugePages_Total:       0
Hugepagesize:       2048 kB
DirectMap4k:      472896 kB
";

const PSI: &str = "\
some avg10=12.34 avg60=3.21 avg300=0.80 total=183726451
full avg10=4.05 avg60=1.10 avg300=0.25 total=93726451
";

const HEADER: &str = "Filename\t\t\t\tType\t\tSize\t\tUsed\t\tPriority\n";
const DISK: &str = "/dev/nvme0n1p3                          partition\t8388604\t\t287488\t\t-2\n";
const ZRAM: &str = "/dev/zram0                              partition\t4194300\t\t1048576\t\t100\n";
const FILE: &str = "/mnt/my\\040disk/swap file\\040(deleted) file\t\t2097148\t\t1024\t\t-3\n";

#[test]
fn parsers() {
    let m = parse_meminfo(MEMINFO).unwrap();
    assert_eq!(
        m,
        MemInfo {
            total: 16_303_428 * KIB,
            available: 9_182_364 * KIB,
            swap_total: 8_388_604 * KIB,
            swap_free: 8_101_116 * KIB,
            zswapped: 71_680 * KIB,
        }
    );
    assert_eq!(pressure_pct(&m), 44);
    let without = |name: &str| {
        let lines = MEMINFO.lines().filter(|l| !l.starts_with(name));
        parse_meminfo(&lines.collect::<Vec<_>>().join("\n"))
    };
    assert_eq!(without("MemAvailable"), None, "never a guess");
    assert_eq!(without("MemTotal"), None);
    assert_eq!(without("Zswapped").unwrap().zswapped, 0, "an older kernel");
    let no_swap = without("Swap").unwrap();
    assert_eq!((no_swap.swap_total, no_swap.swap_free), (0, 0));
    assert_eq!(parse_meminfo(""), None);
    assert_eq!(parse_meminfo("MemTotal: 0 kB\nMemAvailable: 0 kB\n"), None);
    assert_eq!(parse_meminfo("MemTotal: x kB\nMemAvailable: 1 kB\n"), None);

    let psi = parse_psi(PSI).unwrap();
    assert_eq!((psi.some_avg10, psi.full_avg10), (12.34, 4.05));
    for bad in [
        "",
        "some avg10=1.00 total=1\n",
        "some avg10=x\nfull avg10=1\n",
        "some avg10=nan\nfull avg10=1\n",
    ] {
        assert_eq!(parse_psi(bad), None, "{bad:?}");
    }

    assert_eq!(
        parse_pswpout("pswpin 511\npswpout 40321\npgalloc_dma 0\n"),
        Some(40_321)
    );
    assert_eq!(parse_pswpout("zswpout 12\nnr_dirty 1\n"), None);
}

#[test]
fn swap_files() {
    let swaps = |lines: &[&str]| parse_swaps(&format!("{HEADER}{}", lines.concat()));
    let disk = Swaps {
        disk_total: 8_388_604 * KIB,
        disk_used: 287_488 * KIB,
        zram: false,
    };
    assert_eq!(swaps(&[]), Swaps::default());
    assert_eq!(parse_swaps(""), Swaps::default());
    assert_eq!(swaps(&[DISK]), disk);
    let zram = Swaps {
        zram: true,
        ..Swaps::default()
    };
    assert_eq!(swaps(&[ZRAM]), zram, "its pages stay in memory");
    assert_eq!(swaps(&[ZRAM, DISK]), Swaps { zram: true, ..disk });
    // The columns stay right with spaces in the name.
    let both = swaps(&[DISK, FILE]);
    assert_eq!(both.disk_total, (8_388_604 + 2_097_148) * KIB);
    assert_eq!(both.disk_used, (287_488 + 1_024) * KIB);
}

/// AC-3: the head of a real file and the rows around those that count, from
/// <https://forum.proxmox.com/threads/arcstat-py-confusing-output.42584/>.
#[test]
fn arcstats() {
    const ARC: &str = "\
6 1 0x01 91 4368 2442007230 349203140231
name                            type data
hits                            4    51445
c                               4    4000000000
c_min                           4    33554432
c_max                           4    4000000000
size                            4    158319816
";
    assert_eq!(parse_arcstats(ARC), Some((158_319_816, 33_554_432)));
    let without = ARC.replace("c_min ", "c_mim ");
    assert_eq!(parse_arcstats(&without), None);
    assert_eq!(parse_arcstats(""), None);

    let m = MemInfo {
        total: 32 * GIB,
        available: 2 * GIB,
        ..MemInfo::default()
    };
    assert_eq!(with_arc(m, None), m);
    let more = with_arc(m, parse_arcstats(ARC));
    assert_eq!(more.available, 2 * GIB + 158_319_816 - 33_554_432);
    assert_eq!(with_arc(m, Some((1, 2))).available, 2 * GIB, "below c_min");
    assert_eq!(with_arc(m, Some((u64::MAX, 0))).available, 32 * GIB);
}

/// AC-4: which column goes where, and what is left out.
#[test]
fn stat_rows() {
    const STAT: &str = "\
cpu  400 40 80 2000 200 12 8 60 5 0
cpu0 100 10 20 1000 50 3 2 30 5 0
cpu1 300 30 60 1000 150 9 6 30 0 0
intr 91823 12 0 0
ctxt 8123912
btime 1797757200
softirq 1231 1 2
";
    // user, system + irq + softirq, idle + iowait, nice.
    assert_eq!(
        parse_stat(STAT),
        vec![[100, 25, 1050, 10], [300, 75, 1150, 30]]
    );
    assert_eq!(parse_stat("cpu0 1 2 3 4\n"), vec![[1, 3, 4, 2]]);
    assert!(parse_stat("cpu  1 2 3 4\n").is_empty());
    assert!(parse_stat("cpu0 1 2 3\ncpufreq 1 2 3 4\n").is_empty());
    assert!(parse_stat("").is_empty());
}

const QUIET: Option<Psi> = Some(Psi {
    some_avg10: 0.0,
    full_avg10: 0.0,
});

fn psi(some_avg10: f32, full_avg10: f32) -> Option<Psi> {
    Some(Psi {
        some_avg10,
        full_avg10,
    })
}

/// AC-2.
#[test]
fn levels() {
    use PressureLevel::{Critical, Normal, Warn};
    // (total, Warn line, Critical line): 10% and 5%, not above 1,600 and 800 MB.
    for (total, warn, critical) in [
        (4 * GB, 400 * MB, 200 * MB),
        (8 * GB, 800 * MB, 400 * MB),
        (16 * GB, 1_600 * MB, 800 * MB),
        (64 * GB, 1_600 * MB, 800 * MB),
    ] {
        for swap in [0, 8 * GB] {
            let at = |available, swap_free, psi| {
                let m = MemInfo {
                    total,
                    available,
                    swap_total: swap,
                    swap_free,
                    zswapped: 0,
                };
                level(&m, psi)
            };
            // Without PSI the swap does not count.
            for (available, want) in [
                (warn + 1, Normal),
                (warn, Warn),
                (critical + 1, Warn),
                (critical, Critical),
                (0, Critical),
            ] {
                assert_eq!(at(available, swap, None), want, "{total} {available}");
            }
            // With PSI the lines need a swap that is as good as full, or none.
            let full = swap / 20;
            for (available, want) in [
                (warn + 1, Normal),
                (warn, Warn),
                (critical + 1, Warn),
                (critical, Critical),
            ] {
                assert_eq!(at(available, full, QUIET), want, "{total} {available}");
            }
            if swap > 0 {
                assert_eq!(at(critical, swap, QUIET), Normal, "swap is left");
                assert_eq!(at(warn, swap / 10, QUIET), Warn);
                assert_eq!(at(warn, swap / 10 + 1, QUIET), Normal);
                assert_eq!(at(critical, swap / 20 + 1, QUIET), Warn);
            }
            // PSI counts only up to a quarter of the memory free, and 4 GB.
            let most = (total / 4).min(4 * GB);
            assert_eq!(at(most, swap, psi(9.99, 9.99)), Normal);
            assert_eq!(at(most, swap, psi(10.0, 9.99)), Warn);
            assert_eq!(at(most, swap, psi(10.0, 10.0)), Critical);
            assert_eq!(at(most + 1, swap, psi(100.0, 100.0)), Normal);
        }
    }
    // The computers of the criterion.
    let gib = |x: f64| (x * GIB as f64) as u64;
    let m = |total: u64, available: u64| MemInfo {
        total,
        available,
        ..MemInfo::default()
    };
    assert_eq!(level(&m(64 * GB, 40 * GB), psi(60.0, 25.0)), Normal);
    // A container at its own limit, on computers with plenty left.
    assert_eq!(level(&m(64 * GB, 15 * GB), psi(60.0, 25.0)), Normal);
    assert_eq!(level(&m(128 * GB, 10 * GB), psi(60.0, 25.0)), Normal);
    assert_eq!(level(&m(8 * GB, 900 * MB), psi(45.0, 20.0)), Critical);
    for (total, available, want) in [
        (64, 3.1, Normal),
        (64, 1.4, Warn),
        (64, 0.7, Critical),
        (32, 3.1, Normal),
    ] {
        assert_eq!(level(&m(total * GB, gib(available)), QUIET), want);
    }
}

/// AC-4: which swap-outs count, and which swap is on a disk.
#[test]
fn swap_on_a_disk() {
    let m = |available| MemInfo {
        total: 8 * GB,
        available,
        zswapped: 300 * MB,
        ..MemInfo::default()
    };
    let disk = Swaps {
        disk_total: 4 * GB,
        disk_used: GB,
        zram: false,
    };
    let zram = Swaps { zram: true, ..disk };
    // 80% and 79% in use.
    assert!(pswpout_counts(&disk, &m(1_600 * MB)));
    assert!(!pswpout_counts(&disk, &m(1_680 * MB)));
    assert!(
        !pswpout_counts(&zram, &m(1_600 * MB)),
        "no disk, or not only"
    );
    assert!(!pswpout_counts(&zram, &m(0)));
    let large = MemInfo {
        total: 64 * GB,
        available: 12 * GB,
        ..MemInfo::default()
    };
    assert!(!pswpout_counts(&disk, &large), "81% in use, but 12 GB left");

    assert_eq!(on_disk(&disk, &m(0)), 700 * MB);
    let little = Swaps {
        disk_used: 100 * MB,
        ..disk
    };
    assert_eq!(on_disk(&little, &m(0)), 0, "read a moment apart");
}

/// SPEC-0031 §3.7.
#[test]
fn power_saver() {
    for saver in ["low-power\n", "cool\n", "quiet\n"] {
        assert!(is_low_power(saver), "{saver:?}");
    }
    for other in [
        "balanced\n",
        "balanced-performance\n",
        "performance\n",
        "custom\n",
        "",
    ] {
        assert!(!is_low_power(other), "{other:?}");
    }
}

/// AC-3.
#[test]
fn wayland() {
    for (session, display, want) in [
        (Some("wayland"), Some("wayland-0"), true),
        (Some("wayland"), None, true),
        (Some("Wayland"), Some(""), true),
        (None, Some("wayland-1"), true),
        (Some("tty"), Some("wayland-0"), true),
        (Some("x11"), None, false),
        (Some("x11"), Some(""), false),
        (Some(""), Some(""), false),
        (None, None, false),
    ] {
        assert_eq!(
            is_wayland(session, display),
            want,
            "{session:?} {display:?}"
        );
    }
}

#[test]
fn pid_of_a_window() {
    let long = |v: u64| v.to_ne_bytes().to_vec();
    assert_eq!(window_pid(32, &long(4_242)), Some(4_242));
    assert_eq!(window_pid(32, &[long(7), long(8)].concat()), Some(7));
    assert_eq!(window_pid(8, &long(4_242)), None);
    assert_eq!(window_pid(32, &long(0)), None);
    assert_eq!(window_pid(32, &long(u64::MAX)), None);
    assert_eq!(window_pid(32, &4_242u32.to_ne_bytes()), None);
    assert_eq!(window_pid(32, &[]), None);
}

#[test]
fn owner_of_a_process() {
    let status = "Name:\tfirefox\nUmask:\t0022\nPid:\t4242\nUid:\t1000\t1001\t1002\t1003\nGid:\t5\t5\t5\t5\n";
    assert_eq!(owner(status), Some(1000));
    assert_eq!(owner("Name:\tx\n"), None);
    assert_eq!(owner("Uid:\n"), None);
}
