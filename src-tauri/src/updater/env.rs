//! Whether this run can update (SPEC-0022 §3.3). `decide` is pure; `prepare`
//! reads the executable path, the config and (debug only) two variables, and
//! writes the chosen pubkey and endpoint into the context before the plugin
//! deserializes its config.

use std::path::Path;

use serde_json::{Value, json};
use tauri::{Context, Runtime, Url};

use super::status::Why;

/// The committed endpoint (§3.2; AC-1 checks `tauri.conf.json` has exactly it).
pub const ENDPOINT: &str =
    "https://github.com/guilhermeeng99/breathbar/releases/latest/download/latest.json";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Availability {
    Enabled { endpoint: Url, pubkey: String },
    Unavailable(Why),
}

/// `exe` is `<x>.app/Contents/MacOS/<bin>`.
fn in_bundle(exe: &Path) -> bool {
    fn name(p: Option<&Path>) -> Option<&str> {
        p.and_then(Path::file_name).and_then(|n| n.to_str())
    }
    let macos = exe.parent();
    let contents = macos.and_then(Path::parent);
    let app = contents.and_then(Path::parent);
    name(macos) == Some("MacOS")
        && name(contents) == Some("Contents")
        && name(app).is_some_and(|n| n.ends_with(".app"))
}

/// §3.3's rules, in order: not bundled, translocated, debug without the
/// endpoint variable, then the key. Release builds pass `debug = false` and
/// the variables are ignored.
pub fn decide(
    exe: &Path,
    debug: bool,
    config_pubkey: Option<&str>,
    env_endpoint: Option<&str>,
    env_pubkey: Option<&str>,
) -> Availability {
    if !in_bundle(exe) {
        return Availability::Unavailable(Why::NotBundled);
    }
    if exe.to_string_lossy().contains("/AppTranslocation/") {
        return Availability::Unavailable(Why::Translocated);
    }
    fn non_empty(s: Option<&str>) -> Option<&str> {
        s.map(str::trim).filter(|s| !s.is_empty())
    }
    let (endpoint, pubkey) = if debug {
        let Some(raw) = non_empty(env_endpoint) else {
            return Availability::Unavailable(Why::DevBuild);
        };
        let Ok(url) = Url::parse(raw) else {
            eprintln!("updater: BREATHBAR_UPDATER_ENDPOINT is not a URL");
            return Availability::Unavailable(Why::DevBuild);
        };
        (url, non_empty(env_pubkey).or(non_empty(config_pubkey)))
    } else {
        let url = Url::parse(ENDPOINT).expect("the committed endpoint is a URL");
        (url, non_empty(config_pubkey))
    };
    match pubkey {
        Some(pubkey) => Availability::Enabled {
            endpoint,
            pubkey: pubkey.to_owned(),
        },
        None => Availability::Unavailable(Why::NoKey),
    }
}

/// `plugins.updater.pubkey` of a config, if it is a string.
pub fn config_pubkey<R: Runtime>(ctx: &Context<R>) -> Option<String> {
    ctx.config()
        .plugins
        .0
        .get("updater")
        .and_then(|u| u.get("pubkey"))
        .and_then(Value::as_str)
        .map(str::to_owned)
}

/// [`decide`] on the given inputs; on `Enabled`, writes the pubkey and the
/// endpoint into `plugins.updater` so the plugin (registered by the caller
/// only then, §3.1-9) deserializes them. `Unavailable` leaves `ctx` alone.
pub fn prepare_with<R: Runtime>(
    ctx: &mut Context<R>,
    exe: &Path,
    debug: bool,
    env_endpoint: Option<&str>,
    env_pubkey: Option<&str>,
) -> Availability {
    let from_config = config_pubkey(ctx);
    let availability = decide(exe, debug, from_config.as_deref(), env_endpoint, env_pubkey);
    if let Availability::Enabled { endpoint, pubkey } = &availability {
        let plugins = &mut ctx.config_mut().plugins.0;
        let updater = plugins
            .entry("updater".to_owned())
            .or_insert_with(|| json!({}));
        if !updater.is_object() {
            *updater = json!({});
        }
        updater["pubkey"] = json!(pubkey);
        updater["endpoints"] = json!([endpoint.as_str()]);
    }
    availability
}

/// `prepare_with` for this process. The two variables are read only in
/// debug builds (`cfg!(debug_assertions)`).
pub fn prepare<R: Runtime>(ctx: &mut Context<R>) -> Availability {
    let exe = std::env::current_exe().unwrap_or_default();
    let debug = cfg!(debug_assertions);
    let var = |name: &str| {
        if debug {
            std::env::var(name).ok()
        } else {
            None
        }
    };
    let (endpoint, pubkey) = (
        var("BREATHBAR_UPDATER_ENDPOINT"),
        var("BREATHBAR_UPDATER_PUBKEY"),
    );
    // Runs before the log plugin exists: `updater::start` logs the result.
    prepare_with(ctx, &exe, debug, endpoint.as_deref(), pubkey.as_deref())
}

#[cfg(test)]
#[path = "env_tests.rs"]
mod tests;
