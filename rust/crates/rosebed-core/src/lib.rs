//! Rust port of rosebed's platform-independent core.
//!
//! rosebed is a Minecraft Beta 1.7.3 rewrite originally written in Zig. This
//! crate starts the incremental port to Rust with the self-contained pieces:
//! the fixed-point math helpers, the Java-compatible RNG and the world
//! generation noise. Every module mirrors the Zig original operation for
//! operation so behavior stays bit-compatible where the original is exact.

pub mod core;
pub mod math;
pub mod net;
pub mod world;
