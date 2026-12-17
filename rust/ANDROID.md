# Rust Android APK build

The full-Rust APK is the final milestone of the port: it can be built in
GitHub Actions only once the client has a runnable Rust binary. This file
records the exact pipeline so the workflow can be wired without redoing the
investigation.

## What the Zig APK does today

`build.zig` (`buildAndroid`) packages `zig-out/rosebed.apk` from:

1. `aapt2 compile --dir android/res` (the repo keeps resources under
   `android/`, manifest at `android/AndroidManifest.xml`);
2. `aapt2 link --manifest android/AndroidManifest.xml -I <android.jar>
   --target-sdk-version 35` against the NDK/SDK from `ANDROID_NDK_HOME` /
   `ANDROID_HOME`;
3. `d8` on `android/sdl/classes.jar` (the SDLActivity Java code);
4. a zip containing `classes.dex`, the resources, `libSDL3.so` from
   `android/sdl/lib/<abi>/` and the game library;
5. `zipalign -p -f 4`, then `apksigner` with a generated debug keystore.

The manifest declares `org.libsdl.app.SDLActivity`, which loads the native
libraries and calls the SDL main callbacks. `src/client/main.zig` is the
`SDL_MAIN` entry point (`run_main_callbacks` in the Rust port).

## What the Rust APK needs

- A binary or cdylib crate that links `rosebed-sdl3` with the `runtime`
  feature and a link feature (`build-from-source` is the only one that does
  not need SDL3 installed on the runner), plus the ported client app.
- `cargo ndk -t arm64-v8a -o android/lib build --release -p <client>` to
  produce `lib<client>.so` (the crate must be `crate-type = ["cdylib"]`).
- The same `aapt2` / `d8` / `zipalign` / `apksigner` steps as the Zig build
  (the Android SDK on `ubuntu-latest` provides all four; a debug keystore is
  generated with `keytool` when absent).
- Game assets: run the ported `rosebed-tools` fetch step before packaging.

## Workflow sketch (add to `.github/workflows/ci.yml` once ready)

```yaml
rust-android:
  name: build (rust, aarch64-linux-android)
  runs-on: ubuntu-latest
  steps:
    - uses: actions/checkout@v7
    - uses: dtolnay/rust-toolchain@stable
      with:
        targets: aarch64-linux-android
    - run: cargo install cargo-ndk
    - run: cargo ndk -t arm64-v8a -o android/lib build --release -p <client>
    # aapt2 link, d8, zip, zipalign, apksigner as above
    - uses: actions/upload-artifact@v7
      with:
        name: rosebed-rust-android
        path: dist/*.apk
```

Until the client binary exists this job would build nothing, so it is not
committed yet. The existing `android` job keeps building the APK from the
Zig sources in the meantime.

## Status

The manual `rust-android` workflow now builds the APK successfully in
GitHub Actions: `cargo ndk` produces `libmain.so`, the packaging script
signs it, and the `rosebed-rust-android` artifact is uploaded
(first green run: actions run 49962695640, ~4.1 MB APK). The client itself
is still a partial port: several world/game/render shims and placeholder
assets remain, so the APK is the real Rust client but not yet the complete
game.
