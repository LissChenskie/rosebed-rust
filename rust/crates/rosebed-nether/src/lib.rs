//! Rust port of rosebed's nether pieces.
//!
//! Mirrors `src/world/portal.zig` and `src/world/gen/NetherGenerator.zig`
//! operation for operation. Dependencies that are real workspace ports
//! (`rosebed-block`, `rosebed-chunk`, `rosebed-worldgen`) are used directly;
//! the ones still bound to local shim types, or unreachable because of a
//! dependency cycle, are covered by the minimal local shims in [`shim`], each
//! documented with its reason.

pub mod nether_generator;
pub mod portal;
pub mod shim;
