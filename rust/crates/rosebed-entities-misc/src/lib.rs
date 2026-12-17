//! Rust port of rosebed's miscellaneous entities.
//!
//! One module per Zig file: [`falling_block`], [`item_entity`],
//! [`lightning`], [`painting`] and [`primed_tnt`].
//!
//! The modules these entities import (`Entity.zig`, `physics.zig`,
//! `World.zig`, `block.zig`, ...) come from their real workspace ports, and
//! `block_update.canPlaceAt` comes from `rosebed-world`'s
//! `behavior_shims::block_update`, which runs against the real `World`.

pub mod falling_block;
pub mod item_entity;
pub mod lightning;
pub mod painting;
pub mod primed_tnt;
pub mod testing;
