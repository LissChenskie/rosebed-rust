//! PORT-STUB (kept): tile-entity states used by [`World`](crate::world::World),
//! re-using the real `rosebed-tiles` ports wherever their shims match.
//!
//! `rosebed-tiles` is the real port of `tile.zig`, `chest.zig`, `sign.zig`,
//! `furnace.zig`, `dispenser.zig`, `jukebox.zig` and `note.zig`, and it is
//! already in the dependency graph through `rosebed-save`. Its stack-free
//! modules are re-used here: [`sign`] in full, the state/NBT half of
//! [`jukebox`] and [`note`] (the rest of those modules is typed to
//! `rosebed-tiles`' own `World` shim), and `tile`'s header/kind/position
//! helpers.
//!
//! What stays local, and why:
//!
//! - [`chest`], [`dispenser`], [`furnace`] and the `Items` codec in [`tile`]
//!   hold [`crate::stack_shim::Stack`], while `rosebed-tiles` types the same
//!   containers with its own `shims::block::Stack`. `stack_shim` is the public
//!   pair a dozen workspace crates consume, with `numeric`/`from_numeric`/
//!   `block_meta` accessors the tiles shim does not expose, so swapping it
//!   would change their API.
//! - [`mob_spawner`] is the canonical state type re-exported by
//!   `rosebed-mobs`, which depends on this crate; its real ticker therefore
//!   cannot be pulled back in here without a cycle.
//! - [`piston`]'s real port (`rosebed-piston-rail`) is typed to that crate's
//!   own block and world shims rather than `rosebed_block::block::Block`.
//!
//! `furnace::Furnace::tick` is the real cooking loop, since
//! `World.tickFurnaces` is tested directly.

#![allow(non_upper_case_globals)]

use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::java_random::JavaRandom;
use rosebed_core::world::nbt::{self, Compound, List, Tag, TagId};

use rosebed_block::block::{Block, Material};
use crate::stack_shim::{Id, Stack};
use rosebed_item::item::Item;

// ---------------------------------------------------------------------------
// tile.zig
// ---------------------------------------------------------------------------

pub mod tile {
    use super::*;

    // The shared header/kind/position helpers come from the real port.
    pub use rosebed_tiles::tile::{header, is_kind, position};

    fn stored_id(stack: Stack) -> i16 {
        match stack.id {
            Id::Block(id) => id.id() as i16,
            Id::Item(id) => id.raw() as i16,
        }
    }

    fn store_stack(index: u8, stack: Stack) -> Tag {
        let mut compound = Compound::new();
        nbt::put_duped(&mut compound, b"Slot", Tag::Byte(index as i8));
        nbt::put_duped(&mut compound, b"id", Tag::Short(stored_id(stack)));
        nbt::put_duped(&mut compound, b"Count", Tag::Byte(stack.count as i8));
        nbt::put_duped(&mut compound, b"Damage", Tag::Short(stack.meta as i16));
        Tag::Compound(compound)
    }

    pub fn store_items(compound: &mut Compound, slots: &[Option<Stack>]) {
        let mut items = Vec::new();
        for (index, maybe_stack) in slots.iter().enumerate() {
            let Some(stack) = maybe_stack else { continue };
            items.push(store_stack(index as u8, *stack));
        }
        nbt::put_duped(
            compound,
            b"Items",
            Tag::List(List {
                element_type: TagId::Compound,
                items,
            }),
        );
    }

    fn load_stack(compound: &Compound) -> Option<Stack> {
        let raw = nbt::short_field(compound, b"id") as u16;
        let count = match compound.get(b"Count".as_slice()) {
            Some(Tag::Byte(value)) => *value as u8,
            _ => return None,
        };
        if count == 0 {
            return None;
        }
        let id = if raw < 256 {
            Id::Block(Block::from_id(raw as u8))
        } else {
            Id::Item(Item::from_raw(raw))
        };
        Some(Stack {
            id,
            count,
            meta: nbt::short_field(compound, b"Damage") as u16,
        })
    }

    pub fn load_items(compound: &Compound, slots: &mut [Option<Stack>]) {
        let Some(Tag::List(list)) = compound.get(b"Items".as_slice()) else {
            return;
        };
        for entry in &list.items {
            let Tag::Compound(slot_compound) = entry else {
                continue;
            };
            let index = match slot_compound.get(b"Slot".as_slice()) {
                Some(Tag::Byte(value)) => *value as u8,
                _ => continue,
            };
            if index as usize >= slots.len() {
                continue;
            }
            slots[index as usize] = load_stack(slot_compound);
        }
    }
}

// ---------------------------------------------------------------------------
// furnace.zig
// ---------------------------------------------------------------------------

pub mod furnace {
    use super::*;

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
                    meta: rosebed_item::item::DYE_META_CACTUS,
                    ..Stack::new(Id::Item(Item::dye), 1)
                }),
                Block::log => Some(Stack {
                    meta: rosebed_item::item::COAL_META_CHARCOAL,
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
        let Some(stack) = maybe_stack else { return 0 };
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

    #[derive(Clone, Copy, Debug, Default, PartialEq)]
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
            let Some(input) = self.input else { return false };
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

    #[derive(Clone, Copy, Debug)]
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
        let mut slots: [Option<Stack>; slot_count] = [None; slot_count];
        tile::load_items(compound, &mut slots);
        let mut state = Furnace {
            burn_time: nbt::short_field(compound, b"BurnTime"),
            cook_time: nbt::short_field(compound, b"CookTime"),
            input: slots[0],
            fuel: slots[1],
            output: slots[2],
            item_burn_time: 0,
        };
        state.item_burn_time = burn_time(state.fuel);
        Some(Placed {
            pos: tile::position(compound)?,
            state,
        })
    }
}

// ---------------------------------------------------------------------------
// chest.zig
// ---------------------------------------------------------------------------

pub mod chest {
    use super::*;

    pub const id_key: &[u8] = b"Chest";
    pub const stack_limit: u8 = 64;
    pub const slot_count: usize = 27;
    pub const rows: usize = 3;

    #[derive(Clone, Debug, Default, PartialEq)]
    pub struct Chest {
        pub items: [Option<Stack>; slot_count],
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
}

// ---------------------------------------------------------------------------
// sign.zig
// ---------------------------------------------------------------------------

// The real port has no world or item dependencies, so the module is re-used
// whole.
pub use rosebed_tiles::sign;

// ---------------------------------------------------------------------------
// jukebox.zig
// ---------------------------------------------------------------------------

pub mod jukebox {
    //! State and NBT codec from the real `rosebed-tiles` port. Its
    //! world-coupled `insert_record`/`take_record` are not re-exported: they
    //! take `rosebed-tiles`' own `World` shim.

    pub use rosebed_tiles::jukebox::{id_key, is_jukebox, load, store, Jukebox, Placed};
}

// ---------------------------------------------------------------------------
// note.zig
// ---------------------------------------------------------------------------

pub mod note {
    //! State, instrument and pitch helpers from the real `rosebed-tiles`
    //! port. Its world-coupled interaction functions are not re-exported:
    //! they take `rosebed-tiles`' own `World` shim.

    pub use rosebed_tiles::note::{
        id_key, is_note, load, pitch_count, pitch_of, store, Instrument, Note, Placed,
    };
}

// ---------------------------------------------------------------------------
// dispenser.zig
// ---------------------------------------------------------------------------

pub mod dispenser {
    use super::*;

    pub const id_key: &[u8] = b"Trap";
    pub const stack_limit: u8 = 64;
    pub const slot_count: usize = 9;
    pub const rows: usize = 3;

    #[derive(Clone, Debug, Default, PartialEq)]
    pub struct Dispenser {
        pub items: [Option<Stack>; slot_count],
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
}

// ---------------------------------------------------------------------------
// mob_spawner.zig
// ---------------------------------------------------------------------------

pub mod mob_spawner {
    use super::*;

    pub const id_key: &[u8] = b"MobSpawner";
    pub const default_mob: &[u8] = b"Pig";
    pub const max_mob_name: usize = 32;
    pub const initial_delay: i32 = 20;
    pub const idle_delay: i32 = -1;
    pub const delay_floor: i32 = 200;
    pub const delay_spread: i32 = 600;
    pub const spin_numerator: f64 = 1000.0;
    pub const spin_denominator: f64 = 200.0;

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct MobSpawner {
        pub mob: [u8; max_mob_name],
        pub mob_length: u8,
        pub delay: i32,
        pub yaw: f64,
        pub prev_yaw: f64,
    }

    impl Default for MobSpawner {
        fn default() -> Self {
            let mut mob = [0u8; max_mob_name];
            mob[..default_mob.len()].copy_from_slice(default_mob);
            MobSpawner {
                mob,
                mob_length: default_mob.len() as u8,
                delay: initial_delay,
                yaw: 0.0,
                prev_yaw: 0.0,
            }
        }
    }

    impl MobSpawner {
        pub fn mob_name(&self) -> &[u8] {
            &self.mob[..self.mob_length as usize]
        }

        pub fn set_mob_name(&mut self, name: &[u8]) {
            let kept = name.len().min(max_mob_name);
            self.mob[..kept].copy_from_slice(&name[..kept]);
            self.mob_length = kept as u8;
        }

        pub fn spin(&mut self) {
            self.prev_yaw = self.yaw;
            self.yaw += spin_numerator / (self.delay as f64 + spin_denominator);
            while self.yaw > 360.0 {
                self.yaw -= 360.0;
                self.prev_yaw -= 360.0;
            }
        }

        pub fn render_yaw(&self, partial_ticks: f64) -> f64 {
            self.prev_yaw + (self.yaw - self.prev_yaw) * partial_ticks
        }
    }

    pub fn store(pos: BlockPos, state: &MobSpawner) -> Tag {
        let mut compound = Compound::new();
        tile::header(&mut compound, id_key, pos);
        nbt::put_duped(&mut compound, b"EntityId", Tag::String(state.mob_name().to_vec()));
        nbt::put_duped(
            &mut compound,
            b"Delay",
            Tag::Short(state.delay.clamp(i16::MIN as i32, i16::MAX as i32) as i16),
        );
        Tag::Compound(compound)
    }

    #[derive(Clone, Copy, Debug)]
    pub struct Placed {
        pub pos: BlockPos,
        pub state: MobSpawner,
    }

    pub fn is_mob_spawner(compound: &Compound) -> bool {
        tile::is_kind(compound, id_key)
    }

    pub fn load(compound: &Compound) -> Option<Placed> {
        if !is_mob_spawner(compound) {
            return None;
        }
        let mut state = MobSpawner {
            delay: match compound.get(b"Delay".as_slice()) {
                Some(Tag::Short(value)) => *value as i32,
                _ => initial_delay,
            },
            ..MobSpawner::default()
        };
        match compound.get(b"EntityId".as_slice()) {
            Some(Tag::String(name)) => state.set_mob_name(name),
            _ => state.set_mob_name(default_mob),
        }
        Some(Placed {
            pos: tile::position(compound)?,
            state,
        })
    }
}

// ---------------------------------------------------------------------------
// piston.zig
// ---------------------------------------------------------------------------

pub mod piston {
    use super::*;
    use rosebed_block::block::Side;

    pub const id_key: &[u8] = b"Piston";
    pub const push_limit: u32 = 12;
    pub const progress_per_tick: f32 = 0.5;
    pub const shove_lead: f32 = 1.0 / 16.0;
    pub const final_shove: f32 = 0.25;

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Moving {
        pub stored: Block,
        pub stored_metadata: u8,
        pub facing: Side,
        pub extending: bool,
        pub source: bool,
        pub progress: f32,
        pub prev_progress: f32,
    }

    impl Default for Moving {
        fn default() -> Self {
            Moving {
                stored: Block::air,
                stored_metadata: 0,
                // `piston.zig` defaults the facing to `.up`.
                facing: Side::Up,
                extending: false,
                source: false,
                progress: 0.0,
                prev_progress: 0.0,
            }
        }
    }

    impl Moving {
        pub fn offset_at(&self, progress: f32) -> f32 {
            if self.extending {
                progress - 1.0
            } else {
                1.0 - progress
            }
        }

        pub fn offset(&self, partial_ticks: f32) -> f32 {
            self.offset_at(self.render_progress(partial_ticks))
        }

        pub fn shove_along(&self, amount: f32) -> rosebed_core::math::Vec3 {
            let delta = self.facing.step();
            rosebed_core::math::Vec3::new(
                amount as f64 * delta[0] as f64,
                amount as f64 * delta[1] as f64,
                amount as f64 * delta[2] as f64,
            )
        }

        pub fn displacement(&self, partial_ticks: f32) -> [f32; 3] {
            let along = self.offset(partial_ticks);
            let delta = self.facing.step();
            [
                along * delta[0] as f32,
                along * delta[1] as f32,
                along * delta[2] as f32,
            ]
        }

        pub fn render_progress(&self, partial_ticks: f32) -> f32 {
            let t = partial_ticks.min(1.0);
            self.prev_progress + (self.progress - self.prev_progress) * t
        }

        pub fn is_finished(&self) -> bool {
            self.prev_progress >= 1.0
        }
    }

    pub fn facing_value(side: Side) -> u8 {
        rosebed_block::block::piston_facing_value(side)
    }

    pub fn store(pos: BlockPos, state: &Moving) -> Tag {
        let mut compound = Compound::new();
        tile::header(&mut compound, id_key, pos);
        nbt::put_duped(&mut compound, b"blockId", Tag::Int(state.stored.id() as i32));
        nbt::put_duped(&mut compound, b"blockData", Tag::Int(state.stored_metadata as i32));
        nbt::put_duped(&mut compound, b"facing", Tag::Int(facing_value(state.facing) as i32));
        nbt::put_duped(&mut compound, b"progress", Tag::Float(state.prev_progress));
        nbt::put_duped(
            &mut compound,
            b"extending",
            Tag::Byte(if state.extending { 1 } else { 0 }),
        );
        Tag::Compound(compound)
    }

    #[derive(Clone, Copy, Debug)]
    pub struct Placed {
        pub pos: BlockPos,
        pub state: Moving,
    }

    pub fn is_piston(compound: &Compound) -> bool {
        tile::is_kind(compound, id_key)
    }

    fn float_field(compound: &Compound, key: &[u8]) -> f32 {
        match compound.get(key) {
            Some(Tag::Float(value)) => *value,
            _ => 0.0,
        }
    }

    fn bool_field(compound: &Compound, key: &[u8]) -> bool {
        match compound.get(key) {
            Some(Tag::Byte(value)) => *value != 0,
            _ => false,
        }
    }

    pub fn load(compound: &Compound) -> Option<Placed> {
        if !is_piston(compound) {
            return None;
        }
        let raw_id = nbt::int_field(compound, b"blockId").unwrap_or(0);
        let stored = if (0..=255).contains(&raw_id) {
            Block::from_id(raw_id as u8)
        } else {
            Block::air
        };
        let progress = float_field(compound, b"progress");
        let state = Moving {
            stored,
            stored_metadata: (nbt::int_field(compound, b"blockData").unwrap_or(0) as u32 & 15) as u8,
            facing: rosebed_block::block::piston_facing(
                (nbt::int_field(compound, b"facing").unwrap_or(0) as u32 & 15) as u8,
            ),
            extending: bool_field(compound, b"extending"),
            source: stored.is_piston_base(),
            progress,
            prev_progress: progress,
        };
        Some(Placed {
            pos: tile::position(compound)?,
            state,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_smelting_list_matches_furnace_zig() {
        assert_eq!(
            Id::Item(Item::ingot_iron),
            furnace::smelting_result(Id::Block(Block::ore_iron)).unwrap().id
        );
        assert_eq!(
            Id::Item(Item::ingot_gold),
            furnace::smelting_result(Id::Block(Block::ore_gold)).unwrap().id
        );
        assert_eq!(
            Id::Item(Item::diamond),
            furnace::smelting_result(Id::Block(Block::ore_diamond)).unwrap().id
        );
        assert_eq!(
            Id::Block(Block::glass),
            furnace::smelting_result(Id::Block(Block::sand)).unwrap().id
        );
        assert_eq!(
            Id::Block(Block::stone),
            furnace::smelting_result(Id::Block(Block::cobblestone)).unwrap().id
        );
        assert_eq!(
            Id::Item(Item::pork_cooked),
            furnace::smelting_result(Id::Item(Item::pork_raw)).unwrap().id
        );
        assert_eq!(
            Id::Item(Item::brick),
            furnace::smelting_result(Id::Item(Item::clay_ball)).unwrap().id
        );

        let green = furnace::smelting_result(Id::Block(Block::cactus)).unwrap();
        assert_eq!(rosebed_item::item::DYE_META_CACTUS, green.meta);
        let charcoal = furnace::smelting_result(Id::Block(Block::log)).unwrap();
        assert_eq!(rosebed_item::item::COAL_META_CHARCOAL, charcoal.meta);

        assert!(furnace::smelting_result(Id::Block(Block::dirt)).is_none());
        assert!(furnace::smelting_result(Id::Item(Item::stick)).is_none());
    }

    #[test]
    fn a_moving_piston_keeps_its_stored_block_and_facing_across_nbt() {
        let original = piston::Moving {
            stored: Block::stone,
            stored_metadata: 3,
            facing: rosebed_block::block::Side::East,
            extending: true,
            source: false,
            progress: 0.5,
            prev_progress: 0.25,
        };

        let tag = piston::store(BlockPos::new(3, 40, -7), &original);
        let Tag::Compound(compound) = &tag else {
            panic!("expected a compound tag");
        };
        let loaded = piston::load(compound).unwrap();

        assert_eq!(BlockPos::new(3, 40, -7), loaded.pos);
        assert_eq!(original.stored, loaded.state.stored);
        assert_eq!(original.stored_metadata, loaded.state.stored_metadata);
        assert_eq!(original.facing, loaded.state.facing);
        assert_eq!(original.extending, loaded.state.extending);
        // `store` persists `prev_progress`, and `load` seeds both from it.
        assert_eq!(original.prev_progress, loaded.state.progress);
        assert_eq!(original.prev_progress, loaded.state.prev_progress);
    }
}
