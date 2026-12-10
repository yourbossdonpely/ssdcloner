fn main() {
    // SSD Cloner is a disk tool: release builds must run elevated out of the
    // box so raw disk access works without manual "Run as administrator".
    // app.manifest requests requireAdministrator (UAC prompt on launch) and
    // keeps Tauri's default Common-Controls dependency for dialog APIs.
    // Debug/test builds keep Tauri's default manifest: an elevated manifest
    // would make `cargo test` binaries fail with OS error 740 (requires
    // elevation) on every machine. Release/CI installer builds are elevated.
    let is_release = std::env::var("PROFILE").map(|p| p == "release").unwrap_or(false);
    if is_release {
        let attributes = tauri_build::Attributes::new().windows_attributes(
            tauri_build::WindowsAttributes::new().app_manifest(include_str!("app.manifest")),
        );
        tauri_build::try_build(attributes).expect("failed to run tauri-build");
    } else {
        tauri_build::build();
    }
}
