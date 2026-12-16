//! Rust port of `src/world/World.zig`.
//!
//! `World` is the central in-memory world: chunk storage, block access,
//! lighting hooks, tile-entity bookkeeping, ticking, saving, and random ticks.
//! The modules beside [`world`] are small local shims for the parts of the
//! world that have not been ported yet (each one is marked `PORT-STUB` with the
//! real Zig file it stands in for).

pub mod assets_shim;
pub mod behavior_shims;
pub mod biome_shim;
pub mod block_shim;
pub mod chunk_shim;
pub mod generator_shim;
pub mod item_shim;
pub mod light_shim;
pub mod map_shim;
pub mod save_shim;
pub mod tile_shims;
pub mod world;
