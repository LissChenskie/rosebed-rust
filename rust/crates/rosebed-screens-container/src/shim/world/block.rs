//! PORT-STUB: stands in for the `Block`, `Id` and `Stack` parts of
//! `src/world/block.zig`.
//!
//! Block ids are a `u8` newtype like the real `Block` enum: any backing id is
//! valid. No named blocks are needed by the container screens, and the
//! display-name and damage tables are not ported.

#![allow(non_upper_case_globals)]

use crate::shim::world::item::Item;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Block(pub u8);

impl Block {
    pub const air: Block = Block(0);

    pub fn display_name(self, _metadata: u8) -> &'static str {
        // PORT-STUB: block names live in the not-yet-ported block.zig.
        ""
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Id {
    Block(Block),
    Item(Item),
}

impl Default for Id {
    fn default() -> Self {
        Id::Block(Block::air)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Stack {
    pub id: Id,
    pub count: u8,
    pub meta: u16,
}

impl Stack {
    pub fn display_name(self) -> String {
        match self.id {
            Id::Block(id) => id.display_name(self.block_meta()).to_string(),
            Id::Item(id) => id.display_name(self.meta).to_string(),
        }
    }

    pub fn block_meta(self) -> u8 {
        (self.meta & 0xF) as u8
    }

    pub fn max_damage(self) -> u16 {
        match self.id {
            Id::Block(_) => 0,
            Id::Item(id) => id.max_damage(),
        }
    }

    pub fn is_damaged(self) -> bool {
        self.max_damage() > 0 && self.meta > 0
    }

    pub fn damage(&mut self, amount: u16) {
        if self.max_damage() == 0 {
            return;
        }
        self.meta += amount;
        if self.meta <= self.max_damage() {
            return;
        }
        self.count = self.count.saturating_sub(1);
        self.meta = 0;
    }
}
