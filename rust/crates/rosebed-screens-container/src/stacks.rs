//! Conversions between the tile-entity stacks and the inventory item stack.
//!
//! PORT-STUB: `rosebed-tiles`' chest, dispenser and furnace store
//! `rosebed_tiles::shims::block::Stack`, whose `Id` is that crate's own union
//! over the real `rosebed-block::block::Block` and `rosebed-item::item::Item`,
//! while the screens and `rosebed-inventory` use
//! `rosebed_inventory::inventory::ItemStack`, whose `Id` is the inventory
//! crate's union over the same two types. The two crates do not know each
//! other (and `rosebed-tiles` cannot depend on `rosebed-inventory` without
//! editing that crate), so the tile stacks are re-wrapped here at the screen
//! boundary. Both unions carry the same real block and item ids, so the
//! conversion only rebuilds the wrapper.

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
        block::Id::Block(tile_block) => inventory::Id::Block(tile_block),
        block::Id::Item(tile_item) => inventory::Id::Item(tile_item),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rosebed_tiles::shims::block::{Block, Id};
    use rosebed_tiles::shims::item::Item;

    #[test]
    fn a_tile_stack_keeps_its_id_count_and_meta_across_the_boundary() {
        let converted = from_tile_stack(block::Stack {
            id: Id::Block(Block::planks),
            count: 12,
            meta: 3,
        });
        assert_eq!(inventory::Id::Block(Block::planks), converted.id);
        assert_eq!(12, converted.count);
        assert_eq!(3, converted.meta);

        let converted = from_tile_stack(block::Stack {
            id: Id::Item(Item::diamond),
            count: 1,
            meta: 0,
        });
        assert_eq!(inventory::Id::Item(Item::diamond), converted.id);
    }
}
