//! Rust port of rosebed's piston and rail logic.
//!
//! [`piston`] mirrors `src/world/piston.zig` and [`rail`] mirrors
//! `src/world/rail.zig` operation for operation. [`assets_shim`],
//! [`block_shim`], [`chunk_shim`] and [`tile_shim`] are thin adapters over the
//! already-ported `rosebed-assets`, `rosebed-block`, `rosebed-chunk` and
//! `rosebed-tiles` crates. [`world_shim`], [`redstone_shim`] and
//! [`testing_shim`] are local extractions of the pieces of `World.zig`,
//! `redstone.zig` and `testing.zig` these modules drive, because the full
//! ports elsewhere are typed to their own `World` representations
//! (`rosebed-redstone` drives a wrapper over `rosebed-world::World`, and
//! `rosebed-world` itself depends on this crate).

pub mod piston;
pub mod rail;

pub mod assets_shim;
pub mod block_shim;
pub mod chunk_shim;
pub mod redstone_shim;
pub mod testing_shim;
pub mod tile_shim;
pub mod world_shim;
