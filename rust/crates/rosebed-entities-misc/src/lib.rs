//! Rust port of rosebed's miscellaneous entities.
//!
//! One module per Zig file: [`falling_block`], [`item_entity`],
//! [`lightning`], [`painting`] and [`primed_tnt`].
//!
//! The modules these entities import (`Entity.zig`, `physics.zig`,
//! `World.zig`, `block.zig`, ...) come from their real workspace ports. The
//! one remaining local stand-in is [`shim::block_update`], kept because
//! `rosebed-block-update` is still built on its own shim types; it is marked
//! `// PORT-STUB:` with the reason.

pub mod falling_block;
pub mod item_entity;
pub mod lightning;
pub mod painting;
pub mod primed_tnt;
pub mod shim;
pub mod testing;
