//! Runnable rosebed client.
//!
//! This crate is the Rust replacement for `src/client/main.zig`: it adapts the
//! ported client app ([`rosebed_client_app::app`]) to SDL3's main-callback API
//! ([`rosebed_sdl3::main_callbacks`]) and provides the process entry point.
//!
//! # Targets
//!
//! * Standard platforms: the `rosebed` binary (`src/main.rs`) calls [`run`].
//! * Android: the library target is named `main`, so a cargo-ndk build emits
//!   `libmain.so`. `org.libsdl.app.SDLActivity` loads that library and
//!   resolves `SDL_main` from it, so [`SDL_main`] is exported as the native
//!   entry point and forwards to [`run`].
//!
//! # `rosebed-client-main`
//!
//! `rosebed-client-main` is the port of `src/client/main.zig`, but it was
//! written before `rosebed-client-app` and `rosebed-sdl3` existed: its `App`
//! trait takes its own stand-in `Init`, `AppResult` and `Event` types
//! (`PORT-STUB` in its `shims` module). Those stand-ins cannot carry the real
//! SDL values - `Event` is an opaque unit struct and `Init` is an opaque token
//! only SDL can create - so delegating through it would drop every event and
//! lose the SDL init handle. Existing crates must not be modified, so this
//! crate implements SDL's callback trait directly over
//! `rosebed_client_app::app`; the four methods mirror
//! `rosebed-client-main::main::{init, iterate, event, quit}` one to one.

use rosebed_client_app::app::{self, AppState};
use rosebed_sdl3::events::Event;
use rosebed_sdl3::init::{AppResult, Init};
use rosebed_sdl3::main_callbacks::{AppMainCallbacks, run_main_callbacks};
use rosebed_sdl3::{Error as SdlError, Result as SdlResult};
use std::sync::atomic::{AtomicU32, Ordering};

/// Number of callback calls so far, used to bound the startup logging.
static CALLS: AtomicU32 = AtomicU32::new(0);

/// Logs the first few callbacks and every result that is not `Run` (which
/// would end SDL's main loop), so an immediate exit is explained in logcat.
fn log_callback(label: &str, result: &SdlResult<AppResult>) {
    let call = CALLS.fetch_add(1, Ordering::Relaxed);
    match result {
        Ok(AppResult::Run) => {
            if call < 6 {
                log_line(&format!("rosebed: {label} #{call} -> Run"));
            }
        }
        Ok(other) => log_line(&format!("rosebed: {label} #{call} -> {other:?} (ending the loop)")),
        Err(error) => log_line(&format!("rosebed: {label} #{call} -> error {error:?}")),
    }
}

/// Writes a line to logcat on Android and to stderr elsewhere.
///
/// `SDLActivity` does not redirect the native stderr, so `eprintln!` alone is
/// invisible on a device; logcat is the reliable channel there.
pub fn log_line(message: &str) {
    #[cfg(target_os = "android")]
    {
        android_log(message);
    }
    #[cfg(not(target_os = "android"))]
    {
        eprintln!("{message}");
    }
}

#[cfg(target_os = "android")]
fn android_log(message: &str) {
    use std::ffi::{CString, c_char, c_int};
    // liblog is linked by sdl3-sys on Android.
    unsafe extern "C" {
        fn __android_log_print(prio: c_int, tag: *const c_char, fmt: *const c_char, ...) -> c_int;
    }
    const ANDROID_LOG_INFO: c_int = 4;
    let tag = c"rosebed";
    let fmt = c"%s";
    let msg = CString::new(message).unwrap_or_default();
    unsafe {
        __android_log_print(ANDROID_LOG_INFO, tag.as_ptr(), fmt.as_ptr(), msg.as_ptr());
    }
}

/// Installs the crash diagnostics used by the Android build.
///
/// The panic message and forced backtrace go to logcat (or stderr on desktop),
/// so a Rust panic in a release build is not invisible.
fn install_diagnostics() {
    std::panic::set_hook(Box::new(|info| {
        log_line(&format!("ROSEBED PANIC: {info}"));
        let backtrace = std::backtrace::Backtrace::force_capture();
        log_line(&format!("ROSEBED BACKTRACE:\n{backtrace}"));
    }));
}

/// Adapter from the ported app to SDL's main-callback API.
///
/// SDL owns the process and calls the four [`AppMainCallbacks`] methods; each
/// one forwards to the matching free function of `rosebed_client_app::app`,
/// exactly like `src/client/main.zig` forwards to `app.zig`.
pub struct RosebedApp;

impl AppMainCallbacks for RosebedApp {
    type State = AppState;

    fn init(&mut self, init: Init) -> SdlResult<(AppState, AppResult)> {
        // The `?` inside the app already converted SDL errors into the app's
        // own error set; turn them back for SDL's callback contract.
        log_line(&format!("rosebed: app init starting"));
        match app::init(init) {
            Ok((state, result)) => {
                log_line(&format!("rosebed: app init ok ({result:?})"));
                Ok((state, result))
            }
            Err(error) => {
                log_line(&format!("rosebed: app init failed: {error:?}"));
                Err(convert_error(error))
            }
        }
    }

    fn iterate(&mut self, state: &mut AppState) -> SdlResult<AppResult> {
        let result = app::iterate(state).map_err(convert_error);
        log_callback("iterate", &result);
        result
    }

    fn event(&mut self, state: &mut AppState, event: Event) -> SdlResult<AppResult> {
        let result = app::event(state, event).map_err(convert_error);
        log_callback("event", &result);
        result
    }

    fn quit(&mut self, state: Option<&mut AppState>, result: AppResult) {
        app::quit(state, result);
    }
}

/// Converts the app's error set into the one SDL's callback contract uses.
///
/// `rosebed-client-app` keeps its own `shim::Error` (it was ported before the
/// SDL error type was available). Variants with an SDL counterpart map onto
/// it; everything else is reported as an SDL error string so no information
/// is lost.
pub fn convert_error(error: app::shim::Error) -> SdlError {
    match error {
        app::shim::Error::NoInternalStorage => SdlError::NoInternalStorage,
        app::shim::Error::GlInitFailed => SdlError::GlInitFailed,
        app::shim::Error::InvalidUtf8 => SdlError::Utf8,
        other => SdlError::Sdl(format!("rosebed client app error: {other:?}")),
    }
}

/// Runs the client under SDL's main callbacks until the app quits.
///
/// Returns the process exit code SDL reports.
pub fn run() -> i32 {
    install_diagnostics();
    log_line(&format!("rosebed: run() entered"));
    let code = run_main_callbacks(RosebedApp);
    log_line(&format!("rosebed: run() exited with {code}"));
    code
}

/// Native entry point Android's `SDLActivity` resolves from `libmain.so`.
///
/// SDL's Java activity calls `SDL_main(argc, argv)` through `nativeRunMain`;
/// SDL then owns the process and drives [`AppMainCallbacks`]. The arguments
/// are ignored: [`run_main_callbacks`] hands SDL a null argv and lets SDL
/// supply the platform defaults, matching its existing API.
///
/// On non-Android platforms the symbol is inert (the `rosebed` binary is the
/// entry point), but it is compiled everywhere so it is type-checked even on
/// a machine without the Android target installed.
#[unsafe(no_mangle)]
pub extern "C" fn SDL_main(
    _argc: std::ffi::c_int,
    _argv: *mut *mut std::ffi::c_char,
) -> std::ffi::c_int {
    log_line(&format!("rosebed: SDL_main entered (argc={_argc})"));
    // SDL's Android thread has about a megabyte of stack, and the ported app's
    // init/render call chains can exceed it (crashes from stack overflow were
    // seen in the sine table and in Surface::init). Run the SDL callbacks on a
    // thread with a generous stack; the SDL contract only requires every
    // callback to run on one thread, which this preserves.
    let spawned = std::thread::Builder::new()
        .name("rosebed-main".to_owned())
        .stack_size(64 * 1024 * 1024)
        .spawn(run);
    match spawned {
        Ok(handle) => handle.join().unwrap_or(1),
        // Could not spawn (e.g. resource limits): fall back to this thread.
        Err(_) => run(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn convert_error_maps_the_sdl_backed_variants() {
        assert_eq!(
            convert_error(app::shim::Error::NoInternalStorage),
            SdlError::NoInternalStorage
        );
        assert_eq!(
            convert_error(app::shim::Error::GlInitFailed),
            SdlError::GlInitFailed
        );
        assert_eq!(convert_error(app::shim::Error::InvalidUtf8), SdlError::Utf8);
    }

    #[test]
    fn convert_error_keeps_the_app_variant_in_the_message() {
        assert_eq!(
            convert_error(app::shim::Error::OutOfMemory),
            SdlError::Sdl("rosebed client app error: OutOfMemory".to_owned())
        );
    }

    #[test]
    fn quit_without_state_is_safe() {
        // SDL calls quit with a null appstate when init failed; the app's
        // `quit` handles that, so the adapter must forward it unchanged.
        let mut adapter = RosebedApp;
        adapter.quit(None, AppResult::Failure);
    }
}
