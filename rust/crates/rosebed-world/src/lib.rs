//! Rust port of `src/world/World.zig`.
//!
//! `World` is the central in-memory world: chunk storage, block access,
//! lighting hooks, tile-entity bookkeeping, ticking, saving, and random ticks.
//! It is built on the real `rosebed-block`, `rosebed-chunk`, `rosebed-light`,
//! `rosebed-item`, `rosebed-map`, `rosebed-save`, `rosebed-tiles` and
//! `rosebed-worldgen` ports. The remaining modules beside [`world`] are thin
//! adapters or kept shims, each documented with the exact reason it could not
//! be replaced.

pub mod assets_shim;
pub mod behavior_shims;
pub mod generator_shim;
pub mod light_bridge;
pub mod save_adapter;
pub mod stack_shim;
pub mod tile_shims;
pub mod world;
