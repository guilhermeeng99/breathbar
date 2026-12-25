//! PURE: the transient causes of Windows (SPEC-0031 §3.9), with the three tables of
//! `causes`. Names are in lower case, as `processes` gives them. Services that
//! always run (`searchindexer.exe`, `msmpeng.exe`) say nothing and are left out.

use super::CauseId;
use super::causes::Entry;

#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub const DICTIONARY: &[Entry] = &[
    Entry {
        id: CauseId::SystemUpdate,
        measured: &[],
        presence: &[
            "tiworker.exe",
            "trustedinstaller.exe",
            "mousocoreworker.exe",
            "setuphost.exe",
        ],
    },
    Entry {
        id: CauseId::Antivirus,
        measured: &[],
        presence: &["mpcmdrun.exe"],
    },
    Entry {
        id: CauseId::SearchIndex,
        measured: &[],
        presence: &["searchprotocolhost.exe", "searchfilterhost.exe"],
    },
    Entry {
        id: CauseId::Maintenance,
        measured: &[],
        presence: &["mscorsvw.exe", "compattelrunner.exe", "defrag.exe"],
    },
    Entry {
        id: CauseId::CloudSync,
        measured: &["onedrive.exe"],
        presence: &[],
    },
    Entry {
        id: CauseId::Backup,
        measured: &[],
        presence: &["wbengine.exe"],
    },
];

/// The process names of the system row that `ProcessSnapshot.present_system` keeps.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub const PRESENCE_NAMES: &[&str] = &[
    "tiworker.exe",
    "trustedinstaller.exe",
    "mousocoreworker.exe",
    "setuphost.exe",
    "mpcmdrun.exe",
    "searchprotocolhost.exe",
    "searchfilterhost.exe",
    "mscorsvw.exe",
    "compattelrunner.exe",
    "defrag.exe",
    "wbengine.exe",
];

/// The order when several "seen" causes qualify.
#[cfg_attr(not(target_os = "windows"), allow(dead_code))]
pub const PRESENCE_ORDER: [CauseId; 5] = [
    CauseId::SystemUpdate,
    CauseId::Antivirus,
    CauseId::SearchIndex,
    CauseId::Maintenance,
    CauseId::Backup,
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::health::tests::check_tables;

    /// AC-9.
    #[test]
    fn tables_are_consistent() {
        check_tables(DICTIONARY, PRESENCE_NAMES, &PRESENCE_ORDER);
        for name in DICTIONARY
            .iter()
            .flat_map(|e| [e.measured, e.presence].concat())
        {
            assert_eq!(name, name.to_lowercase(), "keys are in lower case");
            assert!(name.ends_with(".exe"), "{name}");
        }
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn a_row_or_a_new_process_gives_its_cause() {
        use crate::health::causes::{measured_cause, presence_cause};
        use std::collections::HashSet;
        let key = r"exe:c:\users\someone\appdata\local\microsoft\onedrive\onedrive.exe";
        assert_eq!(measured_cause(key), Some(CauseId::CloudSync));
        assert_eq!(
            measured_cause("name:onedrive.exe"),
            Some(CauseId::CloudSync)
        );
        assert_eq!(measured_cause(r"exe:c:\onedrive.exe\other.exe"), None);
        let seen = [(8, "defrag.exe".to_owned()), (9, "tiworker.exe".to_owned())];
        let none = HashSet::new();
        assert_eq!(presence_cause(&seen, &none), Some(CauseId::SystemUpdate));
        assert_eq!(
            presence_cause(&seen, &HashSet::from([9])),
            Some(CauseId::Maintenance)
        );
        assert_eq!(presence_cause(&seen, &HashSet::from([8, 9])), None);
    }
}
