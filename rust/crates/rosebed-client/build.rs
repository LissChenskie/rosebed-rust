//! Android link setup for the Rust client.
//!
//! On Android the game is loaded as `libmain.so` by SDL's `SDLActivity`, so it
//! must link against the SDL3 shared library that ships inside the APK. The
//! library is fetched into `android/sdl/lib/<abi>/` by
//! `zig build fetch-android-sdl` (the same artifact the Zig build uses).

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=CARGO_CFG_TARGET_OS");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("android") {
        return;
    }

    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR");
    // rust/crates/rosebed-client -> repository root
    let sdl_lib = std::path::Path::new(&manifest_dir)
        .join("..")
        .join("..")
        .join("..")
        .join("android")
        .join("sdl")
        .join("lib")
        .join("arm64-v8a");

    // The directory only exists in CI after the SDL fetch step; guard so a
    // plain `cargo check` on a machine without the artifacts still works.
    if sdl_lib.is_dir() {
        println!("cargo:rustc-link-search=native={}", sdl_lib.display());
        println!("cargo:rustc-link-lib=dylib=SDL3");
    } else {
        println!(
            "cargo:warning=SDL3 Android library not found at {}; the APK build must run `zig build fetch-android-sdl` first",
            sdl_lib.display()
        );
    }
}
