//! PORT-STUB: stands in for `src/world/item.zig`.
//!
//! Only `Fill` (the bucket contents `block_update.zig` returns and consumes)
//! and the handful of item ids its drop table can produce are extracted. The
//! item registry, tools, food and the rest of `item.zig` are not needed here.

#![allow(non_upper_case_globals)]

use crate::shims::block::Block;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Item(pub u16);

impl Item {
    // Ids from the `Item = enum(u16)` in `item.zig`.
    pub const seeds: Item = Item(295);
    pub const wheat: Item = Item(296);
    pub const sign: Item = Item(323);
    pub const door_wood: Item = Item(324);
    pub const door_iron: Item = Item(330);
    pub const redstone: Item = Item(331);
    pub const bed: Item = Item(355);
    pub const repeater: Item = Item(356);

    pub fn from_u16(value: u16) -> Item {
        Item(value)
    }

    pub fn numeric(self) -> u16 {
        self.0
    }

    pub fn max_stack_size(self) -> u8 {
        // PORT-STUB: the real table has per-item limits; nothing in
        // `block_update.zig` distinguishes them.
        64
    }
}

/// `item.Fill`: what a bucket holds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fill {
    Empty,
    Water,
    Lava,
    Milk,
}

impl Fill {
    pub fn poured(self) -> Option<Block> {
        match self {
            Fill::Water => Some(Block::flowing_water),
            Fill::Lava => Some(Block::flowing_lava),
            Fill::Empty | Fill::Milk => None,
        }
    }
}
