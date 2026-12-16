//! Port of `src/client/main.zig`.
//!
//! The Zig file is the SDL3 main-callback entry point: SDL calls `init`,
//! `iterate`, `event` and `quit`, and each one forwards to `app.zig`. The
//! port keeps the same shape, with `app.zig` behind [`App`] (see
//! [`crate::shims::app`]) because it is not ported yet.

use crate::shims::app::App;
use crate::shims::sdl3;

// comptime { _ = sdl3.main_callbacks; }
//
// Zig only analyzes the SDL callback glue when it is referenced. Rust
// compiles every module of a crate, so re-exporting keeps the same public
// surface without needing a forced reference.
pub use crate::shims::sdl3::main_callbacks;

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
pub fn init<A: App>(init_data: sdl3::Init) -> Result<(A::AppState, sdl3::AppResult), A::Error> {
    A::init(init_data)
}

/// `pub fn iterate(app_state: *app.AppState) !sdl3.AppResult`.
pub fn iterate<A: App>(app_state: &mut A::AppState) -> Result<sdl3::AppResult, A::Error> {
    A::iterate(app_state)
}

/// `pub fn event(app_state: *app.AppState, curr_event: sdl3.events.Event) !sdl3.AppResult`.
pub fn event<A: App>(
    app_state: &mut A::AppState,
    curr_event: sdl3::events::Event,
) -> Result<sdl3::AppResult, A::Error> {
    A::event(app_state, curr_event)
}

/// `pub fn quit(app_state: ?*app.AppState, result: sdl3.AppResult) void`.
pub fn quit<A: App>(app_state: Option<&mut A::AppState>, result: sdl3::AppResult) {
    A::quit(app_state, result);
}

#[cfg(test)]
mod tests {
    //! Extra Rust-side coverage: `src/client/main.zig` has no Zig tests, so
    //! this only checks that the four functions delegate faithfully.

    use super::*;

    #[derive(Debug, PartialEq, Eq)]
    enum Logged {
        Init,
        Iterate,
        Event,
        Quit(sdl3::AppResult),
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

        fn init(init_data: sdl3::Init) -> Result<(MockState, sdl3::AppResult), Self::Error> {
            assert!(init_data.args.is_empty());
            Ok((
                MockState {
                    log: vec![Logged::Init],
                },
                sdl3::AppResult::Run,
            ))
        }

        fn iterate(state: &mut MockState) -> Result<sdl3::AppResult, Self::Error> {
            state.log.push(Logged::Iterate);
            Ok(sdl3::AppResult::Run)
        }

        fn event(
            state: &mut MockState,
            _: sdl3::events::Event,
        ) -> Result<sdl3::AppResult, Self::Error> {
            state.log.push(Logged::Event);
            Ok(sdl3::AppResult::Run)
        }

        fn quit(state: Option<&mut MockState>, result: sdl3::AppResult) {
            if let Some(state) = state {
                state.log.push(Logged::Quit(result));
            }
        }
    }

    #[test]
    fn forwards_the_sdl_main_callbacks_to_the_app() {
        let (mut state, result) = init::<MockApp>(sdl3::Init::default()).unwrap();
        assert_eq!(result, sdl3::AppResult::Run);

        assert_eq!(iterate::<MockApp>(&mut state), Ok(sdl3::AppResult::Run));
        assert_eq!(
            event::<MockApp>(&mut state, sdl3::events::Event::default()),
            Ok(sdl3::AppResult::Run)
        );

        quit::<MockApp>(Some(&mut state), sdl3::AppResult::Success);
        assert_eq!(
            state.log,
            vec![
                Logged::Init,
                Logged::Iterate,
                Logged::Event,
                Logged::Quit(sdl3::AppResult::Success),
            ]
        );

        // `?*AppState` may be null, e.g. when `init` never finished.
        quit::<MockApp>(None, sdl3::AppResult::Failure);
    }
}
