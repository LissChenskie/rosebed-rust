//! Port of `src/world/dispenser.zig`: the dispenser tile entity.

#![allow(non_upper_case_globals)]

use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::java_random::JavaRandom;
use rosebed_core::world::nbt::{Compound, Tag};

use crate::shims::block::Stack;
use crate::tile;

pub const id_key: &[u8] = b"Trap";
pub const stack_limit: u8 = 64;
pub const slot_count: usize = 9;
pub const rows: usize = 3;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dispenser {
    pub items: [Option<Stack>; slot_count],
}

impl Default for Dispenser {
    fn default() -> Self {
        Dispenser {
            items: [None; slot_count],
        }
    }
}

impl Dispenser {
    pub fn slot(&mut self, index: usize) -> &mut Option<Stack> {
        &mut self.items[index]
    }

    pub fn is_empty(&self) -> bool {
        self.items.iter().all(Option::is_none)
    }

    pub fn take_random_stack(&mut self, rand: &mut JavaRandom) -> Option<Stack> {
        let mut chosen: Option<usize> = None;
        let mut seen: i32 = 1;

        for (index, maybe_stack) in self.items.iter().enumerate() {
            if maybe_stack.is_none() {
                continue;
            }
            let roll = rand.next_int_bound(seen);
            seen += 1;
            if roll == 0 {
                chosen = Some(index);
            }
        }

        let index = chosen?;
        let held = &mut self.items[index];
        let mut one = held.unwrap();
        one.count = 1;
        if held.unwrap().count <= 1 {
            *held = None;
        } else {
            held.as_mut().unwrap().count -= 1;
        }
        Some(one)
    }
}

pub fn store(pos: BlockPos, state: &Dispenser) -> Tag {
    let mut compound = Compound::new();

    tile::header(&mut compound, id_key, pos);

    tile::store_items(&mut compound, &state.items);

    Tag::Compound(compound)
}

#[derive(Clone, Debug)]
pub struct Placed {
    pub pos: BlockPos,
    pub state: Dispenser,
}

pub fn is_dispenser(compound: &Compound) -> bool {
    tile::is_kind(compound, id_key)
}

pub fn load(compound: &Compound) -> Option<Placed> {
    if !is_dispenser(compound) {
        return None;
    }

    let mut state = Dispenser::default();

    tile::load_items(compound, &mut state.items);

    Some(Placed {
        pos: tile::position(compound)?,
        state,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shims::block::{Block, Id};
    use crate::shims::item::Item;

    #[test]
    fn taking_a_stack_peels_one_item_off_and_empties_the_slot_on_the_last_one() {
        let mut rand = JavaRandom::new(0);
        let mut state = Dispenser::default();
        *state.slot(4) = Some(Stack {
            meta: 7,
            ..Stack::new(Id::Item(Item::arrow), 2)
        });

        let first = state.take_random_stack(&mut rand).unwrap();
        assert_eq!(Item::arrow, first.id.item());
        assert_eq!(1, first.count);
        assert_eq!(7, first.meta);
        assert_eq!(1, state.items[4].unwrap().count);

        let second = state.take_random_stack(&mut rand).unwrap();
        assert_eq!(1, second.count);
        assert!(state.items[4].is_none());
        assert!(state.is_empty());
    }

    #[test]
    fn every_filled_slot_is_reachable_and_empty_ones_are_never_picked() {
        let mut state = Dispenser::default();
        *state.slot(0) = Some(Stack::new(Id::Block(Block::stone), 64));
        *state.slot(5) = Some(Stack::new(Id::Block(Block::dirt), 64));
        *state.slot(8) = Some(Stack::new(Id::Block(Block::sand), 64));

        let mut seen: [bool; 3] = [false; 3];
        for seed in 0..64 {
            let mut rand = JavaRandom::new(seed);
            let mut copy = state.clone();
            let taken = copy.take_random_stack(&mut rand).unwrap();
            match taken.id.block() {
                Block::stone => seen[0] = true,
                Block::dirt => seen[1] = true,
                Block::sand => seen[2] = true,
                _ => panic!("unexpected block"),
            }
        }

        assert!(seen[0] && seen[1] && seen[2]);
    }

    #[test]
    fn a_dispenser_survives_a_round_trip_through_its_tile_entity_compound() {
        let mut original = Dispenser::default();
        *original.slot(0) = Some(Stack::new(Id::Item(Item::arrow), 32));
        *original.slot(4) = Some(Stack::new(Id::Block(Block::cobblestone), 12));
        *original.slot(8) = Some(Stack {
            id: Id::Item(Item::pickaxe_iron),
            count: 1,
            meta: 47,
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
    fn a_tile_entity_of_another_kind_is_not_read_as_a_dispenser() {
        let mut tag = store(BlockPos::new(1, 2, 3), &Dispenser::default());

        let Tag::Compound(compound) = &mut tag else {
            panic!("expected a compound tag");
        };
        let Some(Tag::String(stored)) = compound.get_mut(b"id".as_slice()) else {
            panic!("expected an id string");
        };
        *stored = b"Chest".to_vec();

        assert!(!is_dispenser(compound));
        assert!(load(compound).is_none());
    }
}
