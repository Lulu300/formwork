//! Builds the Tauri app and embeds its Windows manifest in MSVC test binaries too.

use std::env;
use std::path::Path;

fn main() {
    let windows_msvc = env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows")
        && env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc");
    if !windows_msvc {
        tauri_build::build();
        return;
    }
    // tauri-build embeds its Windows manifest in the app binary only. Test binaries that
    // create a window need it too, or they fail to start (STATUS_ENTRYPOINT_NOT_FOUND):
    // let the linker embed the same manifest in every binary instead.
    let attributes = tauri_build::Attributes::new()
        .windows_attributes(tauri_build::WindowsAttributes::new_without_app_manifest());
    tauri_build::try_build(attributes).expect("tauri-build");
    let manifest = Path::new(&env::var("CARGO_MANIFEST_DIR").expect("manifest dir"))
        .join("windows-app-manifest.xml");
    println!("cargo:rerun-if-changed={}", manifest.display());
    println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
    println!("cargo:rustc-link-arg=/MANIFESTINPUT:{}", manifest.display());
}
