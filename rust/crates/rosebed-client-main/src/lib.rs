//! Rust port of `src/client/main.zig`, the SDL3 main-callback entry point.
//!
//! The Zig file is a thin shim: SDL3 calls `init`, `iterate`, `event` and
//! `quit`, and every one of them forwards to `app.zig`. The SDL types come
//! from the real `rosebed-sdl3` port; `app.zig` is still behind a trait
//! because its real port cannot be linked from this crate yet (see
//! [`shims::app`]).

// `src/main.rs` is the port of `src/client/main.zig` and is included as a
// library module, not as a binary target (`autobins = false` in Cargo.toml).
#![allow(special_module_name)]

pub mod main;
pub mod shims;
