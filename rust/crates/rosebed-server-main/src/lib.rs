//! Rust port of rosebed's dedicated server entry point.
//!
//! Mirrors `src/server/main.zig`: CLI parsing, the tick loop, connection
//! threads and the world setup. The game and world layers the server drives are
//! not ported yet (other crates are being ported in parallel), so [`shims`]
//! provides the smallest faithful local stand-ins for exactly the API surface
//! `main.zig` touches, each marked `PORT-STUB`.

#![allow(special_module_name)]

pub mod main;
pub mod shims;
