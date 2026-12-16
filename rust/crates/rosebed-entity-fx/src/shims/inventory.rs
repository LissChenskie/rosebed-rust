// PORT-STUB: `src/game/Inventory.zig` - only the item-stack surface that
// `PickupFx` captures from an `ItemEntity`.
#![allow(dead_code)]

use crate::shims::item::Item;
use crate::shims::world::Block;

/// PORT-STUB: `world.block.Id`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ItemId {
    Block(Block),
    Item(Item),
}

/// PORT-STUB: `world.block.Stack` (`Inventory.ItemStack`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ItemStack {
    pub id: ItemId,
    pub count: u8,
    pub meta: u16,
}
