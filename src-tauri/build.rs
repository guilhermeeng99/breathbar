fn main() {
    // App ACL manifest (SPEC-0001 §3.5). Empty for now: SPEC-0002 lists its
    // commands here, and from then on each must be granted in a capability.
    let attributes =
        tauri_build::Attributes::new().app_manifest(tauri_build::AppManifest::new().commands(&[]));
    tauri_build::try_build(attributes).expect("failed to run tauri-build");
}
