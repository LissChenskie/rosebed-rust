//! Rust port of rosebed's dedicated server entry point.
//!
//! Mirrors `src/server/main.zig`: CLI parsing, the tick loop, connection
//! threads and the world setup. The world layers it drives are the ported
//! workspace crates plus `rosebed_server::shims`; [`shims`] keeps only the
//! adapters that have no real API yet, each marked `PORT-STUB`.

#![allow(special_module_name)]

pub mod main;
pub mod shims;
