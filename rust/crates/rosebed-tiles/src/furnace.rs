//! Port of `src/world/furnace.zig`: the furnace tile entity and its cooking
//! loop.

#![allow(non_upper_case_globals)]

use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::nbt::{self, Compound, Tag};

use crate::shims::block::{Block, Id, Material, Stack};
use crate::shims::item::{self, Item};
use crate::tile;

pub const id_key: &[u8] = b"Furnace";
pub const cook_ticks: i16 = 200;
pub const stack_limit: u8 = 64;
pub const slot_count: usize = 3;

pub fn smelting_result(id: Id) -> Option<Stack> {
    match id {
        Id::Block(b) => match b {
            Block::ore_iron => Some(Stack::new(Id::Item(Item::ingot_iron), 1)),
            Block::ore_gold => Some(Stack::new(Id::Item(Item::ingot_gold), 1)),
            Block::ore_diamond => Some(Stack::new(Id::Item(Item::diamond), 1)),
            Block::sand => Some(Stack::new(Id::Block(Block::glass), 1)),
            Block::cobblestone => Some(Stack::new(Id::Block(Block::stone), 1)),
            Block::cactus => Some(Stack {
                meta: item::dye_meta_cactus,
                ..Stack::new(Id::Item(Item::dye), 1)
            }),
            Block::log => Some(Stack {
                meta: item::coal_meta_charcoal,
                ..Stack::new(Id::Item(Item::coal), 1)
            }),
            _ => None,
        },
        Id::Item(i) => match i {
            Item::pork_raw => Some(Stack::new(Id::Item(Item::pork_cooked), 1)),
            Item::fish_raw => Some(Stack::new(Id::Item(Item::fish_cooked), 1)),
            Item::clay_ball => Some(Stack::new(Id::Item(Item::brick), 1)),
            _ => None,
        },
    }
}

pub fn burn_time(maybe_stack: Option<Stack>) -> i16 {
    let Some(stack) = maybe_stack else {
        return 0;
    };
    match stack.id {
        Id::Block(id) => {
            if id.material() == Material::Wood {
                300
            } else if id == Block::sapling {
                100
            } else {
                0
            }
        }
        Id::Item(id) => match id {
            Item::stick => 100,
            Item::coal => 1600,
            _ => 0,
        },
    }
}

fn same_item(a: Stack, b: Stack) -> bool {
    a.id.eql(b.id) && a.meta == b.meta
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Furnace {
    pub input: Option<Stack>,
    pub fuel: Option<Stack>,
    pub output: Option<Stack>,
    pub burn_time: i16,
    pub item_burn_time: i16,
    pub cook_time: i16,
}

impl Furnace {
    pub fn is_burning(&self) -> bool {
        self.burn_time > 0
    }

    pub fn can_smelt(&self) -> bool {
        let Some(input) = self.input else {
            return false;
        };
        let Some(result) = smelting_result(input.id) else {
            return false;
        };
        let Some(output) = self.output else {
            return true;
        };
        if !same_item(output, result) {
            return false;
        }
        if output.count < stack_limit && output.count < output.id.max_stack_size() {
            return true;
        }
        output.count < result.id.max_stack_size()
    }

    pub fn smelt(&mut self) {
        if !self.can_smelt() {
            return;
        }

        let result = smelting_result(self.input.unwrap().id).unwrap();
        match &mut self.output {
            Some(output) => output.count += result.count,
            None => self.output = Some(result),
        }

        let input = self.input.as_mut().unwrap();
        input.count = input.count.saturating_sub(1);
        if self.input.unwrap().count == 0 {
            self.input = None;
        }
    }

    pub fn tick(&mut self) -> bool {
        let was_burning = self.is_burning();
        if self.burn_time > 0 {
            self.burn_time -= 1;
        }

        if self.burn_time == 0 && self.can_smelt() {
            self.item_burn_time = burn_time(self.fuel);
            self.burn_time = self.item_burn_time;
            if self.burn_time > 0 {
                if let Some(fuel) = self.fuel.as_mut() {
                    fuel.count = fuel.count.saturating_sub(1);
                    if fuel.count == 0 {
                        self.fuel = None;
                    }
                }
            }
        }

        if self.is_burning() && self.can_smelt() {
            self.cook_time += 1;
            if self.cook_time == cook_ticks {
                self.cook_time = 0;
                self.smelt();
            }
        } else {
            self.cook_time = 0;
        }

        was_burning != self.is_burning()
    }

    pub fn cook_progress_scaled(&self, span: i32) -> i32 {
        (self.cook_time as i32) * span / cook_ticks as i32
    }

    pub fn burn_time_remaining_scaled(&mut self, span: i32) -> i32 {
        if self.item_burn_time == 0 {
            self.item_burn_time = cook_ticks;
        }
        (self.burn_time as i32) * span / self.item_burn_time as i32
    }

    pub fn slot(&mut self, index: usize) -> &mut Option<Stack> {
        match index {
            0 => &mut self.input,
            1 => &mut self.fuel,
            _ => &mut self.output,
        }
    }
}

pub fn store(pos: BlockPos, state: &Furnace) -> Tag {
    let mut compound = Compound::new();

    tile::header(&mut compound, id_key, pos);
    nbt::put_duped(&mut compound, b"BurnTime", Tag::Short(state.burn_time));
    nbt::put_duped(&mut compound, b"CookTime", Tag::Short(state.cook_time));

    tile::store_items(&mut compound, &[state.input, state.fuel, state.output]);

    Tag::Compound(compound)
}

#[derive(Clone, Debug)]
pub struct Placed {
    pub pos: BlockPos,
    pub state: Furnace,
}

pub fn is_furnace(compound: &Compound) -> bool {
    tile::is_kind(compound, id_key)
}

pub fn load(compound: &Compound) -> Option<Placed> {
    if !is_furnace(compound) {
        return None;
    }

    let mut state = Furnace {
        burn_time: nbt::short_field(compound, b"BurnTime"),
        cook_time: nbt::short_field(compound, b"CookTime"),
        ..Furnace::default()
    };

    let mut slots: [Option<Stack>; slot_count] = [None; slot_count];
    tile::load_items(compound, &mut slots);
    state.input = slots[0];
    state.fuel = slots[1];
    state.output = slots[2];

    state.item_burn_time = burn_time(state.fuel);

    Some(Placed {
        pos: tile::position(compound)?,
        state,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_smelting_list_is_the_one_furnace_recipes_fills_in() {
        assert_eq!(
            Id::Item(Item::ingot_iron),
            smelting_result(Id::Block(Block::ore_iron)).unwrap().id
        );
        assert_eq!(
            Id::Item(Item::ingot_gold),
            smelting_result(Id::Block(Block::ore_gold)).unwrap().id
        );
        assert_eq!(
            Id::Item(Item::diamond),
            smelting_result(Id::Block(Block::ore_diamond)).unwrap().id
        );
        assert_eq!(
            Id::Block(Block::glass),
            smelting_result(Id::Block(Block::sand)).unwrap().id
        );
        assert_eq!(
            Id::Block(Block::stone),
            smelting_result(Id::Block(Block::cobblestone)).unwrap().id
        );
        assert_eq!(
            Id::Item(Item::pork_cooked),
            smelting_result(Id::Item(Item::pork_raw)).unwrap().id
        );
        assert_eq!(
            Id::Item(Item::brick),
            smelting_result(Id::Item(Item::clay_ball)).unwrap().id
        );

        let green = smelting_result(Id::Block(Block::cactus)).unwrap();
        assert_eq!(item::dye_meta_cactus, green.meta);
        let charcoal = smelting_result(Id::Block(Block::log)).unwrap();
        assert_eq!(item::coal_meta_charcoal, charcoal.meta);

        assert_eq!(None, smelting_result(Id::Block(Block::dirt)));
        assert_eq!(None, smelting_result(Id::Item(Item::stick)));
    }

    #[test]
    fn a_lit_furnace_consumes_one_fuel_and_smelts_after_two_hundred_ticks() {
        let mut state = Furnace {
            input: Some(Stack::new(Id::Block(Block::ore_iron), 2)),
            fuel: Some(Stack::new(Id::Item(Item::coal), 1)),
            ..Furnace::default()
        };

        assert!(state.tick());
        assert!(state.is_burning());
        assert_eq!(None, state.fuel);
        assert_eq!(1600, state.item_burn_time);

        for _ in 0..199 {
            assert!(!state.tick());
        }
        assert_eq!(1, state.output.unwrap().count);
        assert_eq!(Id::Item(Item::ingot_iron), state.output.unwrap().id);
        assert_eq!(1, state.input.unwrap().count);
        assert_eq!(0, state.cook_time);
    }

    #[test]
    fn the_fire_goes_out_when_its_fuel_runs_down_and_cooking_restarts() {
        let mut state = Furnace {
            input: Some(Stack::new(Id::Block(Block::ore_iron), 1)),
            fuel: Some(Stack::new(Id::Item(Item::stick), 1)),
            ..Furnace::default()
        };

        let _ = state.tick();
        assert_eq!(100, state.burn_time);
        for _ in 0..99 {
            let _ = state.tick();
        }

        assert!(state.tick());
        assert!(!state.is_burning());
        assert_eq!(0, state.cook_time);
        assert_eq!(None, state.output);
    }

    #[test]
    fn smelting_stops_once_the_output_slot_is_full_or_holds_something_else() {
        let full = Furnace {
            input: Some(Stack::new(Id::Block(Block::sand), 8)),
            output: Some(Stack::new(Id::Block(Block::glass), 64)),
            ..Furnace::default()
        };
        assert!(!full.can_smelt());

        let mismatched = Furnace {
            input: Some(Stack::new(Id::Block(Block::sand), 8)),
            output: Some(Stack::new(Id::Block(Block::stone), 1)),
            ..Furnace::default()
        };
        assert!(!mismatched.can_smelt());

        let mut stacking = Furnace {
            input: Some(Stack::new(Id::Block(Block::sand), 8)),
            output: Some(Stack::new(Id::Block(Block::glass), 63)),
            ..Furnace::default()
        };
        assert!(stacking.can_smelt());
        stacking.smelt();
        assert_eq!(64, stacking.output.unwrap().count);
        assert_eq!(7, stacking.input.unwrap().count);
    }

    #[test]
    fn a_furnace_survives_a_round_trip_through_its_tile_entity_compound() {
        let original = Furnace {
            input: Some(Stack::new(Id::Block(Block::ore_gold), 12)),
            fuel: Some(Stack::new(Id::Item(Item::coal), 3)),
            output: Some(Stack {
                meta: item::dye_meta_cactus,
                ..Stack::new(Id::Item(Item::dye), 5)
            }),
            burn_time: 640,
            item_burn_time: 1600,
            cook_time: 37,
        };

        let tag = store(BlockPos::new(10, 64, -3), &original);

        let Tag::Compound(compound) = &tag else {
            panic!("expected a compound tag");
        };
        let loaded = load(compound).unwrap();
        assert_eq!(BlockPos::new(10, 64, -3), loaded.pos);
        assert_eq!(original, loaded.state);
    }

    #[test]
    fn a_tile_entity_of_another_kind_is_not_read_as_a_furnace() {
        let mut tag = store(BlockPos::new(1, 2, 3), &Furnace::default());

        let Tag::Compound(compound) = &mut tag else {
            panic!("expected a compound tag");
        };
        let Some(Tag::String(stored)) = compound.get_mut(b"id".as_slice()) else {
            panic!("expected an id string");
        };
        *stored = b"Chest".to_vec();

        assert!(!is_furnace(compound));
        assert!(load(compound).is_none());
    }
}
