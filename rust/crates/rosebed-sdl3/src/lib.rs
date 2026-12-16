//! Safe Rust surface over SDL3 for the rosebed port.
//!
//! This crate is the Rust counterpart of the Zig project's `sdl3` package
//! (`zig-sdl3`) as used by `src/`. It wraps the crates.io [`sdl3_sys`]
//! bindings instead of re-declaring `extern "C"` prototypes, and keeps the
//! names close to the Zig call sites (`sdl3.timer.getNanosecondsSinceInit()`
//! becomes [`timer::get_nanoseconds_since_init`], and so on).
//!
//! # Linking model
//!
//! `sdl3-sys` can be built without linking SDL3 (`no-link`), which is what the
//! default feature set does. That keeps `cargo test` runnable on machines that
//! have no SDL3 development libraries: the crate then exposes only the parts
//! that are pure Rust (types, enum conversions, event decoding, date math,
//! framerate capping). Everything that calls into SDL3 is compiled only with
//! the `runtime` feature and is documented as such:
//!
//! ```text
//! cargo test                                   # pure logic, no SDL needed
//! cargo check --no-default-features --features runtime
//! cargo run --no-default-features --features link-pkg-config
//! ```
//!
//! Do not enable `runtime` together with the default `no-link` feature: the
//! wrappers would reference SDL3 symbols that are never linked.
//!
//! # Coverage
//!
//! | zig-sdl3 module | Rust module | Notes |
//! |---|---|---|
//! | `init`, `hints` | [`init`], [`hints`] | init flags, app result, three hints |
//! | `events` | [`events`] | surveyed event variants, decoded from raw `SDL_Event` |
//! | `keycode`, `keyboard` | [`keycode`], [`keyboard`] | key codes, modifier state, text input |
//! | `mouse` | [`mouse`] | buttons, ids, relative mode, cursor visibility |
//! | `gamepad`, `joystick` | [`gamepad`], [`joystick`] | surveyed axes/buttons |
//! | `timer`, `time` | [`timer`], [`time`] | tick counters, epoch time and calendar time |
//! | `video` | [`video`] | window, display mode, GL context |
//! | `surface` | [`surface`] | PNG loading/saving, format conversion, flipping |
//! | `io_stream` | [`iostream`] | const-memory, dynamic-memory and file streams |
//! | `audio` | [`audio`] | audio spec, format, device ids |
//! | `mixer` | [`mixer`] | 3D point math; SDL3_mixer wrappers behind `runtime,mixer` |
//! | `clipboard`, `filesystem`, `openURL` | [`clipboard`], [`filesystem`], [`platform`] | |
//! | `main_callbacks`, `AppResult` | [`main_callbacks`], [`init::AppResult`] | callback trait + runner |
//! | `extras.FramerateCapper` | [`extras`] | pure capper logic, SDL clock behind `runtime` |

pub mod audio;
pub mod clipboard;
pub mod error;
pub mod events;
pub mod extras;
pub mod filesystem;
pub mod gamepad;
pub mod hints;
pub mod init;
pub mod iostream;
pub mod joystick;
pub mod keyboard;
pub mod keycode;
pub mod main_callbacks;
pub mod mixer;
pub mod mouse;
pub mod platform;
pub mod surface;
pub mod time;
pub mod timer;
pub mod video;

pub use error::{Error, Result};
pub use events::Event;
pub use init::{AppResult, Init, InitFlags};

/// Reads the SDL error string into an [`Error`].
#[cfg(feature = "runtime")]
pub(crate) fn last_error() -> Error {
    // SAFETY: SDL_GetError returns a valid NUL-terminated string.
    let message = unsafe { std::ffi::CStr::from_ptr(sdl3_sys::error::SDL_GetError()) };
    Error::Sdl(message.to_string_lossy().into_owned())
}

/// Turns a Rust string into a `CString` for an SDL call.
#[cfg(feature = "runtime")]
pub(crate) fn cstring(text: &str) -> Result<std::ffi::CString> {
    std::ffi::CString::new(text).map_err(|_| Error::NulByte)
}
