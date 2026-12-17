//! Thin adapter onto the real `rosebed-world` port.
//!
//! `World` and `Difficulty` come straight from `rosebed-world`, which is built
//! on the real `rosebed-block`, `rosebed-chunk` and `rosebed-light` crates.
//! Only the drop-table item/stack ids (see [`crate::shims::item`]) and the
//! core NBT module are re-exported here to keep the monster files' imports
//! short.

pub use rosebed_core::world::block_pos;
pub use rosebed_core::world::java_random;
pub use rosebed_core::world::nbt;
pub use rosebed_world::world::{Difficulty, SoundSink, World};

pub use crate::shims::item::{Id, IdExt, Item, Stack};
