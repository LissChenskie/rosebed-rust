//! Rust port of rosebed's tile-entity modules.
//!
//! Each module mirrors one Zig file from `src/world/`: [`tile`] (`tile.zig`),
//! [`chest`], [`sign`], [`furnace`], [`dispenser`], [`jukebox`] and [`note`].
//!
//! Dependencies that are not ported yet (block, item, the generated assets
//! table, the `World` API and the flat test world) are stood in for by
//! [`shims`], which covers only the surface these seven modules use.

pub mod chest;
pub mod dispenser;
pub mod furnace;
pub mod jukebox;
pub mod note;
pub mod shims;
pub mod sign;
pub mod tile;
