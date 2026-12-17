//! Rust port of rosebed's piston and rail logic.
//!
//! [`piston`] mirrors `src/world/piston.zig` and [`rail`] mirrors
//! `src/world/rail.zig` operation for operation. The `*_shim` modules are local
//! `PORT-STUB` extractions of the not-yet-ported `block.zig`, `Chunk.zig`,
//! `World.zig`, `redstone.zig`, `tile.zig` and `testing.zig` pieces that the
//! two modules depend on; they keep this crate standalone while those ports
//! are done in parallel elsewhere. [`assets_shim`] is instead a thin adapter
//! over the generated `rosebed-assets` registry.

pub mod piston;
pub mod rail;

pub mod assets_shim;
pub mod block_shim;
pub mod chunk_shim;
pub mod redstone_shim;
pub mod testing_shim;
pub mod tile_shim;
pub mod world_shim;
