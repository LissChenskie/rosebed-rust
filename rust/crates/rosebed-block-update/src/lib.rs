//! Rust port of rosebed's `src/world/block_update.zig`.
//!
//! The module keeps the Zig original's structure function for function. The
//! neighbouring world modules it imports (`block.zig`, `Chunk.zig`, `item.zig`,
//! `light.zig`, `portal.zig`, `rail.zig`, `testing.zig`, `World.zig`) are being
//! ported elsewhere in parallel, so this crate carries local shims for exactly
//! the surface `block_update.zig` uses; each shim is marked `PORT-STUB`.

pub mod block_update;
pub mod shims;
