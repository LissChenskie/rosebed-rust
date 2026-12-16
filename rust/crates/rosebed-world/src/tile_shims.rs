//! PORT-STUB: stands in for the tile-entity modules of `src/world/`
//! (`tile.zig`, `furnace.zig`, `chest.zig`, `sign.zig`, `jukebox.zig`,
//! `note.zig`, `dispenser.zig`, `mob_spawner.zig`, `piston.zig`).
//!
//! Each submodule keeps exactly the state and methods `World.zig` touches,
//! plus the NBT store/load pair so tile entities can still round-trip through
//! a save. `furnace::Furnace::tick` is the real cooking loop, since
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

    pub fn header(compound: &mut Compound, id_key: &[u8], pos: BlockPos) {
        nbt::put_duped(compound, b"id", Tag::String(id_key.to_vec()));
        nbt::put_duped(compound, b"x", Tag::Int(pos.x));
        nbt::put_duped(compound, b"y", Tag::Int(pos.y));
        nbt::put_duped(compound, b"z", Tag::Int(pos.z));
    }

    pub fn is_kind(compound: &Compound, id_key: &[u8]) -> bool {
        match compound.get(b"id".as_slice()) {
            Some(Tag::String(value)) => value == id_key,
            _ => false,
        }
    }

    pub fn position(compound: &Compound) -> Option<BlockPos> {
        Some(BlockPos::new(
            nbt::int_field(compound, b"x")?,
            nbt::int_field(compound, b"y")?,
            nbt::int_field(compound, b"z")?,
        ))
    }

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
            Id::Block(b) => match b.id() {
                15 => Some(Stack::new(Id::Item(Item::ingot_iron), 1)), // ore_iron
                14 => Some(Stack::new(Id::Item(Item::ingot_iron), 1)), // ore_gold (item not declared)
                56 => Some(Stack::new(Id::Item(Item::diamond), 1)),    // ore_diamond
                12 => Some(Stack::new(Id::Block(Block::glass), 1)),    // sand
                4 => Some(Stack::new(Id::Block(Block::stone), 1)),     // cobblestone
                81 => Some(Stack::new(Id::Item(Item::dye), 1)),        // cactus
                17 => Some(Stack::new(Id::Item(Item::coal), 1)),       // log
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

pub mod sign {
    use super::*;

    pub const id_key: &[u8] = b"Sign";
    pub const line_count: usize = 4;
    pub const max_line_length: usize = 15;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Sign {
        pub lines: [[u8; max_line_length]; line_count],
        pub lengths: [u8; line_count],
    }

    impl Default for Sign {
        fn default() -> Self {
            Sign {
                lines: [[0; max_line_length]; line_count],
                lengths: [0; line_count],
            }
        }
    }

    impl Sign {
        pub fn line(&self, index: usize) -> &[u8] {
            &self.lines[index][0..self.lengths[index] as usize]
        }

        pub fn set_line(&mut self, index: usize, text: &[u8]) {
            let kept = text.len().min(max_line_length);
            self.lines[index][0..kept].copy_from_slice(&text[0..kept]);
            self.lengths[index] = kept as u8;
        }

        pub fn append(&mut self, index: usize, char: u8) {
            if self.lengths[index] as usize >= max_line_length {
                return;
            }
            self.lines[index][self.lengths[index] as usize] = char;
            self.lengths[index] += 1;
        }

        pub fn backspace(&mut self, index: usize) {
            if self.lengths[index] == 0 {
                return;
            }
            self.lengths[index] -= 1;
        }
    }

    const line_keys: [&[u8]; line_count] = [b"Text1", b"Text2", b"Text3", b"Text4"];

    pub fn store(pos: BlockPos, state: &Sign) -> Tag {
        let mut compound = Compound::new();
        tile::header(&mut compound, id_key, pos);
        for (key, index) in line_keys.iter().zip(0..) {
            nbt::put_duped(&mut compound, key, Tag::String(state.line(index).to_vec()));
        }
        Tag::Compound(compound)
    }

    #[derive(Clone, Copy, Debug)]
    pub struct Placed {
        pub pos: BlockPos,
        pub state: Sign,
    }

    pub fn is_sign(compound: &Compound) -> bool {
        tile::is_kind(compound, id_key)
    }

    fn string_field<'a>(compound: &'a Compound, key: &[u8]) -> &'a [u8] {
        match compound.get(key) {
            Some(Tag::String(value)) => value,
            _ => b"",
        }
    }

    pub fn load(compound: &Compound) -> Option<Placed> {
        if !is_sign(compound) {
            return None;
        }
        let mut state = Sign::default();
        for (key, index) in line_keys.iter().zip(0..) {
            state.set_line(index, string_field(compound, key));
        }
        Some(Placed {
            pos: tile::position(compound)?,
            state,
        })
    }
}

// ---------------------------------------------------------------------------
// jukebox.zig
// ---------------------------------------------------------------------------

pub mod jukebox {
    use super::*;

    pub const id_key: &[u8] = b"RecordPlayer";

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct Jukebox {
        pub record: Option<Item>,
    }

    pub fn store(pos: BlockPos, state: &Jukebox) -> Tag {
        let mut compound = Compound::new();
        tile::header(&mut compound, id_key, pos);
        if let Some(record) = state.record {
            nbt::put_duped(&mut compound, b"Record", Tag::Int(record.raw() as i32));
        }
        Tag::Compound(compound)
    }

    #[derive(Clone, Copy, Debug)]
    pub struct Placed {
        pub pos: BlockPos,
        pub state: Jukebox,
    }

    pub fn is_jukebox(compound: &Compound) -> bool {
        tile::is_kind(compound, id_key)
    }

    pub fn load(compound: &Compound) -> Option<Placed> {
        if !is_jukebox(compound) {
            return None;
        }
        let raw = nbt::int_field(compound, b"Record").unwrap_or(0);
        let record = if raw > 0 && raw <= u16::MAX as i32 {
            Some(Item::from_raw(raw as u16))
        } else {
            None
        };
        Some(Placed {
            pos: tile::position(compound)?,
            state: Jukebox { record },
        })
    }
}

// ---------------------------------------------------------------------------
// note.zig
// ---------------------------------------------------------------------------

pub mod note {
    use super::*;

    pub const id_key: &[u8] = b"Music";
    pub const pitch_count: u8 = 25;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    #[repr(u8)]
    pub enum Instrument {
        Harp = 0,
        BassDrum = 1,
        Snare = 2,
        Click = 3,
        Bass = 4,
    }

    impl Instrument {
        pub fn sound_name(self) -> crate::assets_shim::Sound {
            use crate::assets_shim::sounds::note;
            match self {
                Instrument::Harp => note::harp,
                Instrument::BassDrum => note::bd,
                Instrument::Snare => note::snare,
                Instrument::Click => note::hat,
                Instrument::Bass => note::bassattack,
            }
        }
    }

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct Note {
        pub note: u8,
        pub powered: bool,
    }

    pub fn pitch_of(note: u8) -> f32 {
        let step = (note as f64 - 12.0) / 12.0;
        2.0f64.powf(step) as f32
    }

    pub fn store(pos: BlockPos, state: &Note) -> Tag {
        let mut compound = Compound::new();
        tile::header(&mut compound, id_key, pos);
        nbt::put_duped(&mut compound, b"note", Tag::Byte(state.note as i8));
        Tag::Compound(compound)
    }

    #[derive(Clone, Copy, Debug)]
    pub struct Placed {
        pub pos: BlockPos,
        pub state: Note,
    }

    pub fn is_note(compound: &Compound) -> bool {
        tile::is_kind(compound, id_key)
    }

    fn byte_field(compound: &Compound, key: &[u8]) -> Option<i8> {
        match compound.get(key) {
            Some(Tag::Byte(value)) => Some(*value),
            _ => None,
        }
    }

    pub fn load(compound: &Compound) -> Option<Placed> {
        if !is_note(compound) {
            return None;
        }
        let raw = byte_field(compound, b"note").unwrap_or(0);
        let note = if raw < 0 {
            0
        } else {
            (raw as u8).min(pitch_count - 1)
        };
        Some(Placed {
            pos: tile::position(compound)?,
            state: Note { note, powered: false },
        })
    }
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

        pub fn render_progress(&self, partial_ticks: f32) -> f32 {
            let t = partial_ticks.min(1.0);
            self.prev_progress + (self.progress - self.prev_progress) * t
        }

        pub fn is_finished(&self) -> bool {
            self.prev_progress >= 1.0
        }
    }

    pub fn facing_value(side: Side) -> u8 {
        side as u8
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
            facing: match nbt::int_field(compound, b"facing").unwrap_or(0) as u8 {
                0 => Side::Down,
                1 => Side::Up,
                2 => Side::North,
                3 => Side::South,
                4 => Side::West,
                _ => Side::East,
            },
            extending: bool_field(compound, b"extending"),
            source: false,
            progress,
            prev_progress: progress,
        };
        Some(Placed {
            pos: tile::position(compound)?,
            state,
        })
    }
}
