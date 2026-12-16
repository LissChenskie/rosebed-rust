//! Rust port of `src/client/main.zig`, the SDL3 main-callback entry point.
//!
//! The Zig file is a thin shim: SDL3 calls `init`, `iterate`, `event` and
//! `quit`, and every one of them forwards to `app.zig`. Neither `app.zig` nor
//! the external `sdl3` binding is ported yet, so [`shims`] carries the smallest
//! local stand-ins for exactly the surface this file uses, each marked
//! `PORT-STUB:`.

// `src/main.rs` is the port of `src/client/main.zig` and is included as a
// library module, not as a binary target (`autobins = false` in Cargo.toml).
#![allow(special_module_name)]

pub mod main;
pub mod shims;
