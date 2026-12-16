//! Library initialization and the main-callback result type,
//! mirroring `zig-sdl3`'s `sdl3.init`, `sdl3.quit`, `sdl3.shutdown`,
//! `sdl3.InitFlags` and `sdl3.AppResult`.

#[cfg(feature = "runtime")]
use crate::Result;
use sdl3_sys::init::{SDL_AppResult, SDL_InitFlags};

/// Which SDL subsystems to initialize.
///
/// The Zig code builds this as a struct of bools:
/// `sdl3.InitFlags{ .video = true, .audio = true, .gamepad = true }`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct InitFlags {
    pub video: bool,
    pub audio: bool,
    pub gamepad: bool,
}

impl InitFlags {
    /// Converts to the raw SDL flag set.
    pub fn to_sdl(self) -> SDL_InitFlags {
        let mut flags = SDL_InitFlags(0);
        if self.video {
            flags = flags | SDL_InitFlags::VIDEO;
        }
        if self.audio {
            flags = flags | SDL_InitFlags::AUDIO;
        }
        if self.gamepad {
            flags = flags | SDL_InitFlags::GAMEPAD;
        }
        flags
    }

    /// Reads back the subsystems this crate models from a raw SDL flag set.
    pub fn from_sdl(flags: SDL_InitFlags) -> Self {
        let has = |flag: SDL_InitFlags| flags.0 & flag.0 != 0;
        Self {
            video: has(SDL_InitFlags::VIDEO),
            audio: has(SDL_InitFlags::AUDIO),
            gamepad: has(SDL_InitFlags::GAMEPAD),
        }
    }
}

/// Proof that the SDL library was initialized successfully.
///
/// In the Zig code this is the `sdl3.Init` value handed to the main callback.
/// It carries no data here; it only marks a successful [`init`] call.
#[derive(Clone, Copy, Debug)]
pub struct Init {
    _private: (),
}

impl Init {
    /// The SDL-callback entry point creates the token; user code only receives it.
    #[cfg_attr(not(any(feature = "runtime", test)), allow(dead_code))]
    pub(crate) fn new() -> Self {
        Init { _private: () }
    }
}

/// Outcome of a main-callback iteration, mirroring `sdl3.AppResult`.
///
/// The Zig code names these `.run` and `.success`; `SDL_APP_FAILURE` is the
/// third SDL value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AppResult {
    /// Keep the application running (`SDL_APP_CONTINUE`).
    Run,
    /// Terminate successfully (`SDL_APP_SUCCESS`).
    Success,
    /// Terminate with an error (`SDL_APP_FAILURE`).
    Failure,
}

impl AppResult {
    pub fn to_raw(self) -> SDL_AppResult {
        match self {
            AppResult::Run => SDL_AppResult::CONTINUE,
            AppResult::Success => SDL_AppResult::SUCCESS,
            AppResult::Failure => SDL_AppResult::FAILURE,
        }
    }

    pub fn from_raw(raw: SDL_AppResult) -> Self {
        if raw.0 == SDL_AppResult::SUCCESS.0 {
            AppResult::Success
        } else if raw.0 == SDL_AppResult::FAILURE.0 {
            AppResult::Failure
        } else {
            AppResult::Run
        }
    }
}

/// Initializes the requested SDL subsystems.
///
/// Requires the `runtime` feature; without it there is nothing to call into.
#[cfg(feature = "runtime")]
pub fn init(flags: InitFlags) -> Result<Init> {
    // SAFETY: plain SDL call, arguments come from safe types.
    if unsafe { sdl3_sys::init::SDL_Init(flags.to_sdl()) } {
        Ok(Init::new())
    } else {
        Err(crate::last_error())
    }
}

/// Quits the given subsystems, mirroring `sdl3.quit(init_flags)`.
#[cfg(feature = "runtime")]
pub fn quit(flags: InitFlags) {
    // SAFETY: plain SDL call; quitting an uninitialized subsystem is harmless.
    unsafe { sdl3_sys::init::SDL_QuitSubSystem(flags.to_sdl()) }
}

/// Fully shuts SDL down, mirroring `sdl3.shutdown()`.
#[cfg(feature = "runtime")]
pub fn shutdown() {
    // SAFETY: plain SDL call; SDL_Quit is idempotent.
    unsafe { sdl3_sys::init::SDL_Quit() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_flags_roundtrip() {
        let flags = InitFlags { video: true, audio: false, gamepad: true };
        assert_eq!(InitFlags::from_sdl(flags.to_sdl()), flags);

        let empty = InitFlags::default();
        assert_eq!(empty.to_sdl().0, 0);
        assert_eq!(InitFlags::from_sdl(empty.to_sdl()), empty);
    }

    #[test]
    fn init_flags_match_sdl_bits() {
        let all = InitFlags { video: true, audio: true, gamepad: true };
        assert_eq!(
            all.to_sdl().0,
            SDL_InitFlags::VIDEO.0 | SDL_InitFlags::AUDIO.0 | SDL_InitFlags::GAMEPAD.0
        );
    }

    #[test]
    fn app_result_roundtrip() {
        for result in [AppResult::Run, AppResult::Success, AppResult::Failure] {
            assert_eq!(AppResult::from_raw(result.to_raw()), result);
        }
        // Unknown values are treated as "keep running", like SDL_APP_CONTINUE.
        assert_eq!(AppResult::from_raw(SDL_AppResult(1234)), AppResult::Run);
    }
}
