//! PURE path rules for grouping (SPEC-0005 §3.4 step 2). No I/O.

use std::path::Path;
#[cfg(any(test, target_os = "macos"))]
use std::path::PathBuf;

#[cfg(any(test, target_os = "macos"))]
fn is_app(p: &Path) -> bool {
    p.extension().is_some_and(|e| e == "app")
}

#[cfg(any(test, target_os = "macos"))]
fn named(p: Option<&Path>, name: &str) -> bool {
    p.and_then(Path::file_name).is_some_and(|n| n == name)
}

/// The first path component ending in `.app`, as a path.
#[cfg(any(test, target_os = "macos"))]
pub fn outermost_app(exe: &Path) -> Option<PathBuf> {
    exe.ancestors()
        .filter(|a| is_app(a))
        .last()
        .map(Path::to_path_buf)
}

/// The main-bundle rule: for `<B>.app/Contents/MacOS/<file>`, start at `<B>.app`
/// and climb out of helper bundles (a bundle inside another `.app` whose parent
/// directory is not named `Applications`). Otherwise `outermost_app(exe)`.
#[cfg(any(test, target_os = "macos"))]
pub fn main_bundle(exe: &Path) -> Option<PathBuf> {
    let macos = exe.parent();
    let contents = macos.and_then(Path::parent);
    let bundle = contents.and_then(Path::parent);
    let bundle = match bundle {
        Some(b) if named(macos, "MacOS") && named(contents, "Contents") && is_app(b) => b,
        _ => return outermost_app(exe),
    };
    let mut current = bundle;
    while let Some(parent) = current.parent() {
        if named(Some(parent), "Applications") {
            break;
        }
        match parent.ancestors().find(|a| is_app(a)) {
            Some(outer) => current = outer,
            None => break,
        }
    }
    Some(current.to_path_buf())
}

/// Component-wise prefix: `/A/Foo.app` does not contain `/A/Foo.app2/x`.
#[cfg(any(test, target_os = "macos"))]
pub fn is_inside(bundle: &Path, exe: &Path) -> bool {
    exe.starts_with(bundle)
}

/// The last path component, lossy (`/opt/homebrew/bin/node` → `node`).
pub fn file_name(path: &Path) -> String {
    path.file_name()
        .map_or_else(|| path.to_string_lossy(), |n| n.to_string_lossy())
        .into_owned()
}

/// `true` if some component of `path` ends in `.xpc` (an XPC service bundle).
#[cfg(any(test, target_os = "macos"))]
pub fn in_xpc_bundle(path: &Path) -> bool {
    path.ancestors()
        .any(|a| a.extension().is_some_and(|e| e == "xpc"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(s: &str) -> PathBuf {
        PathBuf::from(s)
    }

    #[test]
    fn main_bundle_of_an_apps_main_executable() {
        let exe = p("/Applications/Safari.app/Contents/MacOS/Safari");
        assert_eq!(main_bundle(&exe), Some(p("/Applications/Safari.app")));
    }

    #[test]
    fn main_bundle_keeps_simulator_inside_xcode() {
        let exe = p(
            "/Applications/Xcode.app/Contents/Developer/Applications/Simulator.app/Contents/MacOS/Simulator",
        );
        assert_eq!(
            main_bundle(&exe),
            Some(p(
                "/Applications/Xcode.app/Contents/Developer/Applications/Simulator.app"
            ))
        );
    }

    #[test]
    fn main_bundle_climbs_out_of_a_helper_app() {
        let exe = p(
            "/Applications/Google Chrome.app/Contents/Frameworks/Google Chrome Framework.framework/Versions/1/Helpers/Google Chrome Helper (Renderer).app/Contents/MacOS/Google Chrome Helper (Renderer)",
        );
        assert_eq!(
            main_bundle(&exe),
            Some(p("/Applications/Google Chrome.app"))
        );
        let exe = p("/Applications/X.app/Contents/Frameworks/X Helper.app/Contents/MacOS/X Helper");
        assert_eq!(main_bundle(&exe), Some(p("/Applications/X.app")));
    }

    #[test]
    fn main_bundle_of_electrons_helper_under_node_modules() {
        let dist = "/Users/u/app/node_modules/electron/dist";
        let exe = p(&format!(
            "{dist}/Electron.app/Contents/Frameworks/Electron Helper (Renderer).app/Contents/MacOS/Electron Helper (Renderer)"
        ));
        assert_eq!(main_bundle(&exe), Some(p(&format!("{dist}/Electron.app"))));
    }

    #[test]
    fn main_bundle_of_a_non_main_executable_is_the_outermost_app() {
        let exe = p("/Applications/Xcode.app/Contents/Developer/usr/bin/git");
        assert_eq!(main_bundle(&exe), Some(p("/Applications/Xcode.app")));
        assert_eq!(main_bundle(&p("/opt/homebrew/bin/node")), None);
    }

    #[test]
    fn outermost_app_with_zero_one_and_nested_apps() {
        assert_eq!(outermost_app(&p("/usr/bin/yes")), None);
        assert_eq!(
            outermost_app(&p("/Applications/Foo.app/Contents/MacOS/Foo")),
            Some(p("/Applications/Foo.app"))
        );
        assert_eq!(
            outermost_app(&p(
                "/Applications/Foo.app/Contents/Frameworks/H.app/Contents/MacOS/H"
            )),
            Some(p("/Applications/Foo.app"))
        );
    }

    #[test]
    fn is_inside_is_component_wise() {
        let bundle = p("/A/Foo.app");
        assert!(is_inside(&bundle, &p("/A/Foo.app/Contents/MacOS/Foo")));
        assert!(!is_inside(&bundle, &p("/A/Foo.app2/x")));
    }

    #[test]
    fn file_name_and_xpc() {
        assert_eq!(file_name(&p("/opt/homebrew/bin/node")), "node");
        let wc = p(
            "/System/Library/Frameworks/WebKit.framework/Versions/A/XPCServices/com.apple.WebKit.WebContent.xpc/Contents/MacOS/com.apple.WebKit.WebContent",
        );
        assert!(in_xpc_bundle(&wc));
        assert!(!in_xpc_bundle(&p("/opt/homebrew/bin/node")));
    }
}
