//! App icons for the panel (SPEC-0011 §3.4): lazy, per key, rendered on the
//! main thread, cached here and in the WebView. Keys are resolved against
//! Rust's own process snapshot; a path never comes from JS.

#[cfg(any(test, target_os = "linux"))]
mod desktop_icon;
#[cfg(not(target_os = "macos"))]
mod png_url;
#[cfg_attr(target_os = "windows", path = "render_windows.rs")]
#[cfg_attr(target_os = "linux", path = "render_linux.rs")]
mod render;
#[cfg(any(test, target_os = "windows"))]
mod rgba;

#[cfg(all(test, target_os = "macos"))]
mod live;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use tauri::{AppHandle, State};

#[cfg(target_os = "windows")]
use self::render::dispatch;
use crate::state::{self, SharedAppState};

/// The panel asks for ≤ 10 keys (five per dimension).
pub const MAX_KEYS: usize = 16;
/// Inserting one more entry clears the map first (simple, rare).
pub const CACHE_CAP: usize = 128;
/// One overall deadline per call; late jobs still cache their result.
pub const DEADLINE: Duration = Duration::from_secs(2);

/// key → `Some(data URL)` or `None` (final: no icon). Managed state; the
/// main-thread jobs hold clones.
#[derive(Clone, Default)]
pub struct IconCache(Arc<Mutex<HashMap<String, Option<Arc<str>>>>>);

impl IconCache {
    fn lock(&self) -> MutexGuard<'_, HashMap<String, Option<Arc<str>>>> {
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn get(&self, key: &str) -> Option<Option<Arc<str>>> {
        self.lock().get(key).cloned()
    }

    pub fn insert(&self, key: String, value: Option<Arc<str>>) {
        let mut map = self.lock();
        if map.len() >= CACHE_CAP && !map.contains_key(&key) {
            map.clear();
        }
        map.insert(key, value);
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.lock().len()
    }
}

/// What the latest snapshot knows about a key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lookup {
    /// Not in the snapshot: left out of the reply (ask again later).
    Unknown,
    /// A row without a bundle: `None`, final.
    NoBundle,
    Bundle(PathBuf),
}

/// A main-thread job.
pub type Job = Box<dyn FnOnce() + Send>;
/// Bundle path → data URL; `None` on any failure.
pub type Render = Arc<dyn Fn(&Path) -> Option<String> + Send + Sync>;

/// The reply and how many icons were rendered within the deadline.
pub struct Resolved {
    pub icons: HashMap<String, Option<String>>,
    pub rendered: usize,
}

/// The command's body, blocking (run it off the async runtime). `dispatch`
/// runs a job on the main thread; each job caches its own result, then
/// reports it on a channel that is read until `deadline`.
pub fn resolve(
    keys: &[String],
    cache: &IconCache,
    lookup: impl Fn(&str) -> Lookup,
    dispatch: impl Fn(Job) -> Result<(), String>,
    render: Render,
    deadline: Duration,
) -> Result<Resolved, String> {
    if keys.len() > MAX_KEYS {
        return Err("too many keys".into());
    }
    let started = Instant::now();
    let mut icons = HashMap::new();
    let (tx, rx) = mpsc::channel::<(String, Option<Arc<str>>)>();
    let mut pending = 0usize;
    for key in keys {
        if icons.contains_key(key) {
            continue;
        }
        if let Some(hit) = cache.get(key) {
            icons.insert(key.clone(), hit.as_deref().map(str::to_owned));
            continue;
        }
        let path = match lookup(key) {
            Lookup::Unknown => continue,
            Lookup::NoBundle => {
                cache.insert(key.clone(), None);
                icons.insert(key.clone(), None);
                continue;
            }
            Lookup::Bundle(path) => path,
        };
        let (job_key, job_cache, job_tx, job_render) =
            (key.clone(), cache.clone(), tx.clone(), Arc::clone(&render));
        let job: Job = Box::new(move || {
            let url: Option<Arc<str>> = job_render(&path).map(Arc::from);
            job_cache.insert(job_key.clone(), url.clone());
            // The receiver is gone after the deadline; the cache has it.
            let _ = job_tx.send((job_key, url));
        });
        match dispatch(job) {
            Ok(()) => pending += 1,
            Err(e) => log::error!("icons: main-thread dispatch failed: {e}"),
        }
    }
    drop(tx);
    let end = started + deadline;
    let mut rendered = 0;
    while pending > 0 {
        let wait = end.saturating_duration_since(Instant::now());
        match rx.recv_timeout(wait) {
            Ok((key, url)) => {
                pending -= 1;
                rendered += 1;
                icons.insert(key, url.as_deref().map(str::to_owned));
            }
            Err(_) => break,
        }
    }
    Ok(Resolved { icons, rendered })
}

/// The bundle path of `key` in the latest process snapshot (brief lock).
fn lookup_in(shared: &SharedAppState, key: &str) -> Lookup {
    let guard = state::lock(shared);
    let Some(app) = guard
        .processes
        .as_ref()
        .and_then(|p| p.apps.iter().find(|a| a.key == key))
    else {
        return Lookup::Unknown;
    };
    match &app.bundle_path {
        Some(path) => Lookup::Bundle(path.clone()),
        None => Lookup::NoBundle,
    }
}

/// Runs a render where the system draws: AppKit and GTK on the main thread.
#[cfg(not(target_os = "windows"))]
fn dispatch(app: &AppHandle, job: Job) -> Result<(), String> {
    app.run_on_main_thread(job).map_err(|e| e.to_string())
}

/// Icons for the panel's rows (SPEC-0011 §3.4). `Some(url)` = icon, `None` =
/// no icon (final), key absent = ask again later. Takes only keys from JS.
#[tauri::command]
pub async fn get_app_icons(
    app: AppHandle,
    state: State<'_, SharedAppState>,
    cache: State<'_, IconCache>,
    keys: Vec<String>,
) -> Result<HashMap<String, Option<String>>, String> {
    let started = Instant::now();
    let requested = keys.len();
    // Paths are copied out here, in brief locks, before blocking.
    let lookups: HashMap<String, Lookup> = keys
        .iter()
        .take(MAX_KEYS + 1)
        .map(|k| (k.clone(), lookup_in(&state, k)))
        .collect();
    let cache = cache.inner().clone();
    let handle = app.clone();
    let resolved = tauri::async_runtime::spawn_blocking(move || {
        resolve(
            &keys,
            &cache,
            |k| lookups.get(k).cloned().unwrap_or(Lookup::Unknown),
            |job| dispatch(&handle, job),
            Arc::new(render::data_url),
            DEADLINE,
        )
    })
    .await
    .map_err(|e| e.to_string())??;
    log::debug!(
        "icons: requested={requested} rendered={} took={}ms",
        resolved.rendered,
        started.elapsed().as_millis()
    );
    Ok(resolved.icons)
}
