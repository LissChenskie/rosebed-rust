//! PORT-STUB: local stand-in for `src/client/app.zig`, which is not ported
//! yet.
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
//! Reproducing the 238 KB implementation here is out of scope, so the entry
//! points sit behind [`App`]: a future `rosebed-client-app` crate implements
//! the trait, and the [`crate::main`] functions stay plain delegation.

use super::sdl3;

/// The four public entry points of `src/client/app.zig` used by
/// `src/client/main.zig`.
pub trait App {
    /// `app.AppState` - the state SDL hands back on every callback.
    type AppState;

    /// The inferred error set of the Zig `!` return types.
    type Error;

    /// `pub fn init(init_data: sdl3.Init) !struct { AppState, sdl3.AppResult }`.
    fn init(init_data: sdl3::Init) -> Result<(Self::AppState, sdl3::AppResult), Self::Error>;

    /// `pub fn iterate(app_state: *AppState) !sdl3.AppResult`.
    fn iterate(app_state: &mut Self::AppState) -> Result<sdl3::AppResult, Self::Error>;

    /// `pub fn event(app_state: *AppState, curr_event: sdl3.events.Event) !sdl3.AppResult`.
    fn event(
        app_state: &mut Self::AppState,
        curr_event: sdl3::events::Event,
    ) -> Result<sdl3::AppResult, Self::Error>;

    /// `pub fn quit(app_state: ?*AppState, result: sdl3.AppResult) void`.
    fn quit(app_state: Option<&mut Self::AppState>, result: sdl3::AppResult);
}
