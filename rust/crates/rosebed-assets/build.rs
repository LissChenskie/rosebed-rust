//! Generate `OUT_DIR/assets.rs` from `rust/assets/` (or `ROSEBED_ASSETS_DIR`).
//!
//! The generated module mirrors the tree `tools/fetch_assets.zig` writes to
//! `src/assets/root.zig`: one nested module per path component, an `Asset` per
//! file and a grouped `Sound` per `newsound` sound key. When no assets
//! directory exists the module is a stub with no embedded bytes, so the crate
//! always compiles without the copyrighted assets.

use std::env;
use std::fs;
use std::path::PathBuf;

#[allow(dead_code)]
#[path = "src/codegen.rs"]
mod codegen;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=ROSEBED_ASSETS_DIR");

    let manifest_dir =
        PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is set"));
    let assets_dir = match env::var_os("ROSEBED_ASSETS_DIR") {
        Some(dir) => PathBuf::from(dir),
        // crates/rosebed-assets -> rust/assets
        None => manifest_dir.join("..").join("..").join("assets"),
    };
    println!("cargo:rerun-if-changed={}", assets_dir.display());

    let files = codegen::collect_files(&assets_dir);
    let source = if files.is_empty() {
        codegen::generate_stub()
    } else {
        codegen::generate_embedded(&assets_dir, &files)
    };

    let out_dir = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR is set"));
    fs::write(out_dir.join("assets.rs"), source).expect("write generated assets module");
}
