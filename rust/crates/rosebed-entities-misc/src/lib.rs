//! Rust port of rosebed's miscellaneous entities.
//!
//! One module per Zig file: [`falling_block`], [`item_entity`],
//! [`lightning`], [`painting`] and [`primed_tnt`].
//!
//! The modules these entities import (`Entity.zig`, `physics.zig`,
//! `World.zig`, `block.zig`, ...) are being ported in parallel, so [`shim`]
//! carries the smallest local stand-ins covering exactly the pieces they use,
//! each marked `// PORT-STUB:`.

pub mod falling_block;
pub mod item_entity;
pub mod lightning;
pub mod painting;
pub mod primed_tnt;
pub mod shim;
