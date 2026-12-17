//! The `app.zig` surface `src/client/main.zig` forwards to.
//!
//! `sdl3` is no longer shimmed: the SDL types come from the real
//! [`rosebed_sdl3`] port of the zig-sdl3 binding. `app` keeps a local trait
//! because the real app port cannot be linked from this crate yet; see
//! [`app`] for the reasons.

pub mod app;
