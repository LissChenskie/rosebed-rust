// PORT-STUB: subset of `src/world/World.zig`, `block.zig`, `Chunk.zig`,
// `block_update.zig`, `jukebox.zig`, `redstone.zig`, `farming.zig`, `tnt.zig`
// and `item.zig`, covering exactly what `explosion.zig` and `interact.zig` use.
//!
//! The Zig namespaces are kept as Rust modules (`block`, `block_update`,
//! `jukebox`, `redstone`, `farming`, `tnt`). The `World` keeps a real chunk map
//! so raycasts and block edits behave like the original for the extracted
//! surface; hooks into redstone, leaf decay, lighting and render updates are
//! omitted (they are separate unported subsystems).

#![allow(non_upper_case_globals)]

use std::collections::HashMap;

use rosebed_core::math::Vec3;
use rosebed_core::world::JavaRandom;
use rosebed_core::world::block_pos::BlockPos;

use crate::shim::assets::{self, Sound};

/// `u4` in the original; kept as `u8` with values in `0..=15`.
pub type Metadata = u8;

// ---------------------------------------------------------------------------
// Side
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum Side {
    Down = 0,
    Up = 1,
    North = 2,
    South = 3,
    West = 4,
    East = 5,
}

impl Side {
    pub fn step(self) -> [i32; 3] {
        match self {
            Side::Down => [0, -1, 0],
            Side::Up => [0, 1, 0],
            Side::North => [0, 0, -1],
            Side::South => [0, 0, 1],
            Side::West => [-1, 0, 0],
            Side::East => [1, 0, 0],
        }
    }

    pub fn from_u8(value: u8) -> Side {
        match value {
            0 => Side::Down,
            1 => Side::Up,
            2 => Side::North,
            3 => Side::South,
            4 => Side::West,
            _ => Side::East,
        }
    }
}

// ---------------------------------------------------------------------------
// Item
// ---------------------------------------------------------------------------

/// PORT-STUB: `enum(u16)` from `item.zig` with its `_` fallback, as a newtype.
/// Only the items the two ported files (and their tests) name are declared.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Item(pub u16);

impl Item {
    pub const bow: Item = Item(261);
    pub const arrow: Item = Item(262);
    pub const bowl: Item = Item(281);
    pub const mushroom_stew: Item = Item(282);
    pub const seeds: Item = Item(295);
    pub const egg: Item = Item(344);
    pub const flint: Item = Item(318);
    pub const painting: Item = Item(321);
    pub const door_wood: Item = Item(324);
    pub const bucket: Item = Item(325);
    pub const bucket_water: Item = Item(326);
    pub const bucket_lava: Item = Item(327);
    pub const saddle: Item = Item(329);
    pub const door_iron: Item = Item(330);
    pub const snowball: Item = Item(332);
    pub const boat: Item = Item(333);
    pub const bucket_milk: Item = Item(335);
    pub const dye: Item = Item(351);
    pub const bone: Item = Item(352);
    pub const bed: Item = Item(355);
    pub const shears: Item = Item(359);
    pub const record_13: Item = Item(2256);
    pub const record_cat: Item = Item(2257);

    pub fn numeric(self) -> u16 {
        self.0
    }

    /// PORT-STUB: the real item table has per-item limits; only the ones the
    /// tests touch (`egg`/`snowball` stack to 16) are modeled.
    pub fn max_stack_size(self) -> u8 {
        match self {
            Item::egg | Item::snowball => 16,
            _ => 64,
        }
    }

    /// PORT-STUB: durability is not extracted; nothing in the two ported files
    /// depends on a specific value.
    pub fn max_damage(self) -> u16 {
        0
    }

    pub fn heal_amount(self) -> Option<u8> {
        match self.0 {
            260 => Some(4),  // apple
            322 => Some(42), // apple_gold
            349 => Some(2),  // fish_raw
            350 => Some(5),  // fish_cooked
            282 => Some(10), // mushroom_stew
            297 => Some(5),  // bread
            357 => Some(1),  // cookie
            319 => Some(3),  // pork_raw
            320 => Some(8),  // pork_cooked
            _ => None,
        }
    }

    pub fn block_destroyed_cost(self, target: Block) -> u16 {
        if self == Item::shears {
            return if target == Block::leaves || target == Block::web {
                1
            } else {
                0
            };
        }
        // PORT-STUB: tool materials are not extracted.
        0
    }
}

/// `item.Fill`.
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

    pub fn bucket_item(self) -> Item {
        match self {
            Fill::Empty => Item::bucket,
            Fill::Water => Item::bucket_water,
            Fill::Lava => Item::bucket_lava,
            Fill::Milk => Item::bucket_milk,
        }
    }
}

/// `item.MinecartKind`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum MinecartKind {
    #[default]
    Empty,
    Chest,
    Furnace,
}

// ---------------------------------------------------------------------------
// Block
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default, PartialOrd, Ord)]
pub struct Block(pub u8);

impl Block {
    pub const air: Block = Block(0);
    pub const stone: Block = Block(1);
    pub const dirt: Block = Block(3);
    pub const cobblestone: Block = Block(4);
    pub const planks: Block = Block(5);
    pub const flowing_water: Block = Block(8);
    pub const stationary_water: Block = Block(9);
    pub const flowing_lava: Block = Block(10);
    pub const stationary_lava: Block = Block(11);
    pub const gravel: Block = Block(13);
    pub const log: Block = Block(17);
    pub const leaves: Block = Block(18);
    pub const glass: Block = Block(20);
    pub const bed: Block = Block(26);
    pub const web: Block = Block(30);
    pub const wool: Block = Block(35);
    pub const tnt: Block = Block(46);
    pub const fire: Block = Block(51);
    pub const sign_post: Block = Block(63);
    pub const door_wood: Block = Block(64);
    pub const door_iron: Block = Block(71);
    pub const wall_sign: Block = Block(68);
    pub const ore_redstone: Block = Block(73);
    pub const ore_redstone_glowing: Block = Block(74);
    pub const snow_layer: Block = Block(78);
    pub const ice: Block = Block(79);
    pub const jukebox: Block = Block(84);
    pub const portal: Block = Block(90);
    pub const cake: Block = Block(92);
    pub const piston_head: Block = Block(34);
    pub const piston_moving: Block = Block(36);

    pub fn from_u8(value: u8) -> Block {
        Block(value)
    }

    pub fn numeric(self) -> u8 {
        self.0
    }

    pub fn is_liquid(self) -> bool {
        matches!(self.0, 8 | 9 | 10 | 11)
    }

    pub fn is_opaque_cube(self) -> bool {
        // PORT-STUB: the exact `vanillaOpaqueCube` table, reduced to the ids the
        // extracted surface can meet.
        if matches!(
            self.0,
            // air, fire, portal, plants, circuits, snow, water, lava
            0 | 51 | 90 | 8 | 9 | 10 | 11 | 6 | 31 | 32 | 37 | 38 | 39 | 40 | 78 | 83 | 50
                | 75 | 76 | 55 | 93 | 94 | 69 | 77 | 70 | 72 | 27 | 28 | 65 | 66
                // leaves, glass, ice, cactus, doors, trapdoor, cake, bed,
                // mob_spawner, signs, web, ladder, fence, crops, farmland,
                // stairs, slab, pistons
                | 18 | 20 | 79 | 81 | 64 | 71 | 96 | 92 | 26 | 52 | 63 | 68 | 30 | 85 | 59
                | 60 | 53 | 67 | 44 | 33 | 29 | 34 | 36
        ) {
            return false;
        }
        !self.is_liquid()
    }

    pub fn is_sign(self) -> bool {
        matches!(self.0, 63 | 68)
    }

    pub fn explosion_resistance(self) -> f32 {
        match self.0 {
            // The vanilla table: special cases, then max(hardness, 0).
            7 => 3600000.0, // bedrock
            49 => 1200.0,   // obsidian
            1 | 4 | 48 | 45 | 43 | 44 | 67 | 41 | 42 | 57 | 84 => 6.0,
            5 | 53 | 85 | 22 | 14 | 15 | 16 | 21 | 56 | 73 | 74 => 3.0,
            _ => self.hardness().max(0.0),
        }
    }

    /// PORT-STUB: the `vanillaHardness` table, only for the ids this shim names.
    fn hardness(self) -> f32 {
        match self.0 {
            1 => 1.5,
            2 => 0.6,
            3 => 0.5,
            5 => 2.0,
            7 => -1.0,
            8 | 9 => 100.0,
            10 => 0.0,
            11 => 100.0,
            13 => 0.6,
            17 => 2.0,
            18 => 0.2,
            20 => 0.3,
            30 => 4.0,
            35 => 0.8,
            46 => 0.0,
            50 | 51 => 0.0,
            52 => 5.0,
            63 | 68 => 1.0,
            64 => 3.0,
            65 => 0.4,
            78 => 0.1,
            79 => 0.5,
            81 => 0.4,
            84 => 2.0,
            92 => 0.5,
            _ => 0.0,
        }
    }

    pub fn selection_bounds(self, _metadata: Metadata) -> Bounds {
        match self.0 {
            78 => Bounds {
                min: [0.0, 0.0, 0.0],
                max: [1.0, 0.125, 1.0],
            }, // snow_layer
            _ => Bounds::FULL,
        }
    }

    pub fn drop(self, meta: Metadata, _rand: &mut JavaRandom) -> Option<Stack> {
        // PORT-STUB: `vanillaDrop`, only for the ids this shim names.
        match self.0 {
            0 | 8 | 9 | 10 | 11 | 51 | 90 | 52 | 92 | 34 | 36 | 78 | 20 | 79 => None,
            1 => Some(Stack {
                id: Id::Block(Block::cobblestone),
                count: 1,
                meta: 0,
            }),
            17 | 35 | 44 => Some(Stack {
                id: Id::Block(self),
                count: 1,
                meta: meta as u16,
            }),
            _ => Some(Stack {
                id: Id::Block(self),
                count: 1,
                meta: 0,
            }),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    pub min: [f32; 3],
    pub max: [f32; 3],
}

impl Bounds {
    pub const FULL: Bounds = Bounds {
        min: [0.0, 0.0, 0.0],
        max: [1.0, 1.0, 1.0],
    };
}

// ---------------------------------------------------------------------------
// Stack / Id
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Id {
    Block(Block),
    Item(Item),
}

impl Id {
    pub fn eql(self, other: Id) -> bool {
        self == other
    }

    pub fn max_stack_size(self) -> u8 {
        match self {
            Id::Block(_) => 64,
            Id::Item(id) => id.max_stack_size(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Stack {
    pub id: Id,
    pub count: u8,
    pub meta: u16,
}

impl Stack {
    pub fn new(id: Id, count: u8) -> Stack {
        Stack { id, count, meta: 0 }
    }

    pub fn block_meta(self) -> Metadata {
        (self.meta & 0xF) as Metadata
    }

    pub fn max_damage(self) -> u16 {
        match self.id {
            Id::Block(_) => 0,
            Id::Item(id) => id.max_damage(),
        }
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

// ---------------------------------------------------------------------------
// Chunk
// ---------------------------------------------------------------------------

pub struct Chunk {
    blocks: Vec<Block>,
    metadata: Vec<Metadata>,
}

impl Chunk {
    pub const WIDTH: u32 = 16;
    pub const HEIGHT: u32 = 128;
    pub const DEPTH: u32 = 16;

    const VOLUME: usize = (Chunk::WIDTH * Chunk::HEIGHT * Chunk::DEPTH) as usize;

    pub fn new() -> Chunk {
        Chunk {
            blocks: vec![Block::air; Chunk::VOLUME],
            metadata: vec![0; Chunk::VOLUME],
        }
    }

    fn index(x: u32, y: u32, z: u32) -> usize {
        // PORT-STUB: the original uses a y-major NibbleArray layout; only the
        // accessors matter here.
        ((x as usize * Chunk::DEPTH as usize) + z as usize) * Chunk::HEIGHT as usize + y as usize
    }

    pub fn get_block(&self, x: u32, y: u32, z: u32) -> Block {
        self.blocks[Chunk::index(x, y, z)]
    }

    pub fn set_block(&mut self, x: u32, y: u32, z: u32, id: Block) {
        let index = Chunk::index(x, y, z);
        self.blocks[index] = id;
    }

    pub fn get_block_metadata(&self, x: u32, y: u32, z: u32) -> Metadata {
        self.metadata[Chunk::index(x, y, z)]
    }

    pub fn set_block_metadata(&mut self, x: u32, y: u32, z: u32, value: Metadata) {
        let index = Chunk::index(x, y, z);
        self.metadata[index] = value;
    }
}

impl Default for Chunk {
    fn default() -> Chunk {
        Chunk::new()
    }
}

// ---------------------------------------------------------------------------
// World
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct DroppedBlock {
    pub pos: BlockPos,
    pub stack: Stack,
}

#[derive(Clone, Copy, Debug)]
pub struct PrimedTnt {
    pub pos: BlockPos,
    pub fuse: i32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Sign;

#[derive(Clone, Copy)]
pub struct SoundSink {
    pub context: *mut (),
    pub play_sound: fn(*mut (), Sound, Vec3, f32, f32),
    pub play_record: fn(*mut (), Option<&str>, BlockPos),
}

pub struct World {
    pub chunks: HashMap<(i32, i32), Chunk>,
    pub dropped: Vec<DroppedBlock>,
    pub changed: Vec<BlockPos>,
    pub primed: Vec<PrimedTnt>,
    pub signs: HashMap<BlockPos, Sign>,
    pub jukeboxes: HashMap<BlockPos, Item>,
    pub rand: JavaRandom,
    pub sound_sink: Option<SoundSink>,
}

impl Default for World {
    fn default() -> World {
        World::new()
    }
}

impl World {
    pub fn new() -> World {
        World {
            chunks: HashMap::new(),
            dropped: Vec::new(),
            changed: Vec::new(),
            primed: Vec::new(),
            signs: HashMap::new(),
            jukeboxes: HashMap::new(),
            rand: JavaRandom::new(0),
            sound_sink: None,
        }
    }

    pub fn deinit(&mut self) {}

    pub fn create_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> &mut Chunk {
        self.chunks
            .entry((chunk_x, chunk_z))
            .or_insert_with(Chunk::new)
    }

    pub fn get_block(&self, pos: BlockPos) -> Block {
        if pos.y < 0 || pos.y >= Chunk::HEIGHT as i32 {
            return Block::air;
        }
        let chunk_x = pos.x.div_euclid(Chunk::WIDTH as i32);
        let chunk_z = pos.z.div_euclid(Chunk::WIDTH as i32);
        let Some(chunk) = self.chunks.get(&(chunk_x, chunk_z)) else {
            return Block::air;
        };
        chunk.get_block(
            pos.x.rem_euclid(Chunk::WIDTH as i32) as u32,
            pos.y as u32,
            pos.z.rem_euclid(Chunk::WIDTH as i32) as u32,
        )
    }

    pub fn set_block(&mut self, pos: BlockPos, id: Block) {
        if pos.y < 0 || pos.y >= Chunk::HEIGHT as i32 {
            return;
        }
        let chunk_x = pos.x.div_euclid(Chunk::WIDTH as i32);
        let chunk_z = pos.z.div_euclid(Chunk::WIDTH as i32);
        let Some(chunk) = self.chunks.get_mut(&(chunk_x, chunk_z)) else {
            return;
        };
        chunk.set_block(
            pos.x.rem_euclid(Chunk::WIDTH as i32) as u32,
            pos.y as u32,
            pos.z.rem_euclid(Chunk::WIDTH as i32) as u32,
            id,
        );
    }

    pub fn get_block_metadata(&self, pos: BlockPos) -> Metadata {
        if pos.y < 0 || pos.y >= Chunk::HEIGHT as i32 {
            return 0;
        }
        let chunk_x = pos.x.div_euclid(Chunk::WIDTH as i32);
        let chunk_z = pos.z.div_euclid(Chunk::WIDTH as i32);
        let Some(chunk) = self.chunks.get(&(chunk_x, chunk_z)) else {
            return 0;
        };
        chunk.get_block_metadata(
            pos.x.rem_euclid(Chunk::WIDTH as i32) as u32,
            pos.y as u32,
            pos.z.rem_euclid(Chunk::WIDTH as i32) as u32,
        )
    }

    pub fn set_block_metadata(&mut self, pos: BlockPos, value: Metadata) {
        if pos.y < 0 || pos.y >= Chunk::HEIGHT as i32 {
            return;
        }
        let chunk_x = pos.x.div_euclid(Chunk::WIDTH as i32);
        let chunk_z = pos.z.div_euclid(Chunk::WIDTH as i32);
        let Some(chunk) = self.chunks.get_mut(&(chunk_x, chunk_z)) else {
            return;
        };
        chunk.set_block_metadata(
            pos.x.rem_euclid(Chunk::WIDTH as i32) as u32,
            pos.y as u32,
            pos.z.rem_euclid(Chunk::WIDTH as i32) as u32,
            value,
        );
    }

    pub fn play_sound_effect(&self, at: Vec3, sound: Sound, volume: f32, pitch: f32) {
        let Some(sink) = self.sound_sink else { return };
        (sink.play_sound)(sink.context, sound, at, volume, pitch);
    }

    pub fn play_record(&self, name: Option<&str>, pos: BlockPos) {
        let Some(sink) = self.sound_sink else { return };
        (sink.play_record)(sink.context, name, pos);
    }

    pub fn play_ignite_at(&mut self, pos: BlockPos) {
        let pitch = self.rand.next_float() * 0.4 + 0.8;
        self.play_sound_effect(pos.center(), assets::sounds::fire::ignite, 1.0, pitch);
    }

    pub fn set_block_with_notify(&mut self, pos: BlockPos, id: Block) {
        self.set_block_and_metadata_with_notify(pos, id, 0);
    }

    pub fn set_block_and_metadata_with_notify(&mut self, pos: BlockPos, id: Block, meta: Metadata) {
        if pos.y < 0 || pos.y >= Chunk::HEIGHT as i32 {
            return;
        }
        let chunk_x = pos.x.div_euclid(Chunk::WIDTH as i32);
        let chunk_z = pos.z.div_euclid(Chunk::WIDTH as i32);
        {
            let Some(chunk) = self.chunks.get_mut(&(chunk_x, chunk_z)) else {
                return;
            };
            let local_x = pos.x.rem_euclid(Chunk::WIDTH as i32) as u32;
            let local_z = pos.z.rem_euclid(Chunk::WIDTH as i32) as u32;
            chunk.set_block(local_x, pos.y as u32, local_z, id);
            chunk.set_block_metadata(local_x, pos.y as u32, local_z, meta);
        }
        // PORT-STUB: redstone, leaf decay and per-block `onBlockAdded` hooks
        // are separate unported subsystems; only the change notification the
        // Level drains is kept.
        self.changed.push(pos);
    }

    pub fn set_block_metadata_with_notify(&mut self, pos: BlockPos, meta: Metadata) {
        if pos.y < 0 || pos.y >= Chunk::HEIGHT as i32 {
            return;
        }
        let chunk_x = pos.x.div_euclid(Chunk::WIDTH as i32);
        let chunk_z = pos.z.div_euclid(Chunk::WIDTH as i32);
        if !self.chunks.contains_key(&(chunk_x, chunk_z)) {
            return;
        }
        self.set_block_metadata(pos, meta);
        self.changed.push(pos);
    }

    pub fn remove_sign(&mut self, pos: BlockPos) -> Option<Sign> {
        self.signs.remove(&pos)
    }
}

// ---------------------------------------------------------------------------
// block.zig helpers
// ---------------------------------------------------------------------------

pub mod block {
    use super::Block;

    pub const cake_slices: u8 = 6;

    pub fn is_rail(id: Block) -> bool {
        matches!(id.0, 27 | 28 | 66)
    }
}

// ---------------------------------------------------------------------------
// block_update.zig
// ---------------------------------------------------------------------------

pub mod block_update {
    use super::{Block, BlockPos, Fill, Side, World};

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Placement {
        pub pos: BlockPos,
        pub face: Side,
    }

    pub fn placement_target(world_map: &World, pos: BlockPos, face: Side) -> Placement {
        if world_map.get_block(pos) == Block::snow_layer {
            return Placement {
                pos,
                face: Side::Down,
            };
        }

        let pos = match face {
            Side::Down => pos.offset(0, -1, 0),
            Side::Up => pos.offset(0, 1, 0),
            Side::North => pos.offset(0, 0, -1),
            Side::South => pos.offset(0, 0, 1),
            Side::West => pos.offset(-1, 0, 0),
            Side::East => pos.offset(1, 0, 0),
        };
        Placement { pos, face }
    }

    pub fn scoop_liquid(world_map: &mut World, pos: BlockPos) -> Option<Fill> {
        if world_map.get_block_metadata(pos) != 0 {
            return None;
        }
        let filled = match world_map.get_block(pos).0 {
            8 | 9 => Fill::Water,
            10 | 11 => Fill::Lava,
            _ => return None,
        };
        world_map.set_block_with_notify(pos, Block::air);
        Some(filled)
    }

    pub fn pour_liquid(world_map: &mut World, pos: BlockPos, fill: Fill) -> bool {
        let Some(poured) = fill.poured() else {
            return false;
        };
        let target = world_map.get_block(pos);
        if target != Block::air && !target.is_liquid() {
            return false;
        }
        world_map.set_block_and_metadata_with_notify(pos, poured, 0);
        true
    }

    /// PORT-STUB: door placement lives in the unported block-behavior
    /// subsystem; the signature is kept and nothing is placed yet.
    pub fn place_door(_world_map: &mut World, _pos: BlockPos, _id: Block, _yaw: f32) -> bool {
        false
    }

    /// PORT-STUB: bed placement lives in the unported block-behavior
    /// subsystem; the signature is kept and nothing is placed yet.
    pub fn place_bed(_world_map: &mut World, _pos: BlockPos, _yaw: f32) -> bool {
        false
    }
}

// ---------------------------------------------------------------------------
// jukebox.zig
// ---------------------------------------------------------------------------

pub mod jukebox {
    use super::{BlockPos, Item, World};

    pub fn insert_record(world_map: &mut World, pos: BlockPos, record: Item) {
        world_map.jukeboxes.insert(pos, record);
        world_map.set_block_metadata(pos, 1);
    }

    pub fn take_record(world_map: &mut World, pos: BlockPos) -> Option<Item> {
        let record = world_map.jukeboxes.remove(&pos);
        if record.is_some() {
            world_map.set_block_metadata(pos, 0);
        }
        record
    }
}

// ---------------------------------------------------------------------------
// redstone.zig
// ---------------------------------------------------------------------------

pub mod redstone {
    use super::{Block, BlockPos, World};

    pub fn light_redstone_ore(world_map: &mut World, pos: BlockPos) {
        if world_map.get_block(pos) != Block::ore_redstone {
            return;
        }
        world_map.set_block_with_notify(pos, Block::ore_redstone_glowing);
    }
}

// ---------------------------------------------------------------------------
// farming.zig
// ---------------------------------------------------------------------------

pub mod farming {
    use super::{BlockPos, Side, World};

    /// PORT-STUB: the farming behavior is not ported; the signature is kept.
    pub fn till(_world_map: &mut World, _pos: BlockPos, _face: Side) -> bool {
        false
    }

    /// PORT-STUB: the farming behavior is not ported; the signature is kept.
    pub fn apply_bone_meal(_world_map: &mut World, _pos: BlockPos) -> bool {
        false
    }

    /// PORT-STUB: the farming behavior is not ported; the signature is kept.
    pub fn plant(_world_map: &mut World, _pos: BlockPos, _face: Side) -> bool {
        false
    }
}

// ---------------------------------------------------------------------------
// tnt.zig
// ---------------------------------------------------------------------------

pub mod tnt {
    use super::{BlockPos, PrimedTnt, World};
    use rosebed_core::world::JavaRandom;

    pub const fuse_ticks: i32 = 80;

    pub fn prime_by_explosion(world_map: &mut World, pos: BlockPos, rand: &mut JavaRandom) {
        let shortened = rand.next_int_bound(fuse_ticks / 4) + fuse_ticks / 8;
        world_map.primed.push(PrimedTnt {
            pos,
            fuse: shortened,
        });
    }
}

// ---------------------------------------------------------------------------
// Dimension
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Dimension {
    Overworld,
    Nether,
}
