//! Port of `src/client/main.zig`.
//!
//! The Zig file is the SDL3 main-callback entry point: SDL calls `init`,
//! `iterate`, `event` and `quit`, and each one forwards to `app.zig`. The SDL
//! types come from the real [`rosebed_sdl3`] port of the zig-sdl3 binding;
//! `app.zig`'s entry points stay behind [`App`] so this crate does not link the
//! app tree (see [`crate::shims::app`]).

use crate::shims::app::App;
use rosebed_sdl3::events::Event;
use rosebed_sdl3::init::AppResult;
use rosebed_sdl3::Init;

// comptime { _ = sdl3.main_callbacks; }
//
// Zig only analyzes the SDL callback glue when it is referenced. Rust
// compiles every module of a crate, so re-exporting keeps the same public
// surface without needing a forced reference.
pub use rosebed_sdl3::main_callbacks;

/// `pub const _start = void;`
///
/// The Zig declaration marks the process entry point as provided by SDL's
/// main-callback glue instead of the Zig runtime. This crate exposes functions
/// instead of a process entry point, so the constant is only a marker. The
/// lower-case name mirrors the Zig source (and the linker symbol).
#[allow(non_upper_case_globals)]
pub const _start: () = ();

/// `pub const WinMainCRTStartup = void;`
///
/// The Windows CRT counterpart of [`_start`].
#[allow(non_upper_case_globals)]
pub const WinMainCRTStartup: () = ();

/// `pub fn init(init_data: sdl3.Init) !struct { app.AppState, sdl3.AppResult }`.
pub fn init<A: App>(init_data: Init) -> Result<(A::AppState, AppResult), A::Error> {
    A::init(init_data)
}

/// `pub fn iterate(app_state: *app.AppState) !sdl3.AppResult`.
pub fn iterate<A: App>(app_state: &mut A::AppState) -> Result<AppResult, A::Error> {
    A::iterate(app_state)
}

/// `pub fn event(app_state: *app.AppState, curr_event: sdl3.events.Event) !sdl3.AppResult`.
pub fn event<A: App>(
    app_state: &mut A::AppState,
    curr_event: Event,
) -> Result<AppResult, A::Error> {
    A::event(app_state, curr_event)
}

/// `pub fn quit(app_state: ?*app.AppState, result: sdl3.AppResult) void`.
pub fn quit<A: App>(app_state: Option<&mut A::AppState>, result: AppResult) {
    A::quit(app_state, result);
}

#[cfg(test)]
mod tests {
    //! Extra Rust-side coverage: `src/client/main.zig` has no Zig tests, so
    //! this only checks that the callbacks delegate faithfully.
    //!
    //! `init` is not exercised: `sdl3::Init` is an opaque token that only SDL
    //! can create, so there is no value to pass from a test.

    use super::*;

    #[derive(Debug, PartialEq, Eq)]
    enum Logged {
        Iterate,
        Event,
        Quit(AppResult),
    }

    #[derive(Default)]
    struct MockApp;

    #[derive(Default)]
    struct MockState {
        log: Vec<Logged>,
    }

    impl App for MockApp {
        type AppState = MockState;
        type Error = std::convert::Infallible;

        fn init(_: Init) -> Result<(MockState, AppResult), Self::Error> {
            Ok((MockState::default(), AppResult::Run))
        }

        fn iterate(state: &mut MockState) -> Result<AppResult, Self::Error> {
            state.log.push(Logged::Iterate);
            Ok(AppResult::Run)
        }

        fn event(state: &mut MockState, _: Event) -> Result<AppResult, Self::Error> {
            state.log.push(Logged::Event);
            Ok(AppResult::Run)
        }

        fn quit(state: Option<&mut MockState>, result: AppResult) {
            if let Some(state) = state {
                state.log.push(Logged::Quit(result));
            }
        }
    }

    #[test]
    fn forwards_the_sdl_main_callbacks_to_the_app() {
        let mut state = MockState::default();

        assert_eq!(iterate::<MockApp>(&mut state), Ok(AppResult::Run));
        assert_eq!(event::<MockApp>(&mut state, Event::Quit), Ok(AppResult::Run));

        quit::<MockApp>(Some(&mut state), AppResult::Success);
        assert_eq!(
            state.log,
            vec![
                Logged::Iterate,
                Logged::Event,
                Logged::Quit(AppResult::Success),
            ]
        );

        // `?*AppState` may be null, e.g. when `init` never finished.
        quit::<MockApp>(None, AppResult::Failure);
    }
}
