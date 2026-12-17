//! PORT-STUB (kept): the `Id`/`Stack` pair `World.zig` passes around, kept as
//! the shared public type of this crate.
//!
//! `rosebed-block` is the real port of `block.zig` and provides `Block`,
//! `Side`, `Material` and `Def`, all re-used here directly. Its `Id`/`Stack`
//! (which now carry `numeric`, `from_numeric` and `block_meta` themselves)
//! still wrap `rosebed_block::item::Item`, a local stub of `item.zig`, while
//! the world's inventories use the real `rosebed-item` type
//! (`rosebed_item::item::Item`). `rosebed-tiles`' `shims::block` has the same
//! pair over the real item id space, but it lacks those three accessors that
//! many workspace crates call on this type, so re-exporting it would change
//! their API. Keeping these two small wrappers over the real `Block` and
//! `Item` avoids maintaining two item id spaces; everything else comes
//! straight from `rosebed-block`.

use rosebed_block::block::Block;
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

    pub fn numeric(self) -> i16 {
        match self {
            Id::Block(id) => id.id() as i16,
            Id::Item(id) => id.raw() as i16,
        }
    }

    pub fn from_numeric(value: i16) -> Id {
        let raw = value as u16;
        if raw < 256 {
            Id::Block(Block::from_id(raw as u8))
        } else {
            Id::Item(Item::from_raw(raw))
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

    pub fn block_meta(self) -> u8 {
        (self.meta & 0xF) as u8
    }
}
