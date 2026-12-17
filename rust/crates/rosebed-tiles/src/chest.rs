//! Port of `src/world/chest.zig`: the chest tile entity.

#![allow(non_upper_case_globals)]

use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::nbt::{Compound, Tag};

use crate::shims::block::Stack;
use crate::tile;

pub const id_key: &[u8] = b"Chest";
pub const stack_limit: u8 = 64;
pub const slot_count: usize = 27;
pub const rows: usize = 3;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chest {
    pub items: [Option<Stack>; slot_count],
}

impl Default for Chest {
    fn default() -> Self {
        Chest {
            items: [None; slot_count],
        }
    }
}

impl Chest {
    pub fn slot(&mut self, index: usize) -> &mut Option<Stack> {
        &mut self.items[index]
    }

    pub fn is_empty(&self) -> bool {
        self.items.iter().all(Option::is_none)
    }
}

pub fn store(pos: BlockPos, state: &Chest) -> Tag {
    let mut compound = Compound::new();

    tile::header(&mut compound, id_key, pos);

    tile::store_items(&mut compound, &state.items);

    Tag::Compound(compound)
}

#[derive(Clone, Debug)]
pub struct Placed {
    pub pos: BlockPos,
    pub state: Chest,
}

pub fn is_chest(compound: &Compound) -> bool {
    tile::is_kind(compound, id_key)
}

pub fn load(compound: &Compound) -> Option<Placed> {
    if !is_chest(compound) {
        return None;
    }

    let mut state = Chest::default();

    tile::load_items(compound, &mut state.items);

    Some(Placed {
        pos: tile::position(compound)?,
        state,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shims::block::{Block, Id, Stack};
    use rosebed_item::item::Item;

    #[test]
    fn a_chest_survives_a_round_trip_through_its_tile_entity_compound() {
        let mut original = Chest::default();
        *original.slot(0) = Some(Stack {
            id: Id::Block(Block::planks),
            count: 32,
            meta: 0,
        });
        *original.slot(13) = Some(Stack {
            id: Id::Item(Item::pickaxe_iron),
            count: 1,
            meta: 47,
        });
        *original.slot(26) = Some(Stack {
            id: Id::Item(Item::diamond),
            count: 5,
            meta: 0,
        });

        let tag = store(BlockPos::new(-18, 40, 7), &original);

        let Tag::Compound(compound) = &tag else {
            panic!("expected a compound tag");
        };
        let Some(Tag::List(items)) = compound.get(b"Items".as_slice()) else {
            panic!("expected an Items list");
        };
        assert_eq!(3, items.items.len());

        let loaded = load(compound).unwrap();
        assert_eq!(BlockPos::new(-18, 40, 7), loaded.pos);
        assert_eq!(original, loaded.state);
    }

    #[test]
    fn a_tile_entity_of_another_kind_is_not_read_as_a_chest() {
        let mut tag = store(BlockPos::new(1, 2, 3), &Chest::default());

        let Tag::Compound(compound) = &mut tag else {
            panic!("expected a compound tag");
        };
        let Some(Tag::String(stored)) = compound.get_mut(b"id".as_slice()) else {
            panic!("expected an id string");
        };
        *stored = b"Furnace".to_vec();

        assert!(!is_chest(compound));
        assert!(load(compound).is_none());
    }
}
