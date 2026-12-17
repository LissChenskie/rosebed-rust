//! Conversions between the tile-entity stacks and the inventory item stack.
//!
//! PORT-STUB: `rosebed-tiles`' chest, dispenser and furnace store
//! `rosebed_tiles::shims::block::Stack`, whose `Id` is that crate's own union
//! over the real `rosebed-block::block::Block` and `rosebed-item::item::Item`,
//! while the screens and `rosebed-inventory` use
//! `rosebed_inventory::inventory::ItemStack`, whose `Id` is the inventory
//! crate's union over the same two types. The two crates do not know each
//! other (and `rosebed-tiles` cannot depend on `rosebed-inventory` without
//! editing that crate), so the tile stacks are converted here at the screen
//! boundary. Block and item ids line up one to one.

use rosebed_inventory::inventory::{self, ItemStack};
use rosebed_tiles::shims::block;

pub fn from_tile_stack(stack: block::Stack) -> ItemStack {
    ItemStack {
        id: from_tile_id(stack.id),
        count: stack.count,
        meta: stack.meta,
    }
}

fn from_tile_id(id: block::Id) -> inventory::Id {
    match id {
        block::Id::Block(tile_block) => {
            inventory::Id::Block(inventory::Block::from_id(tile_block.id()))
        }
        block::Id::Item(tile_item) => {
            inventory::Id::Item(inventory::Item::from_raw(tile_item.raw()))
        }
    }
}
