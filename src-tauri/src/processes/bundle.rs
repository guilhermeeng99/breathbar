//! App names and ids from the bundle's `Info.plist` (SPEC-0005 §3.6), read on
//! the sampler thread and cached for the app's lifetime. No AppKit.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use objc2::rc::autoreleasepool;
use objc2_foundation::{NSBundle, NSString};

use super::group::{BundleLookup, BundleMeta};

/// Bundle path → meta. Never cleared: `NSBundle` keeps its own per-path
/// instance for the life of the process, so clearing would neither free memory
/// nor refresh a name (§3.6). Bounded by the distinct bundles seen.
#[derive(Default)]
pub struct BundleCache {
    map: HashMap<PathBuf, BundleMeta>,
}

impl BundleCache {
    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.map.len()
    }
}

impl BundleLookup for BundleCache {
    fn meta(&mut self, bundle: &Path) -> BundleMeta {
        if let Some(meta) = self.map.get(bundle) {
            return meta.clone();
        }
        let meta = read_meta(bundle);
        self.map.insert(bundle.to_path_buf(), meta.clone());
        meta
    }
}

fn stem(bundle: &Path) -> String {
    bundle
        .file_stem()
        .map_or_else(|| bundle.to_string_lossy(), |s| s.to_string_lossy())
        .into_owned()
}

fn info_string(bundle: &NSBundle, key: &str) -> Option<String> {
    let value = bundle.objectForInfoDictionaryKey(&NSString::from_str(key))?;
    let s = value.downcast::<NSString>().ok()?.to_string();
    (!s.trim().is_empty()).then_some(s)
}

/// `CFBundleDisplayName`, else `CFBundleName`, else the file stem (localised
/// for the system languages). Inside an autorelease pool: a `std::thread`
/// has none of its own.
pub fn read_meta(bundle: &Path) -> BundleMeta {
    autoreleasepool(|_| {
        let fallback = || BundleMeta {
            id: None,
            name: stem(bundle),
        };
        let Some(path) = bundle.to_str() else {
            return fallback();
        };
        let Some(ns) = NSBundle::bundleWithPath(&NSString::from_str(path)) else {
            return fallback();
        };
        let id = ns.bundleIdentifier().map(|s| s.to_string());
        let name = info_string(&ns, "CFBundleDisplayName")
            .or_else(|| info_string(&ns, "CFBundleName"))
            .unwrap_or_else(|| stem(bundle));
        BundleMeta { id, name }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_system_apps_id_and_caches_it() {
        let path = Path::new("/System/Applications/Calculator.app");
        let mut cache = BundleCache::default();
        let meta = cache.meta(path);
        assert_eq!(meta.id.as_deref(), Some("com.apple.calculator"));
        assert!(!meta.name.is_empty());
        assert_eq!(cache.meta(path), meta);
        assert_eq!(cache.len(), 1);
    }

    #[test]
    fn a_missing_bundle_falls_back_to_the_stem() {
        let meta = read_meta(Path::new("/nonexistent/Nope Thing.app"));
        assert_eq!(
            meta,
            BundleMeta {
                id: None,
                name: "Nope Thing".into()
            }
        );
    }
}
