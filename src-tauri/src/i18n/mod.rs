//! Shared i18n (SPEC-0006 §3.1–§3.3, NFR-6): the same `locales/*.json` the
//! panel imports, the same locale rule as `pickLocale` in `src/lib/i18n.ts`,
//! and `{name}` placeholders.

pub mod format;
#[cfg(any(test, target_os = "linux"))]
mod languages_linux;
#[cfg(target_os = "windows")]
mod languages_windows;
pub mod names;

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::{LazyLock, Mutex, RwLock};

use serde::Serialize;
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)]
pub enum Locale {
    #[serde(rename = "pt-BR")]
    PtBr,
    #[serde(rename = "en")]
    En,
}

/// Managed state: the effective locale (SPEC-0013 §3.4), set in `setup` from
/// the language setting and changed by `set_settings`.
pub struct I18n {
    current: RwLock<Locale>,
}

impl I18n {
    pub fn new(locale: Locale) -> Self {
        I18n {
            current: RwLock::new(locale),
        }
    }

    /// Read by the notifications when they are built (SPEC-0015 §3.6).
    pub fn current(&self) -> Locale {
        *self.current.read().unwrap_or_else(|p| p.into_inner())
    }

    pub fn set_current(&self, locale: Locale) {
        *self.current.write().unwrap_or_else(|p| p.into_inner()) = locale;
    }
}

/// Only the first preferred language counts: Portuguese of any region → pt-BR,
/// anything else → English. Same rule and cases as `pickLocale` (TS).
pub fn pick_locale(languages: &[impl AsRef<str>]) -> Locale {
    let first = languages
        .first()
        .map(|l| l.as_ref().to_ascii_lowercase())
        .unwrap_or_default();
    if first == "pt" || first.starts_with("pt-") {
        Locale::PtBr
    } else {
        Locale::En
    }
}

#[cfg(target_os = "windows")]
pub use languages_windows::system_languages;

/// The locale variables of the session, most preferred first.
#[cfg(target_os = "linux")]
pub fn system_languages() -> Vec<String> {
    languages_linux::languages_from_env(|name| std::env::var(name).ok())
}

/// `NSLocale.preferredLanguages`, most preferred first. Follows the
/// per-process `-AppleLanguages` argument.
#[cfg(target_os = "macos")]
pub fn system_languages() -> Vec<String> {
    objc2_foundation::NSLocale::preferredLanguages()
        .iter()
        .map(|l| l.to_string())
        .collect()
}

/// The system locale, read once at launch (§3.2): the system list, or in debug
/// builds `BREATHBAR_LOCALE=pt-BR|en`. The language setting may override it
/// (SPEC-0013 `effective_locale`).
pub fn launch_locale() -> Locale {
    let languages = system_languages();
    log::debug!("i18n: preferred languages {languages:?}");
    let locale = forced_locale().unwrap_or_else(|| pick_locale(&languages));
    log::info!("i18n: system locale {locale:?}");
    locale
}

#[cfg(debug_assertions)]
fn forced_locale() -> Option<Locale> {
    let value = std::env::var("BREATHBAR_LOCALE").ok()?;
    let locale = match value.as_str() {
        "pt-BR" => Locale::PtBr,
        "en" => Locale::En,
        other => {
            log::warn!("i18n: BREATHBAR_LOCALE={other:?} ignored (expected pt-BR or en)");
            return None;
        }
    };
    log::info!("i18n: locale forced by BREATHBAR_LOCALE");
    Some(locale)
}

#[cfg(not(debug_assertions))]
fn forced_locale() -> Option<Locale> {
    None
}

#[derive(Debug)]
pub enum CatalogError {
    Json(serde_json::Error),
    /// A leaf that is not a string (dotted key).
    NotAString(String),
    /// The top level is not an object.
    NotAnObject,
}

impl fmt::Display for CatalogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Json(e) => write!(f, "invalid JSON: {e}"),
            Self::NotAString(key) => write!(f, "key {key} is not a string"),
            Self::NotAnObject => f.write_str("the catalog is not a JSON object"),
        }
    }
}

impl std::error::Error for CatalogError {}

pub struct Catalog {
    pt_br: HashMap<String, String>,
    en: HashMap<String, String>,
    /// (locale, key) pairs already logged as missing: one error per run.
    missing: Mutex<HashSet<(Locale, String)>>,
}

/// The top-level object with this system's own texts (SPEC-0030 §3.5). macOS has
/// none: the base texts are its texts.
pub const OS_TEXTS: Option<&str> = if cfg!(target_os = "windows") {
    Some("windows")
} else if cfg!(target_os = "linux") {
    Some("linux")
} else {
    None
};

static EMBEDDED: LazyLock<Catalog> = LazyLock::new(|| {
    Catalog::from_json(
        include_str!("../../../locales/pt-BR.json"),
        include_str!("../../../locales/en.json"),
    )
    .expect("embedded locale catalogs are valid (checked by cargo test)")
});

impl Catalog {
    /// The catalogs compiled into the binary, parsed once.
    pub fn embedded() -> &'static Catalog {
        &EMBEDDED
    }

    pub fn from_json(pt_br: &str, en: &str) -> Result<Catalog, CatalogError> {
        Ok(Catalog {
            pt_br: parse(pt_br)?,
            en: parse(en)?,
            missing: Mutex::new(HashSet::new()),
        })
    }

    /// The text for `key`, with `vars` interpolated. A missing key (or one that
    /// points at a group) returns the key itself and logs an error once.
    pub fn t(&self, locale: Locale, key: &str, vars: &[(&str, &str)]) -> String {
        match self.text(OS_TEXTS, locale, key) {
            Some(text) => interpolate(text, vars),
            None => {
                if self.note_missing(locale, key) {
                    log::error!("i18n: missing key {key} in {locale:?}");
                }
                key.to_owned()
            }
        }
    }

    /// The text of `key` on the system `os`: its own, else the base one.
    pub fn text(&self, os: Option<&str>, locale: Locale, key: &str) -> Option<&String> {
        let map = match locale {
            Locale::PtBr => &self.pt_br,
            Locale::En => &self.en,
        };
        os.and_then(|os| map.get(&format!("{os}.{key}")))
            .or_else(|| map.get(key))
    }

    /// True the first time a (locale, key) pair is reported.
    fn note_missing(&self, locale: Locale, key: &str) -> bool {
        self.missing
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .insert((locale, key.to_owned()))
    }

    /// How many distinct missing keys were logged (test seam for AC-3).
    #[cfg(test)]
    pub fn missing_logged(&self) -> usize {
        self.missing.lock().unwrap().len()
    }
}

fn parse(json: &str) -> Result<HashMap<String, String>, CatalogError> {
    let value: Value = serde_json::from_str(json).map_err(CatalogError::Json)?;
    let Value::Object(_) = value else {
        return Err(CatalogError::NotAnObject);
    };
    let mut out = HashMap::new();
    flatten(&value, "", &mut out)?;
    Ok(out)
}

/// Dotted keys, like `flatten` in `src/lib/locale-parity.ts`.
fn flatten(
    value: &Value,
    prefix: &str,
    out: &mut HashMap<String, String>,
) -> Result<(), CatalogError> {
    match value {
        Value::Object(map) => {
            for (k, v) in map {
                let key = if prefix.is_empty() {
                    k.clone()
                } else {
                    format!("{prefix}.{k}")
                };
                flatten(v, &key, out)?;
            }
            Ok(())
        }
        Value::String(s) => {
            out.insert(prefix.to_owned(), s.clone());
            Ok(())
        }
        _ => Err(CatalogError::NotAString(prefix.to_owned())),
    }
}

/// Replaces `{name}` (`name` in `[A-Za-z0-9_]+`) with its value from `vars`.
/// Unknown placeholders are left as they are, like the TS `interpolate`.
pub fn interpolate(text: &str, vars: &[(&str, &str)]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let name_len = after
            .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .unwrap_or(after.len());
        let name = &after[..name_len];
        if name_len > 0 && after[name_len..].starts_with('}') {
            match vars.iter().find(|(k, _)| *k == name) {
                Some((_, v)) => out.push_str(v),
                None => {
                    out.push('{');
                    out.push_str(name);
                    out.push('}');
                }
            }
            rest = &after[name_len + 1..];
        } else {
            out.push('{');
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests;
