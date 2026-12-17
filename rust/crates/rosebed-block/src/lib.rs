//! Rust port of rosebed's block registry.
//!
//! The main port lives in [`block`] (from `src/world/block.zig`). The remaining
//! modules are minimal local interfaces for subsystems whose real ports live
//! behind a dependency cycle or a separate world shim, so they cannot be wired
//! in here; each module documents its exact reason.

pub mod assets;
pub mod block;
pub mod farming;
pub mod item;
pub mod random_tick;
pub mod world;
