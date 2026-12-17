//! Thin adapter onto the real item registry and the world's stack types.
//!
//! `rosebed-item` is the real port of `src/world/item.zig`, and
//! `rosebed-world`'s `stack_shim` already mirrors `world.Id`/`world.Stack`
//! (`block.zig`) over it. The old local item enum is gone; [`IdExt`] keeps the
//! Zig-style `stack.id.item` access the carried-over tests use.

pub use rosebed_item::item::Item;
pub use rosebed_world::stack_shim::{Id, Stack};

/// Extension mirroring Zig's tagged-union field access `id.item`.
pub trait IdExt {
    fn item(self) -> Item;
}

impl IdExt for Id {
    fn item(self) -> Item {
        match self {
            Id::Item(item) => item,
            Id::Block(block) => panic!("expected an item id, found block {block:?}"),
        }
    }
}
