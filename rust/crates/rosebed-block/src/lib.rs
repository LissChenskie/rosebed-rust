//! Rust port of rosebed's block registry.
//!
//! The main port lives in [`block`] (from `src/world/block.zig`). The remaining
//! modules are minimal local interfaces for subsystems that are not ported yet.

pub mod assets;
pub mod block;
pub mod farming;
pub mod item;
pub mod random_tick;
pub mod world;
