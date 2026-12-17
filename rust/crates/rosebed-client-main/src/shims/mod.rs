//! The `app.zig` surface `src/client/main.zig` forwards to.
//!
//! `sdl3` is no longer shimmed: the SDL types come from the real
//! [`rosebed_sdl3`] port of the zig-sdl3 binding. `app` keeps a local trait
//! (marked `PORT-STUB` with the exact reason) because this crate does not link
//! the app tree; see [`app`].

pub mod app;
