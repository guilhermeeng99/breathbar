//! PURE: the transient causes of Linux (SPEC-0031 §3.9), with the three tables of
//! `causes`. The kernel cuts a process name at 15 bytes, so a longer one is
//! listed in both forms. `snapd` always runs, says nothing and is left out.

use super::CauseId;
use super::causes::Entry;

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub const DICTIONARY: &[Entry] = &[
    Entry {
        id: CauseId::SystemUpdate,
        measured: &[],
        presence: &[
            "packagekitd",
            "dnf5daemon-server",
            "dnf5daemon-serv",
            "flatpak-system-helper",
            "flatpak-system-",
            "apt",
            "apt-get",
            "dpkg",
            "unattended-upgr",
            "dnf",
            "dnf5",
            "rpm-ostree",
            "pacman",
            "zypper",
        ],
    },
    Entry {
        id: CauseId::SearchIndex,
        measured: &[
            "localsearch-3",
            "tracker-miner-fs-3",
            "tracker-miner-f",
            "baloo_file",
            "localsearch-extractor-3",
            "localsearch-ext",
            "tracker-extract-3",
            "tracker-extract",
            "baloo_file_extractor",
            "baloo_file_extr",
        ],
        presence: &[
            "localsearch-extractor-3",
            "localsearch-ext",
            "tracker-extract-3",
            "tracker-extract",
            "baloo_file_extractor",
            "baloo_file_extr",
        ],
    },
    Entry {
        id: CauseId::Maintenance,
        measured: &[],
        presence: &[
            "updatedb.plocate",
            "updatedb.plocat",
            "updatedb.mlocate",
            "updatedb.mlocat",
            "mandb",
            "fstrim",
            "dkms",
        ],
    },
    Entry {
        id: CauseId::Backup,
        measured: &["restic", "borg", "duplicity"],
        presence: &["timeshift"],
    },
];

/// The process names of the system row that `ProcessSnapshot.present_system` keeps.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub const PRESENCE_NAMES: &[&str] = &[
    "packagekitd",
    "dnf5daemon-server",
    "dnf5daemon-serv",
    "flatpak-system-helper",
    "flatpak-system-",
    "apt",
    "apt-get",
    "dpkg",
    "unattended-upgr",
    "dnf",
    "dnf5",
    "rpm-ostree",
    "pacman",
    "zypper",
    "localsearch-extractor-3",
    "localsearch-ext",
    "tracker-extract-3",
    "tracker-extract",
    "baloo_file_extractor",
    "baloo_file_extr",
    "updatedb.plocate",
    "updatedb.plocat",
    "updatedb.mlocate",
    "updatedb.mlocat",
    "mandb",
    "fstrim",
    "dkms",
    "timeshift",
];

/// The order when several "seen" causes qualify.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub const PRESENCE_ORDER: [CauseId; 4] = [
    CauseId::SystemUpdate,
    CauseId::SearchIndex,
    CauseId::Maintenance,
    CauseId::Backup,
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::health::tests::check_tables;

    /// What `/proc/<pid>/stat` keeps of a name (`TASK_COMM_LEN` less its NUL).
    const COMM_LEN: usize = 15;

    /// AC-9.
    #[test]
    fn tables_are_consistent() {
        check_tables(DICTIONARY, PRESENCE_NAMES, &PRESENCE_ORDER);
        for e in DICTIONARY {
            for list in [e.measured, e.presence] {
                for name in list.iter().filter(|n| n.len() > COMM_LEN) {
                    let short = &name[..COMM_LEN];
                    assert!(list.contains(&short), "{name} without {short}");
                }
            }
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_row_or_a_new_process_gives_its_cause() {
        use crate::health::causes::{measured_cause, presence_cause};
        use std::collections::HashSet;
        for key in [
            "exe:/usr/libexec/localsearch-3",
            "own:exe:/usr/libexec/tracker-miner-fs-3",
            "name:tracker-miner-f",
            "name:baloo_file_extr",
        ] {
            assert_eq!(measured_cause(key), Some(CauseId::SearchIndex), "{key}");
        }
        assert_eq!(measured_cause("exe:/usr/bin/borgx"), None);
        let seen = [(8, "fstrim".to_owned()), (9, "dpkg".to_owned())];
        let none = HashSet::new();
        assert_eq!(presence_cause(&seen, &none), Some(CauseId::SystemUpdate));
        assert_eq!(
            presence_cause(&seen, &HashSet::from([9])),
            Some(CauseId::Maintenance)
        );
        assert_eq!(presence_cause(&seen, &HashSet::from([8, 9])), None);
    }
}
