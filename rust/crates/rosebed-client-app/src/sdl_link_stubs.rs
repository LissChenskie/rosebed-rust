//! Test-only stubs for the SDL3 symbols the `rosebed-sdl3` runtime wrappers
//! reference.
//!
//! The app enables `rosebed-sdl3`'s `runtime` feature, but this machine has no
//! SDL3 library to link against, so `sdl3-sys` is built with `no-link` and the
//! extern declarations stay unresolved. Drop glue for `Window`, `Gamepad`, GL
//! `Context`, `Surface` and `IOStream`, plus `last_error` and `time::from_sdl`,
//! end up in the test binary; these stubs satisfy the linker.
//!
//! The tests never create a window, gamepad, GL context, surface or stream, so
//! none of these is ever called. They exist only in test builds.

use std::ffi::{c_char, c_void};

#[unsafe(no_mangle)]
extern "C" fn SDL_GetError() -> *const c_char {
    c"SDL3 is not linked in tests".as_ptr()
}

#[unsafe(no_mangle)]
extern "C" fn SDL_TimeToDateTime(_ticks: i64, _dt: *mut c_void, _local: bool) -> bool {
    false
}

#[unsafe(no_mangle)]
extern "C" fn SDL_CloseIO(_context: *mut c_void) -> bool {
    true
}

#[unsafe(no_mangle)]
extern "C" fn SDL_DestroyWindow(_window: *mut c_void) {}

#[unsafe(no_mangle)]
extern "C" fn SDL_CloseGamepad(_gamepad: *mut c_void) {}

#[unsafe(no_mangle)]
extern "C" fn SDL_GL_DestroyContext(_context: *mut c_void) -> bool {
    true
}

#[unsafe(no_mangle)]
extern "C" fn SDL_DestroySurface(_surface: *mut c_void) {}
