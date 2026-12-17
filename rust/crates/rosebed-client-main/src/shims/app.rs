//! PORT-STUB (kept): the `src/client/app.zig` entry points behind a trait.
//!
//! The Zig file exposes a concrete `AppState` plus the four free functions
//! `src/client/main.zig` forwards the SDL callbacks to:
//!
//! ```zig
//! pub fn init(init_data: sdl3.Init) !struct { AppState, sdl3.AppResult }
//! pub fn iterate(app_state: *AppState) !sdl3.AppResult
//! pub fn event(app_state: *AppState, curr_event: sdl3.events.Event) !sdl3.AppResult
//! pub fn quit(app_state: ?*AppState, result: sdl3.AppResult) void
//! ```
//!
//! The real port lives in the `rosebed-client-app` crate (`app::init`,
//! `app::iterate`, `app::event` and `app::quit` over `app::AppState`) and now
//! compiles as part of the workspace, so the old "crates are mid-port"
//! blocker is gone. The trait is kept because that tree still cannot be linked
//! here in the default `no-link` SDL build: `rosebed-client-app` enables
//! `rosebed-sdl3/runtime`, and a test binary that depends on it fails to link
//! with dozens of unresolved `SDL_*` externals (the app crate's own tests
//! only link by carrying local SDL stubs). This crate deliberately stays free
//! of both the app tree and those stubs, so its tests remain SDL-free.
//!
//! The trait is also the public seam `rosebed-client` implements over the real
//! app, so it is not removable from this crate alone.
//!
//! The trait keeps those four entry points typed against the real
//! [`rosebed_sdl3`] values, so [`crate::main`] stays a plain delegation and can
//! be exercised with a mock without touching SDL.

use rosebed_sdl3::events::Event;
use rosebed_sdl3::init::AppResult;
use rosebed_sdl3::Init;

/// The four public entry points of `src/client/app.zig` used by
/// `src/client/main.zig`.
pub trait App {
    /// `app.AppState` - the state SDL hands back on every callback.
    type AppState;

    /// The inferred error set of the Zig `!` return types.
    type Error;

    /// `pub fn init(init_data: sdl3.Init) !struct { AppState, sdl3.AppResult }`.
    fn init(init_data: Init) -> Result<(Self::AppState, AppResult), Self::Error>;

    /// `pub fn iterate(app_state: *AppState) !sdl3.AppResult`.
    fn iterate(app_state: &mut Self::AppState) -> Result<AppResult, Self::Error>;

    /// `pub fn event(app_state: *AppState, curr_event: sdl3.events.Event) !sdl3.AppResult`.
    fn event(
        app_state: &mut Self::AppState,
        curr_event: Event,
    ) -> Result<AppResult, Self::Error>;

    /// `pub fn quit(app_state: ?*AppState, result: sdl3.AppResult) void`.
    fn quit(app_state: Option<&mut Self::AppState>, result: AppResult);
}
