//! PORT-STUB: stands in for the parts of `src/world/` the animal modules use.
//!
//! Extracted from:
//! - `src/world/item.zig`: the `Item` variants and `Stack`/`Id` shapes the
//!   animal drops touch.
//! - `src/world/block.zig`: the `Block` variants the drops and test worlds use.
//! - `src/world/World.zig` and `src/world/Chunk.zig`: just enough to build the
//!   grass/flat test worlds (`init`, `deinit`, `createChunk`, `setBlock`,
//!   `setSkyLight`, `playSoundEffect`).
//! - `src/world/entity_nbt.zig`: the pig/sheep/cow/chicken records and their
//!   NBT encoding.
//! - `src/world/testing.zig`: `flatWorld`.
//!
//! `JavaRandom` is the real thing: it comes from the already-ported
//! `rosebed-core`.

pub use rosebed_core::world::java_random::JavaRandom;
pub use rosebed_core::world::nbt;

use std::collections::HashMap;

use rosebed_core::math::Vec3;

use super::assets::Sound;

/// Subset of `block.Block` (`src/world/block.zig`) with the original
/// discriminants. Variant names keep the Zig spelling.
#[repr(u8)]
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Block {
    air = 0,
    stone = 1,
    grass = 2,
    wool = 35,
}

/// Subset of `item.Item` (`src/world/item.zig`) with the original
/// discriminants. Variant names keep the Zig spelling.
#[repr(u16)]
#[allow(non_camel_case_types)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Item {
    feather = 288,
    pork_raw = 319,
    pork_cooked = 320,
    bucket = 325,
    leather = 334,
    bucket_milk = 335,
    egg = 344,
}

/// `block.Id`: a block or an item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Id {
    Block(Block),
    Item(Item),
}

/// `block.Stack`: an item id with a count and damage/metadata.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stack {
    pub id: Id,
    pub count: u8,
    pub meta: u16,
}

/// PORT-STUB: subset of `World`. The allocator is dropped (Rust collections
/// own their memory) and the chunk map is only what the test helpers build.
#[derive(Debug, Default)]
pub struct World {
    chunks: HashMap<(i32, i32), Chunk>,
}

impl World {
    /// `World.init(allocator)` in the original.
    pub fn init() -> World {
        World::default()
    }

    pub fn deinit(&mut self) {
        self.chunks.clear();
    }

    pub fn create_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> &mut Chunk {
        self.chunks.entry((chunk_x, chunk_z)).or_default()
    }

    pub fn get_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> Option<&mut Chunk> {
        self.chunks.get_mut(&(chunk_x, chunk_z))
    }

    /// `playSoundEffect` takes `*const World` in the original; the shim has no
    /// audio backend to forward to.
    pub fn play_sound_effect(&self, _at: Vec3, _sound: Sound, _volume: f32, _pitch: f32) {}
}

/// PORT-STUB: subset of `Chunk` holding the blocks and sky light the test
/// helpers write.
#[derive(Debug, Default)]
pub struct Chunk {
    blocks: HashMap<(u32, u32, u32), Block>,
    sky_light: HashMap<(u32, u32, u32), u8>,
}

impl Chunk {
    pub const WIDTH: usize = 16;

    pub fn set_block(&mut self, x: u32, y: u32, z: u32, id: Block) {
        self.blocks.insert((x, y, z), id);
    }

    /// The Zig parameter is a `u4`; the shim stores the low nibble.
    pub fn set_sky_light(&mut self, x: u32, y: u32, z: u32, value: u8) {
        self.sky_light.insert((x, y, z), value & 0xF);
    }

    pub fn get_block(&self, x: u32, y: u32, z: u32) -> Block {
        self.blocks.get(&(x, y, z)).copied().unwrap_or(Block::air)
    }

    pub fn get_sky_light(&self, x: u32, y: u32, z: u32) -> u8 {
        self.sky_light.get(&(x, y, z)).copied().unwrap_or(0)
    }
}

pub mod testing {
    //! PORT-STUB: `src/world/testing.zig`'s `flatWorld`, with the allocator
    //! dropped.

    use super::{Block, Chunk, World};

    pub fn flat_world(floor_height: u32) -> World {
        let mut w = World::init();
        let chunk = w.create_chunk(0, 0);
        for x in 0..Chunk::WIDTH {
            for z in 0..Chunk::WIDTH {
                for y in 0..floor_height {
                    chunk.set_block(x as u32, y, z as u32, Block::stone);
                }
            }
        }
        w
    }
}

pub mod entity_nbt {
    //! PORT-STUB: stands in for `src/world/entity_nbt.zig`'s animal records and
    //! their NBT encoding (`storeLiving`, `storePig`, `loadPig`, ...).

    use rosebed_core::math::Vec3;
    use rosebed_core::world::nbt::{self, Compound, List, Tag, TagId};

    pub const PIG_ID: &str = "Pig";
    pub const SHEEP_ID: &str = "Sheep";
    pub const COW_ID: &str = "Cow";
    pub const CHICKEN_ID: &str = "Chicken";

    pub const MAX_STORED_MOTION: f64 = 10.0;

    /// Subset of `Living`: the fields every animal record stores.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Living {
        pub position: Vec3,
        pub motion: Vec3,
        pub yaw: f32,
        pub pitch: f32,
        pub fall_distance: f32,
        pub fire: i16,
        pub air: i16,
        pub on_ground: bool,
        pub health: i16,
        pub hurt_time: i16,
        pub death_time: i16,
    }

    impl Living {
        pub const DEFAULT: Living = Living {
            position: Vec3::ZERO,
            motion: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            fall_distance: 0.0,
            fire: 0,
            air: 300,
            on_ground: false,
            health: 10,
            hurt_time: 0,
            death_time: 0,
        };
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Pig {
        pub living: Living,
        pub saddled: bool,
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Sheep {
        pub living: Living,
        pub sheared: bool,
        pub color: u8,
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Cow {
        pub living: Living,
    }

    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Chicken {
        pub living: Living,
    }

    fn double_list(vector: Vec3) -> Tag {
        Tag::List(List {
            element_type: TagId::Double,
            items: vec![
                Tag::Double(vector.x),
                Tag::Double(vector.y),
                Tag::Double(vector.z),
            ],
        })
    }

    fn float_list(values: [f32; 2]) -> Tag {
        Tag::List(List {
            element_type: TagId::Float,
            items: vec![Tag::Float(values[0]), Tag::Float(values[1])],
        })
    }

    fn store_living(compound: &mut Compound, id: &str, living: Living) {
        nbt::put_duped(compound, b"id", Tag::String(id.as_bytes().to_vec()));
        nbt::put_duped(compound, b"Pos", double_list(living.position));
        nbt::put_duped(compound, b"Motion", double_list(living.motion));
        nbt::put_duped(
            compound,
            b"Rotation",
            float_list([living.yaw, living.pitch]),
        );
        nbt::put_duped(compound, b"FallDistance", Tag::Float(living.fall_distance));
        nbt::put_duped(compound, b"Fire", Tag::Short(living.fire));
        nbt::put_duped(compound, b"Air", Tag::Short(living.air));
        nbt::put_duped(
            compound,
            b"OnGround",
            Tag::Byte(if living.on_ground { 1 } else { 0 }),
        );
        nbt::put_duped(compound, b"Health", Tag::Short(living.health));
        nbt::put_duped(compound, b"HurtTime", Tag::Short(living.hurt_time));
        nbt::put_duped(compound, b"DeathTime", Tag::Short(living.death_time));
        nbt::put_duped(compound, b"AttackTime", Tag::Short(0));
    }

    pub fn store_pig(pig: Pig) -> Tag {
        let mut compound = Compound::new();
        store_living(&mut compound, PIG_ID, pig.living);
        nbt::put_duped(
            &mut compound,
            b"Saddle",
            Tag::Byte(if pig.saddled { 1 } else { 0 }),
        );
        Tag::Compound(compound)
    }

    pub fn store_sheep(sheep: Sheep) -> Tag {
        let mut compound = Compound::new();
        store_living(&mut compound, SHEEP_ID, sheep.living);
        nbt::put_duped(
            &mut compound,
            b"Sheared",
            Tag::Byte(if sheep.sheared { 1 } else { 0 }),
        );
        nbt::put_duped(&mut compound, b"Color", Tag::Byte(sheep.color as i8));
        Tag::Compound(compound)
    }

    pub fn store_cow(cow: Cow) -> Tag {
        let mut compound = Compound::new();
        store_living(&mut compound, COW_ID, cow.living);
        Tag::Compound(compound)
    }

    pub fn store_chicken(chicken: Chicken) -> Tag {
        let mut compound = Compound::new();
        store_living(&mut compound, CHICKEN_ID, chicken.living);
        Tag::Compound(compound)
    }

    fn short_field(compound: &Compound, key: &[u8], fallback: i16) -> i16 {
        match compound.get(key) {
            Some(Tag::Short(value)) => *value,
            _ => fallback,
        }
    }

    fn float_field(compound: &Compound, key: &[u8], fallback: f32) -> f32 {
        match compound.get(key) {
            Some(Tag::Float(value)) => *value,
            _ => fallback,
        }
    }

    fn bool_field(compound: &Compound, key: &[u8]) -> bool {
        match compound.get(key) {
            Some(Tag::Byte(value)) => *value != 0,
            _ => false,
        }
    }

    fn nibble_field(compound: &Compound, key: &[u8]) -> u8 {
        match compound.get(key) {
            Some(Tag::Byte(value)) => (*value as u8) & 0xF,
            _ => 0,
        }
    }

    fn doubles_field(compound: &Compound, key: &[u8]) -> Option<Vec3> {
        let Some(Tag::List(list)) = compound.get(key) else {
            return None;
        };
        if list.items.len() < 3 {
            return None;
        }
        let mut values = [0.0f64; 3];
        for (slot, item) in values.iter_mut().zip(list.items.iter().take(3)) {
            match item {
                Tag::Double(value) => *slot = *value,
                _ => return None,
            }
        }
        Some(Vec3::new(values[0], values[1], values[2]))
    }

    fn floats_field(compound: &Compound, key: &[u8]) -> [f32; 2] {
        let mut out = [0.0f32; 2];
        let Some(Tag::List(list)) = compound.get(key) else {
            return out;
        };
        if list.items.len() < out.len() {
            return out;
        }
        for (slot, item) in out.iter_mut().zip(list.items.iter().take(2)) {
            match item {
                Tag::Float(value) => *slot = *value,
                _ => return [0.0; 2],
            }
        }
        out
    }

    fn drop_wild_motion(motion: Vec3) -> Vec3 {
        Vec3::new(
            if motion.x.abs() > MAX_STORED_MOTION {
                0.0
            } else {
                motion.x
            },
            if motion.y.abs() > MAX_STORED_MOTION {
                0.0
            } else {
                motion.y
            },
            if motion.z.abs() > MAX_STORED_MOTION {
                0.0
            } else {
                motion.z
            },
        )
    }

    fn load_living(compound: &Compound) -> Option<Living> {
        let mut living = Living::DEFAULT;
        living.position = doubles_field(compound, b"Pos")?;
        living.motion = drop_wild_motion(doubles_field(compound, b"Motion").unwrap_or(Vec3::ZERO));

        let rotation = floats_field(compound, b"Rotation");
        living.yaw = rotation[0];
        living.pitch = rotation[1];

        living.fall_distance = float_field(compound, b"FallDistance", 0.0);
        living.fire = short_field(compound, b"Fire", 0);
        living.air = short_field(compound, b"Air", 300);
        living.on_ground = bool_field(compound, b"OnGround");
        living.health = short_field(compound, b"Health", 10);
        living.hurt_time = short_field(compound, b"HurtTime", 0);
        living.death_time = short_field(compound, b"DeathTime", 0);

        Some(living)
    }

    fn is_kind(compound: &Compound, id: &str) -> bool {
        match compound.get(b"id".as_slice()) {
            Some(Tag::String(value)) => value == id.as_bytes(),
            _ => false,
        }
    }

    pub fn is_pig(compound: &Compound) -> bool {
        is_kind(compound, PIG_ID)
    }

    pub fn is_sheep(compound: &Compound) -> bool {
        is_kind(compound, SHEEP_ID)
    }

    pub fn is_cow(compound: &Compound) -> bool {
        is_kind(compound, COW_ID)
    }

    pub fn is_chicken(compound: &Compound) -> bool {
        is_kind(compound, CHICKEN_ID)
    }

    pub fn load_pig(compound: &Compound) -> Option<Pig> {
        if !is_pig(compound) {
            return None;
        }
        let living = load_living(compound)?;
        Some(Pig {
            living,
            saddled: bool_field(compound, b"Saddle"),
        })
    }

    pub fn load_sheep(compound: &Compound) -> Option<Sheep> {
        if !is_sheep(compound) {
            return None;
        }
        let living = load_living(compound)?;
        Some(Sheep {
            living,
            sheared: bool_field(compound, b"Sheared"),
            color: nibble_field(compound, b"Color"),
        })
    }

    pub fn load_cow(compound: &Compound) -> Option<Cow> {
        if !is_cow(compound) {
            return None;
        }
        let living = load_living(compound)?;
        Some(Cow { living })
    }

    pub fn load_chicken(compound: &Compound) -> Option<Chicken> {
        if !is_chicken(compound) {
            return None;
        }
        let living = load_living(compound)?;
        Some(Chicken { living })
    }
}
