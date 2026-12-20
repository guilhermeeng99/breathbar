//! SPEC-0022 AC-4: the plugin-backed `Source` against a local mock
//! `latest.json` server on 127.0.0.1 (no external network). Fixtures:
//! `scripts/make-updater-fixtures.sh`.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;

use serde_json::json;
use tauri::test::{MockRuntime, mock_builder, mock_context, noop_assets};

use super::super::machine::{Found, Source};
use super::*;

const TEST_PUB: &str = include_str!("../../tests/fixtures/updater/test.pub");
const PAYLOAD: &[u8] = include_bytes!("../../tests/fixtures/updater/payload.tar.gz");
const SIG_123: &str = include_str!("../../tests/fixtures/updater/payload-1.2.3.sig");
const SIG_UNVERSIONED: &str = include_str!("../../tests/fixtures/updater/payload-unversioned.sig");
const SIG_OTHER_KEY: &str = include_str!("../../tests/fixtures/updater/payload-otherkey.sig");
const ASSET: &str = "Breathbar_1.2.3_aarch64.app.tar.gz";

type Routes = HashMap<String, (u16, Vec<u8>)>;

fn respond(mut stream: TcpStream, routes: &Routes) {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 1024];
    while !buf.windows(4).any(|w| w == b"\r\n\r\n") {
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => return,
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
        }
    }
    let head = String::from_utf8_lossy(&buf);
    let path = head.split_whitespace().nth(1).unwrap_or("/").to_owned();
    let (status, body) = routes.get(&path).cloned().unwrap_or((404, b"no".to_vec()));
    let reason = match status {
        200 => "OK",
        204 => "No Content",
        _ => "Not Found",
    };
    let header = if status == 204 {
        format!("HTTP/1.1 204 {reason}\r\nConnection: close\r\n\r\n")
    } else {
        format!(
            "HTTP/1.1 {status} {reason}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        )
    };
    let _ = stream.write_all(header.as_bytes());
    if status != 204 {
        let _ = stream.write_all(&body);
    }
}

/// SPEC-0021 §3.7's shape: both platform keys, same asset.
fn manifest(version: &str, url: &str, sig: &str) -> Vec<u8> {
    let entry = json!({ "signature": sig.trim(), "url": url });
    json!({
        "version": version,
        "notes": "fixture",
        "pub_date": "2026-12-20T12:00:00Z",
        "platforms": { "darwin-aarch64-app": entry, "darwin-aarch64": entry },
    })
    .to_string()
    .into_bytes()
}

fn app() -> tauri::App<MockRuntime> {
    let mut ctx = mock_context(noop_assets());
    ctx.config_mut().plugins.0.insert(
        "updater".into(),
        json!({ "pubkey": TEST_PUB.trim(), "requireSignedVersion": true }),
    );
    mock_builder()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .build(ctx)
        .expect("mock app with the updater plugin")
}

#[test]
fn checks_and_downloads_against_a_local_server() {
    let mut routes = Routes::new();
    let mut tampered = PAYLOAD.to_vec();
    let last = tampered.len() - 1;
    tampered[last] ^= 0xff;
    // The asset name SPEC-0021 §3.7 gives the updater archive.
    routes.insert(format!("/{ASSET}"), (200, PAYLOAD.to_vec()));
    routes.insert("/tampered.tar.gz".into(), (200, tampered));
    routes.insert("/nocontent/latest.json".into(), (204, vec![]));
    let base = serve(routes);
    let app = app();
    let source = |path: &str| PluginSource {
        app: app.handle().clone(),
        endpoint: Url::parse(&format!("{base}{path}")).unwrap(),
        no_escalation: false,
    };
    let checked = |path: &str| source(path).check();

    // Newer version, valid versioned signature: Some, and the download verifies.
    let found = checked("/newer/latest.json")
        .expect("check")
        .expect("an update");
    assert_eq!(found.version, "1.2.3");
    assert_eq!(
        source("/newer/latest.json").download(&found).as_deref(),
        Ok(PAYLOAD)
    );
    // Equal and older versions, and 204: None.
    assert!(matches!(checked("/equal/latest.json"), Ok(None)));
    assert!(matches!(checked("/older/latest.json"), Ok(None)));
    assert!(matches!(checked("/nocontent/latest.json"), Ok(None)));
    // 404: NotFound.
    assert_eq!(
        checked("/missing/latest.json").err(),
        Some(SrcErr::NotFound)
    );
    // Signature failures surface on download (the plugin verifies there).
    for path in [
        "/tampered/latest.json",
        "/otherkey/latest.json",
        "/mismatch/latest.json",
        "/unversioned/latest.json",
    ] {
        let found: Found<_> = checked(path).expect(path).expect(path);
        assert_eq!(
            source(path).download(&found).err(),
            Some(SrcErr::Signature),
            "{path}"
        );
    }
    // No darwin-aarch64 entry: Target.
    assert_eq!(checked("/notarget/latest.json").err(), Some(SrcErr::Target));
}

/// Serves `routes` plus the manifests (which need the base URL) on an
/// ephemeral loopback port; returns the base URL.
fn serve(mut routes: Routes) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let ok = format!("{base}/{ASSET}");
    let bad = format!("{base}/tampered.tar.gz");
    let mut add = |name: &str, body: Vec<u8>| {
        routes.insert(format!("/{name}/latest.json"), (200, body));
    };
    add("newer", manifest("1.2.3", &ok, SIG_123));
    add("equal", manifest("0.1.0", &ok, SIG_123));
    add("older", manifest("0.0.9", &ok, SIG_123));
    add("tampered", manifest("1.2.3", &bad, SIG_123));
    add("otherkey", manifest("1.2.3", &ok, SIG_OTHER_KEY));
    add("mismatch", manifest("9.9.9", &ok, SIG_123));
    add("unversioned", manifest("1.2.3", &ok, SIG_UNVERSIONED));
    let entry = json!({ "signature": SIG_123.trim(), "url": ok });
    add(
        "notarget",
        json!({ "version": "1.2.3", "platforms": { "linux-x86_64": entry } })
            .to_string()
            .into_bytes(),
    );
    let routes = Arc::new(routes);
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let routes = routes.clone();
            std::thread::spawn(move || respond(stream, &routes));
        }
    });
    base
}
