//! Rust port of rosebed's tile-entity modules.
//!
//! Each module mirrors one Zig file from `src/world/`: [`tile`] (`tile.zig`),
//! [`chest`], [`sign`], [`furnace`], [`dispenser`], [`jukebox`] and [`note`].
//!
//! Dependencies that are not ported yet are stood in for by [`shims`], which
//! covers only the surface these seven modules use. `Block`/`Material` and
//! `Item` come from the real `rosebed-block` and `rosebed-item` ports, and
//! note sounds from `rosebed-assets`; `shims` keeps thin adapters for
//! `Id`/`Stack`, the `World` API and the flat test world (the latter two
//! because `rosebed-world` depends on `rosebed-save`, which depends on this
//! crate, so depending back would be a cycle).

pub mod chest;
pub mod dispenser;
pub mod furnace;
pub mod jukebox;
pub mod note;
pub mod shims;
pub mod sign;
pub mod tile;
