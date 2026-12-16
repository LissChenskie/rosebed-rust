//! SDL main-callbacks entry points, mirroring `sdl3.main_callbacks` and
//! `src/client/main.zig`.
//!
//! SDL can own `main()` and drive the application through four callbacks
//! (init, iterate, event, quit). Implement [`AppMainCallbacks`] and hand it to
//! [`run_main_callbacks`] from your `main` function.
//!
//! The dispatch machinery is pure Rust and tested; only
//! [`run_main_callbacks`] itself calls into SDL and therefore needs the
//! `runtime` feature.

use crate::events::Event;
use crate::init::{AppResult, Init};
use crate::Result;

/// The application hooks SDL's main-callback API calls, mirroring the four
/// exported functions of `src/client/main.zig`.
pub trait AppMainCallbacks {
    /// State stored between callbacks (the Zig `AppState`).
    type State: 'static;

    /// Called once at startup (`init`).
    fn init(&mut self, init: Init) -> Result<(Self::State, AppResult)>;

    /// Called once per frame (`iterate`).
    fn iterate(&mut self, state: &mut Self::State) -> Result<AppResult>;

    /// Called for every event (`event`).
    fn event(&mut self, state: &mut Self::State, event: Event) -> Result<AppResult>;

    /// Called once before shutdown (`quit`).
    fn quit(&mut self, state: Option<&mut Self::State>, result: AppResult);
}

#[cfg(any(feature = "runtime", test))]
use sdl3_sys::init::SDL_AppResult;

/// Type-erased view of [`AppMainCallbacks`], so one boxed object can live in a
/// thread-local while SDL holds an opaque state pointer.
#[cfg(any(feature = "runtime", test))]
trait ErasedCallbacks {
    fn init(&mut self, appstate: *mut *mut std::ffi::c_void) -> SDL_AppResult;
    fn iterate(&mut self, appstate: *mut std::ffi::c_void) -> SDL_AppResult;
    fn event(&mut self, appstate: *mut std::ffi::c_void, event: &RawEvent) -> SDL_AppResult;
    fn quit(&mut self, appstate: *mut std::ffi::c_void, result: SDL_AppResult);
}

#[cfg(any(feature = "runtime", test))]
type RawEvent = sdl3_sys::events::SDL_Event;

#[cfg(any(feature = "runtime", test))]
struct Adapter<C: AppMainCallbacks> {
    callbacks: C,
}

#[cfg(any(feature = "runtime", test))]
impl<C: AppMainCallbacks> ErasedCallbacks for Adapter<C> {
    fn init(&mut self, appstate: *mut *mut std::ffi::c_void) -> SDL_AppResult {
        match self.callbacks.init(Init::new()) {
            Ok((state, result)) => {
                // SAFETY: appstate is SDL's out pointer, valid for the call.
                unsafe { *appstate = Box::into_raw(Box::new(state)).cast() };
                result.to_raw()
            }
            Err(_) => SDL_AppResult::FAILURE,
        }
    }

    fn iterate(&mut self, appstate: *mut std::ffi::c_void) -> SDL_AppResult {
        if appstate.is_null() {
            return SDL_AppResult::FAILURE;
        }
        // SAFETY: init stored a Box<C::State> here and SDL hands it back.
        let state = unsafe { &mut *appstate.cast::<C::State>() };
        match self.callbacks.iterate(state) {
            Ok(result) => result.to_raw(),
            Err(error) => {
                eprintln!("rosebed-sdl3: iterate failed: {error}");
                SDL_AppResult::FAILURE
            }
        }
    }

    fn event(&mut self, appstate: *mut std::ffi::c_void, event: &RawEvent) -> SDL_AppResult {
        if appstate.is_null() {
            return SDL_AppResult::FAILURE;
        }
        // SAFETY: init stored a Box<C::State> here and SDL hands it back.
        let state = unsafe { &mut *appstate.cast::<C::State>() };
        match self.callbacks.event(state, Event::from_raw(event)) {
            Ok(result) => result.to_raw(),
            Err(error) => {
                eprintln!("rosebed-sdl3: event failed: {error}");
                SDL_AppResult::FAILURE
            }
        }
    }

    fn quit(&mut self, appstate: *mut std::ffi::c_void, result: SDL_AppResult) {
        if appstate.is_null() {
            self.callbacks.quit(None, AppResult::from_raw(result));
        } else {
            // SAFETY: init stored a Box<C::State> here; taking it back frees it
            // exactly once at shutdown.
            let mut state = unsafe { Box::from_raw(appstate.cast::<C::State>()) };
            self.callbacks.quit(Some(&mut state), AppResult::from_raw(result));
        }
    }
}

#[cfg(feature = "runtime")]
thread_local! {
    static CALLBACKS: std::cell::RefCell<Option<Box<dyn ErasedCallbacks>>> =
        const { std::cell::RefCell::new(None) };
}

/// Runs `callbacks` under SDL's main-callback API.
///
/// This calls `SDL_EnterAppMainCallbacks` and only returns when the app quits.
/// Requires the `runtime` feature and a linked SDL3.
#[cfg(feature = "runtime")]
pub fn run_main_callbacks<C: AppMainCallbacks + 'static>(callbacks: C) -> i32 {
    CALLBACKS.with(|slot| *slot.borrow_mut() = Some(Box::new(Adapter { callbacks })));
    // SAFETY: called from main() as SDL requires; the trampolines are
    // well-formed extern "C" functions.
    unsafe {
        sdl3_sys::main::SDL_EnterAppMainCallbacks(
            0,
            std::ptr::null_mut(),
            Some(trampoline_init),
            Some(trampoline_iterate),
            Some(trampoline_event),
            Some(trampoline_quit),
        )
    }
}

#[cfg(feature = "runtime")]
unsafe extern "C" fn trampoline_init(
    appstate: *mut *mut std::ffi::c_void,
    _argc: std::ffi::c_int,
    _argv: *mut *mut std::ffi::c_char,
) -> SDL_AppResult {
    CALLBACKS.with(|slot| match slot.borrow_mut().as_mut() {
        Some(callbacks) => callbacks.init(appstate),
        None => SDL_AppResult::FAILURE,
    })
}

#[cfg(feature = "runtime")]
unsafe extern "C" fn trampoline_iterate(appstate: *mut std::ffi::c_void) -> SDL_AppResult {
    CALLBACKS.with(|slot| match slot.borrow_mut().as_mut() {
        Some(callbacks) => callbacks.iterate(appstate),
        None => SDL_AppResult::FAILURE,
    })
}

#[cfg(feature = "runtime")]
unsafe extern "C" fn trampoline_event(
    appstate: *mut std::ffi::c_void,
    event: *mut RawEvent,
) -> SDL_AppResult {
    // SAFETY: SDL passes a valid event pointer for the duration of the call.
    let event = unsafe { &*event };
    CALLBACKS.with(|slot| match slot.borrow_mut().as_mut() {
        Some(callbacks) => callbacks.event(appstate, event),
        None => SDL_AppResult::FAILURE,
    })
}

#[cfg(feature = "runtime")]
unsafe extern "C" fn trampoline_quit(
    appstate: *mut std::ffi::c_void,
    result: SDL_AppResult,
) {
    CALLBACKS.with(|slot| {
        if let Some(callbacks) = slot.borrow_mut().as_mut() {
            callbacks.quit(appstate, result);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Mock {
        log: Vec<&'static str>,
    }

    impl AppMainCallbacks for Mock {
        type State = i32;

        fn init(&mut self, _init: Init) -> Result<(i32, AppResult)> {
            self.log.push("init");
            Ok((7, AppResult::Run))
        }

        fn iterate(&mut self, state: &mut i32) -> Result<AppResult> {
            *state += 1;
            self.log.push("iterate");
            Ok(AppResult::Run)
        }

        fn event(&mut self, _state: &mut i32, _event: Event) -> Result<AppResult> {
            self.log.push("event");
            Ok(AppResult::Run)
        }

        fn quit(&mut self, state: Option<&mut i32>, _result: AppResult) {
            if let Some(state) = state {
                assert_eq!(*state, 8);
            }
            self.log.push("quit");
        }
    }

    #[test]
    fn adapter_drives_callbacks_and_state() {
        let mut adapter = Adapter { callbacks: Mock { log: Vec::new() } };
        let mut state: *mut std::ffi::c_void = std::ptr::null_mut();
        assert_eq!(adapter.init(&mut state), SDL_AppResult::CONTINUE);
        assert!(!state.is_null());

        let raw = sdl3_sys::events::SDL_Event::default();
        assert_eq!(adapter.event(state, &raw), SDL_AppResult::CONTINUE);
        assert_eq!(adapter.iterate(state), SDL_AppResult::CONTINUE);
        adapter.quit(state, SDL_AppResult::SUCCESS);
        assert_eq!(adapter.callbacks.log, ["init", "event", "iterate", "quit"]);
    }
}

