//! Rust port of rosebed's nether pieces.
//!
//! Mirrors `src/world/portal.zig` and `src/world/gen/NetherGenerator.zig`
//! operation for operation. Dependencies that other crates are still porting
//! are covered by the minimal local shims in [`shim`], each extracted from the
//! matching Zig source and marked `PORT-STUB`.

pub mod nether_generator;
pub mod portal;
pub mod shim;
