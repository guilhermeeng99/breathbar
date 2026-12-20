//! SPEC-0011 AC-5: `resolve` with an injected render and a faked main thread.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use super::render::{DATA_URL_PREFIX, encode};
use super::*;

fn keys(list: &[&str]) -> Vec<String> {
    list.iter().map(|k| (*k).to_owned()).collect()
}

/// "app.a"/"app.slow"/"app.broken" have bundles, "exe:x" has none, others are unknown.
fn lookup(key: &str) -> Lookup {
    match key {
        "exe:x" => Lookup::NoBundle,
        k if k.starts_with("app.") => {
            Lookup::Bundle(PathBuf::from(format!("/Applications/{k}.app")))
        }
        _ => Lookup::Unknown,
    }
}

/// The "main thread": a new thread per job.
fn spawn(job: Job) -> Result<(), String> {
    std::thread::spawn(job);
    Ok(())
}

/// Counts renders; "broken" fails, "slow" sleeps 300 ms.
fn render(count: Arc<AtomicUsize>) -> Render {
    Arc::new(move |path: &Path| {
        count.fetch_add(1, Ordering::SeqCst);
        let name = path.to_string_lossy();
        if name.contains("broken") {
            return None;
        }
        if name.contains("slow") {
            std::thread::sleep(Duration::from_millis(300));
        }
        Some(format!("{DATA_URL_PREFIX}{name}"))
    })
}

const LONG: Duration = Duration::from_secs(5);

#[test]
fn more_than_sixteen_keys_is_an_error() {
    let many: Vec<String> = (0..17).map(|i| format!("app.{i}")).collect();
    let count = Arc::new(AtomicUsize::new(0));
    let got = resolve(
        &many,
        &IconCache::default(),
        lookup,
        spawn,
        render(count.clone()),
        LONG,
    );
    assert_eq!(got.err().as_deref(), Some("too many keys"));
    assert_eq!(count.load(Ordering::SeqCst), 0);
    assert!(
        resolve(
            &many[..16],
            &IconCache::default(),
            lookup,
            spawn,
            render(count),
            LONG
        )
        .is_ok()
    );
}

#[test]
fn unknown_absent_no_bundle_none_render_failure_cached() {
    let cache = IconCache::default();
    let count = Arc::new(AtomicUsize::new(0));
    let got = resolve(
        &keys(&["nope", "exe:x", "app.broken", "app.a"]),
        &cache,
        lookup,
        spawn,
        render(count.clone()),
        LONG,
    )
    .unwrap();
    assert!(!got.icons.contains_key("nope"));
    assert_eq!(cache.get("nope"), None, "unknown is not cached");
    assert_eq!(got.icons["exe:x"], None);
    assert_eq!(got.icons["app.broken"], None);
    assert_eq!(cache.get("app.broken"), Some(None), "failure cached");
    assert!(
        got.icons["app.a"]
            .as_deref()
            .unwrap()
            .starts_with(DATA_URL_PREFIX)
    );
    assert_eq!(got.rendered, 2);
    assert_eq!(count.load(Ordering::SeqCst), 2);

    // Second call: all hits, nothing rendered.
    let again = resolve(
        &keys(&["app.broken", "app.a", "exe:x"]),
        &cache,
        lookup,
        spawn,
        render(count.clone()),
        LONG,
    )
    .unwrap();
    assert_eq!(again.rendered, 0);
    assert_eq!(count.load(Ordering::SeqCst), 2);
    assert_eq!(again.icons, {
        let mut m = got.icons.clone();
        m.remove("nope");
        m
    });
}

#[test]
fn a_late_render_is_absent_then_a_cache_hit() {
    let cache = IconCache::default();
    let count = Arc::new(AtomicUsize::new(0));
    let got = resolve(
        &keys(&["app.slow", "app.a"]),
        &cache,
        lookup,
        spawn,
        render(count.clone()),
        Duration::from_millis(100),
    )
    .unwrap();
    assert!(!got.icons.contains_key("app.slow"));
    assert!(got.icons.contains_key("app.a"));
    std::thread::sleep(Duration::from_millis(500));
    let again = resolve(
        &keys(&["app.slow"]),
        &cache,
        lookup,
        spawn,
        render(count.clone()),
        Duration::from_millis(100),
    )
    .unwrap();
    assert!(again.icons["app.slow"].is_some());
    assert_eq!(again.rendered, 0, "cache hit");
    assert_eq!(count.load(Ordering::SeqCst), 2);
}

#[test]
fn the_129th_insert_clears_the_cache() {
    let cache = IconCache::default();
    for i in 0..CACHE_CAP {
        cache.insert(format!("k{i}"), None);
    }
    assert_eq!(cache.len(), CACHE_CAP);
    cache.insert("k0".into(), Some(Arc::from("x")));
    assert_eq!(cache.len(), CACHE_CAP, "a replace does not clear");
    cache.insert("new".into(), None);
    assert_eq!(cache.len(), 1);
    assert_eq!(cache.get("new"), Some(None));
}

#[test]
fn a_failed_dispatch_leaves_the_key_absent() {
    let got = resolve(
        &keys(&["app.a"]),
        &IconCache::default(),
        lookup,
        |_job| Err("no main thread".to_owned()),
        render(Arc::new(AtomicUsize::new(0))),
        LONG,
    )
    .unwrap();
    assert!(got.icons.is_empty());
}

#[test]
fn the_data_url_prefix() {
    assert_eq!(DATA_URL_PREFIX, "data:image/png;base64,");
    assert_eq!(encode(b"\x89PNG"), "data:image/png;base64,iVBORw==");
}
