//! The culprit display-name rule, shared by the tray tooltip (SPEC-0006) and
//! the notifications (SPEC-0015 §3.5). PURE.

use super::{Catalog, Locale};
use crate::health::causes::{Cause, measured_cause};
use crate::health::{CauseId, Certainty, Culprit, CulpritKey};

/// App names are cut to this many characters plus `…`.
pub const APP_NAME_MAX: usize = 32;

/// App names longer than `APP_NAME_MAX` keep `APP_NAME_MAX` characters plus `…`.
pub fn fit_name(name: &str) -> String {
    if name.chars().count() <= APP_NAME_MAX {
        return name.to_owned();
    }
    let mut out: String = name.chars().take(APP_NAME_MAX).collect();
    out.push('…');
    out
}

/// The display name of a culprit: the cause label, `app.system` for System,
/// else the app name cut to `APP_NAME_MAX`.
pub fn display_name(c: &Culprit, locale: Locale, catalog: &Catalog) -> String {
    if let Some(cause) = c.cause {
        return cause_label(cause, locale, catalog);
    }
    match c.key {
        CulpritKey::System => catalog.t(locale, "app.system", &[]),
        CulpritKey::App(_) => fit_name(&c.name),
    }
}

/// `display_name` for an app known only by its row key and name.
pub fn app_display_name(key: &str, name: &str, locale: Locale, catalog: &Catalog) -> String {
    match measured_cause(key) {
        Some(id) => {
            let certainty = Certainty::Measured;
            cause_label(Cause { id, certainty }, locale, catalog)
        }
        None => fit_name(name),
    }
}

fn cause_label(cause: Cause, locale: Locale, catalog: &Catalog) -> String {
    let t = |key: &str, vars: &[(&str, &str)]| catalog.t(locale, key, vars);
    let label = t(cause_key(cause.id), &[]);
    let label = match cause.certainty {
        Certainty::Measured => label,
        Certainty::Probable => t("cause.probable", &[("label", &label)]),
    };
    t("cause.temporary", &[("label", &label)])
}

fn cause_key(id: CauseId) -> &'static str {
    match id {
        CauseId::Spotlight => "cause.spotlight",
        CauseId::Photos => "cause.photos",
        CauseId::ICloud => "cause.icloud",
        CauseId::TimeMachine => "cause.timeMachine",
        CauseId::MacosUpdate => "cause.macosUpdate",
        CauseId::SearchIndex => "cause.searchIndex",
        CauseId::Antivirus => "cause.antivirus",
        CauseId::SystemUpdate => "cause.systemUpdate",
        CauseId::Maintenance => "cause.maintenance",
        CauseId::CloudSync => "cause.cloudSync",
        CauseId::Backup => "cause.backup",
    }
}
