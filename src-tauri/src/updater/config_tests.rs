//! SPEC-0022 AC-1: the committed updater config (§3.2) and the pubkey
//! decoder SPEC-0021's release gate shares.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::Value;

use super::env::ENDPOINT;

/// The key number of the owner's key (AC-1, AC-14), in the box's byte order.
/// minisign prints it reversed: `99FFF3C4B8AFBF6C` (owner run of 2026-12-20).
const EXPECTED_KEYNUM: Option<[u8; 8]> = Some([0x6c, 0xbf, 0xaf, 0xb8, 0xc4, 0xf3, 0xff, 0x99]);

const CONF: &str = include_str!("../../tauri.conf.json");
const TEST_PUB: &str = include_str!("../../tests/fixtures/updater/test.pub");

/// A `plugins.updater.pubkey` value: base64 of a minisign public key box
/// (`untrusted comment:` line, then base64 of `Ed` + 8-byte key number +
/// 32-byte key), used as is. Returns the key number.
pub fn decode_pubkey(value: &str) -> Result<[u8; 8], String> {
    if value.trim().is_empty() {
        return Err("empty".into());
    }
    let outer = STANDARD
        .decode(value)
        .map_err(|e| format!("outer base64: {e}"))?;
    let text = String::from_utf8(outer).map_err(|_| "not UTF-8".to_owned())?;
    let mut lines = text.lines();
    let comment = lines.next().unwrap_or_default();
    if !comment.starts_with("untrusted comment:") {
        return Err("no untrusted comment line".into());
    }
    let key = lines.next().ok_or("no key line")?;
    let bytes = STANDARD
        .decode(key.trim())
        .map_err(|e| format!("key base64: {e}"))?;
    if bytes.len() != 42 || &bytes[..2] != b"Ed" {
        return Err(format!("not an Ed25519 key box ({} bytes)", bytes.len()));
    }
    let mut keynum = [0; 8];
    keynum.copy_from_slice(&bytes[2..10]);
    Ok(keynum)
}

fn updater() -> Value {
    let conf: Value = serde_json::from_str(CONF).unwrap();
    conf["plugins"]["updater"].clone()
}

#[test]
fn endpoint_and_signed_version_and_no_updater_artifacts() {
    let u = updater();
    assert_eq!(u["endpoints"], serde_json::json!([ENDPOINT]));
    assert_eq!(u["requireSignedVersion"], Value::Bool(true));
    let conf: Value = serde_json::from_str(CONF).unwrap();
    assert!(conf["bundle"].get("createUpdaterArtifacts").is_none());
    let allowed = ["endpoints", "requireSignedVersion", "pubkey"];
    for key in u.as_object().unwrap().keys() {
        assert!(
            allowed.contains(&key.as_str()),
            "unexpected plugins.updater.{key}"
        );
    }
}

#[test]
fn pubkey_is_absent_or_decodes() {
    match updater().get("pubkey") {
        None => assert_eq!(EXPECTED_KEYNUM, None, "pinned key number but no pubkey"),
        Some(v) => {
            let s = v.as_str().expect("pubkey is a string");
            let keynum = decode_pubkey(s).unwrap_or_else(|e| panic!("pubkey: {e}"));
            assert_eq!(Some(keynum), EXPECTED_KEYNUM, "pin the key number (AC-1)");
        }
    }
}

#[test]
fn the_decoder_accepts_the_fixture_and_rejects_the_rest() {
    assert!(decode_pubkey(TEST_PUB.trim()).is_ok());
    // A second encoding (base64 of the already-encoded value) fails.
    let twice = STANDARD.encode(TEST_PUB.trim());
    assert!(decode_pubkey(&twice).is_err());
    // The decoded box itself (not base64) fails.
    let inner = String::from_utf8(STANDARD.decode(TEST_PUB.trim()).unwrap()).unwrap();
    assert!(decode_pubkey(&inner).is_err());
    for bad in ["", "  ", "not base64!", "dW50cnVzdGVkIGNvbW1lbnQ6IHgKYWJj"] {
        assert!(decode_pubkey(bad).is_err(), "{bad:?}");
    }
}

/// AC-8: the request is made by Rust, so the WebView CSP names no remote origin.
#[test]
fn csp_has_no_remote_origin() {
    let conf: Value = serde_json::from_str(CONF).unwrap();
    let csp = conf["app"]["security"]["csp"]
        .as_object()
        .expect("csp object");
    assert_eq!(csp["connect-src"], "ipc: http://ipc.localhost");
    for (directive, value) in csp {
        for source in value.as_str().unwrap().split_whitespace() {
            let remote = source.starts_with("http") && source != "http://ipc.localhost";
            assert!(!remote, "{directive}: {source}");
            assert!(!source.contains("github"), "{directive}: {source}");
        }
    }
}

/// The two files Tauri merges over the base one, only on their own system.
const SYSTEMS: [(&str, &str); 2] = [
    ("windows", include_str!("../../tauri.windows.conf.json")),
    ("linux", include_str!("../../tauri.linux.conf.json")),
];

/// SPEC-0030 AC-6, SPEC-0033 AC-9: a merge replaces arrays whole, so both files
/// repeat `app.windows`. Only the listed fields may differ from the base.
#[test]
fn repeated_window_differs_only_where_listed() {
    let base: Value = serde_json::from_str(CONF).unwrap();
    for (os, text) in SYSTEMS {
        let conf: Value = serde_json::from_str(text).unwrap();
        let mut expected = base["app"]["windows"].clone();
        let window = expected[0].as_object_mut().unwrap();
        window.insert("alwaysOnTop".into(), true.into());
        if os == "windows" {
            window.insert("scrollBarStyle".into(), "fluentOverlay".into());
            window.insert("browserAcceleratorKeys".into(), false.into());
        } else {
            window.insert("height".into(), 144.into());
        }
        assert_eq!(conf["app"]["windows"], expected, "{os}");
        assert_eq!(conf["app"].as_object().unwrap().len(), 1, "{os}: app");
    }
}

/// SPEC-0035 AC-7: the packages of each system, and nothing about the updater,
/// the identifier or the version, which all systems share.
#[test]
fn bundle_per_system() {
    for (os, text) in SYSTEMS {
        let conf: Value = serde_json::from_str(text).unwrap();
        let mut keys: Vec<_> = conf.as_object().unwrap().keys().collect();
        keys.sort();
        assert_eq!(keys, ["$schema", "app", "bundle"], "{os}");
        let bundle = &conf["bundle"];
        for key in ["publisher", "copyright", "homepage", "shortDescription"] {
            assert!(bundle[key].is_string(), "{os}: {key}");
        }
        assert!(bundle.get("createUpdaterArtifacts").is_none(), "{os}");
        let targets = if os == "windows" {
            assert_eq!(bundle["windows"]["nsis"]["installMode"], "currentUser");
            serde_json::json!(["nsis"])
        } else {
            serde_json::json!(["appimage", "deb"])
        };
        assert_eq!(bundle["targets"], targets, "{os}");
    }
}
