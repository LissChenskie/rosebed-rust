//! PORT-STUB: thin adapter for the `Id`/`Stack` pair the tile modules use.
//!
//! `Block` and `Material` are re-used directly from `rosebed-block`, the real
//! port of `block.zig`. Its `Id`/`Stack` wrap `rosebed_block::item::Item`, a
//! local stub of `item.zig`, while the tile modules use the real
//! `rosebed-item` type (`rosebed_item::item::Item`). Keeping these two small
//! wrappers over the real `Block` and `Item` avoids maintaining two item id
//! spaces; everything else comes straight from `rosebed-block`.

pub use rosebed_block::block::{Block, Material};

use rosebed_item::item::Item;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Id {
    Block(Block),
    Item(Item),
}

impl Id {
    pub fn eql(self, other: Id) -> bool {
        self == other
    }

    /// The union's `.block` field: panics when the tag is `item`, like Zig's
    /// checked field access.
    pub fn block(self) -> Block {
        match self {
            Id::Block(id) => id,
            Id::Item(_) => panic!("accessing 'block' field of an Id with the 'item' tag"),
        }
    }

    /// The union's `.item` field: panics when the tag is `block`.
    pub fn item(self) -> Item {
        match self {
            Id::Item(id) => id,
            Id::Block(_) => panic!("accessing 'item' field of an Id with the 'block' tag"),
        }
    }

    pub fn max_stack_size(self) -> u8 {
        match self {
            Id::Block(_) => 64,
            Id::Item(id) => id.max_stack_size(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Stack {
    pub id: Id,
    pub count: u8,
    pub meta: u16,
}

impl Stack {
    pub fn new(id: Id, count: u8) -> Stack {
        Stack {
            id,
            count,
            meta: 0,
        }
    }
}
