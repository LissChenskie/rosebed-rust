//! Port of `src/world/save.zig`: world folders, `level.dat`, the session lock,
//! region-backed chunk storage and the `data/` payloads.
//!
//! PORT-STUB: several modules this file depends on in the Zig tree are not
//! ported yet, so the smallest local stand-ins live below, each marked
//! `// PORT-STUB:`:
//!
//! * `block`   - `Id::resolve` / `numeric` / `key` and the ids the tests name.
//! * `generator` - the `Dimension` enum and its `region_path`.
//! * `Chunk`   - block/metadata storage used by the chunk tests.
//! * `chunk_nbt` - the `Level` compound layout used by `read_chunk`/`write_chunk`.
//! * `tile`, `furnace`, `chest` - tile-entity compounds for the carried tests.

use std::collections::HashMap;
use std::fmt;
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use rosebed_core::math::Vec3;
use rosebed_core::world::deflate::{self, Container};
use rosebed_core::world::nbt::{self, Compound, List, Tag, TagId};
use rosebed_core::world::region_file::{self, RegionFile};

// PORT-STUB: `src/world/block.zig` is being ported in parallel. This covers
// exactly the `Id` surface save.zig uses (`resolve`, `numeric`, `key`) plus the
// ids named by the carried-over tests.
pub mod block {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Id {
        raw: i16,
        key: &'static str,
    }

    impl Id {
        const fn new(raw: i16, key: &'static str) -> Id {
            Id { raw, key }
        }

        pub const AIR: Id = Id::new(0, "minecraft:air");
        pub const STONE: Id = Id::new(1, "minecraft:stone");
        pub const ORE_IRON: Id = Id::new(15, "minecraft:iron_ore");
        pub const WOOL: Id = Id::new(35, "minecraft:wool");
        pub const NETHERRACK: Id = Id::new(87, "minecraft:netherrack");
        pub const GLOWSTONE: Id = Id::new(89, "minecraft:glowstone");
        pub const COAL: Id = Id::new(263, "minecraft:coal");
        pub const DIAMOND: Id = Id::new(264, "minecraft:diamond");
        pub const STICK: Id = Id::new(280, "minecraft:stick");

        const KNOWN: [Id; 9] = [
            Id::AIR,
            Id::STONE,
            Id::ORE_IRON,
            Id::WOOL,
            Id::NETHERRACK,
            Id::GLOWSTONE,
            Id::COAL,
            Id::DIAMOND,
            Id::STICK,
        ];

        pub fn numeric(self) -> i16 {
            self.raw
        }

        pub fn key(self) -> &'static str {
            self.key
        }

        pub fn from_numeric(value: i16) -> Id {
            Id::KNOWN
                .iter()
                .copied()
                .find(|id| id.raw == value)
                .unwrap_or(Id { raw: value, key: "" })
        }

        pub fn resolve(stored: i16, name: &[u8]) -> Option<Id> {
            if name.is_empty() {
                return Some(Id::from_numeric(stored));
            }
            let raw = stored as u16;
            let want_block = raw < 256;
            Id::KNOWN.iter().copied().find(|id| {
                let is_block = (id.raw as u16) < 256;
                is_block == want_block && id.key.as_bytes() == name
            })
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Stack {
        pub id: Id,
        pub count: u8,
        pub meta: u16,
    }
}

// PORT-STUB: `src/world/gen/generator.zig` is not ported yet; this is exactly
// the `Dimension` enum data save.zig reads (backing int + region path).
pub mod generator {
    #[repr(i8)]
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Dimension {
        Overworld = 0,
        Nether = -1,
    }

    impl Dimension {
        pub fn region_path(self) -> &'static str {
            match self {
                Dimension::Overworld => "region",
                Dimension::Nether => "DIM-1/region",
            }
        }

        pub fn backing_int(self) -> i8 {
            self as i8
        }

        pub fn from_int(value: i32) -> Dimension {
            if value == -1 {
                Dimension::Nether
            } else {
                Dimension::Overworld
            }
        }
    }
}

pub const CHUNK_WIDTH: usize = 16;
pub const CHUNK_HEIGHT: usize = 128;
pub const CHUNK_VOLUME: usize = CHUNK_WIDTH * CHUNK_HEIGHT * CHUNK_WIDTH;

// PORT-STUB: `src/world/NibbleArray.zig` is not ported yet. Same packed
// low/high nibble layout, indexed by the chunk's `(x << 11) | (z << 7) | y`.
#[derive(Clone)]
pub struct NibbleArray {
    pub data: [u8; CHUNK_VOLUME / 2],
}

impl Default for NibbleArray {
    fn default() -> NibbleArray {
        NibbleArray {
            data: [0; CHUNK_VOLUME / 2],
        }
    }
}

impl NibbleArray {
    pub fn get(&self, x: u32, y: u32, z: u32) -> u8 {
        let index = Chunk::block_index(x, y, z);
        let byte = self.data[index >> 1];
        if index & 1 == 0 { byte & 0x0f } else { byte >> 4 }
    }

    pub fn set(&mut self, x: u32, y: u32, z: u32, value: u8) {
        let index = Chunk::block_index(x, y, z);
        let slot = index >> 1;
        let value = value & 0x0f;
        if index & 1 == 0 {
            self.data[slot] = (self.data[slot] & 0xf0) | value;
        } else {
            self.data[slot] = (self.data[slot] & 0x0f) | (value << 4);
        }
    }
}

// PORT-STUB: `src/world/Chunk.zig` is not ported yet. Same dimensions, block
// index and nibble-array fields; enough for save.zig's chunk tests.
pub struct Chunk {
    pub x: i32,
    pub z: i32,
    pub blocks: [u8; CHUNK_VOLUME],
    pub metadata: NibbleArray,
    pub sky_light: NibbleArray,
    pub block_light: NibbleArray,
    pub height_map: [u8; CHUNK_WIDTH * CHUNK_WIDTH],
    pub modified: bool,
}

impl Chunk {
    pub const WIDTH: usize = CHUNK_WIDTH;
    pub const HEIGHT: usize = CHUNK_HEIGHT;
    pub const VOLUME: usize = CHUNK_VOLUME;

    pub fn init(x: i32, z: i32) -> Chunk {
        Chunk {
            x,
            z,
            blocks: [0; CHUNK_VOLUME],
            metadata: NibbleArray::default(),
            sky_light: NibbleArray::default(),
            block_light: NibbleArray::default(),
            height_map: [0; CHUNK_WIDTH * CHUNK_WIDTH],
            modified: false,
        }
    }

    pub fn block_index(x: u32, y: u32, z: u32) -> usize {
        ((x << 11) | (z << 7) | y) as usize
    }

    pub fn get_block(&self, x: u32, y: u32, z: u32) -> block::Id {
        block::Id::from_numeric(self.blocks[Chunk::block_index(x, y, z)] as i16)
    }

    pub fn set_block(&mut self, x: u32, y: u32, z: u32, id: block::Id) {
        self.blocks[Chunk::block_index(x, y, z)] = id.numeric() as u8;
        self.modified = true;
    }

    pub fn get_block_metadata(&self, x: u32, y: u32, z: u32) -> u8 {
        self.metadata.get(x, y, z)
    }

    pub fn set_block_metadata(&mut self, x: u32, y: u32, z: u32, value: u8) {
        self.metadata.set(x, y, z, value);
        self.modified = true;
    }

    pub fn get_height_value(&self, x: u32, z: u32) -> u8 {
        self.height_map[((z << 4) | x) as usize]
    }

    pub fn set_height_value(&mut self, x: u32, z: u32, value: u8) {
        self.height_map[((z << 4) | x) as usize] = value;
        self.modified = true;
    }

    pub fn get_sky_light(&self, x: u32, y: u32, z: u32) -> u8 {
        self.sky_light.get(x, y, z)
    }

    pub fn set_sky_light(&mut self, x: u32, y: u32, z: u32, value: u8) {
        self.sky_light.set(x, y, z, value);
        self.modified = true;
    }

    pub fn get_block_light(&self, x: u32, y: u32, z: u32) -> u8 {
        self.block_light.get(x, y, z)
    }

    pub fn set_block_light(&mut self, x: u32, y: u32, z: u32, value: u8) {
        self.block_light.set(x, y, z, value);
        self.modified = true;
    }
}

// PORT-STUB: `src/world/chunk_nbt.zig` is not ported yet. Mirrors its `Level`
// compound layout (`xPos`, `zPos`, `LastUpdate`, `Blocks`, `Data`, `SkyLight`,
// `BlockLight`, `HeightMap`, `TerrainPopulated`, `Entities`, `TileEntities`)
// for the fields save.zig round-trips. The modded `BlockPalette` remap is
// omitted because the shim block registry never produces modded ids.
pub mod chunk_nbt {
    use std::io;

    use rosebed_core::world::nbt::{self, Compound, List, Tag, TagId};

    use super::{CHUNK_VOLUME, CHUNK_WIDTH, Chunk};

    pub const LEVEL_KEY: &[u8] = b"Level";

    fn wrong_type() -> io::Error {
        io::Error::new(io::ErrorKind::InvalidData, "wrong field type")
    }

    fn field<'a>(compound: &'a Compound, key: &[u8]) -> io::Result<&'a Tag> {
        compound
            .get(key)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "missing field"))
    }

    fn int_field(compound: &Compound, key: &[u8]) -> io::Result<i32> {
        match field(compound, key)? {
            Tag::Int(value) => Ok(*value),
            _ => Err(wrong_type()),
        }
    }

    fn bytes_field<'a>(compound: &'a Compound, key: &[u8], expected: usize) -> io::Result<&'a [u8]> {
        match field(compound, key)? {
            Tag::ByteArray(value) => {
                if value.len() != expected {
                    Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "wrong array length",
                    ))
                } else {
                    Ok(value)
                }
            }
            _ => Err(wrong_type()),
        }
    }

    pub fn store(
        chunk: &Chunk,
        world_time: i64,
        populated: bool,
        entities: Vec<Tag>,
        tile_entities: Vec<Tag>,
    ) -> Tag {
        let mut level = Compound::new();
        nbt::put_duped(&mut level, b"xPos", Tag::Int(chunk.x));
        nbt::put_duped(&mut level, b"zPos", Tag::Int(chunk.z));
        nbt::put_duped(&mut level, b"LastUpdate", Tag::Long(world_time));
        nbt::put_duped(&mut level, b"Blocks", Tag::ByteArray(chunk.blocks.to_vec()));
        nbt::put_duped(
            &mut level,
            b"Data",
            Tag::ByteArray(chunk.metadata.data.to_vec()),
        );
        nbt::put_duped(
            &mut level,
            b"SkyLight",
            Tag::ByteArray(chunk.sky_light.data.to_vec()),
        );
        nbt::put_duped(
            &mut level,
            b"BlockLight",
            Tag::ByteArray(chunk.block_light.data.to_vec()),
        );
        nbt::put_duped(
            &mut level,
            b"HeightMap",
            Tag::ByteArray(chunk.height_map.to_vec()),
        );
        nbt::put_duped(
            &mut level,
            b"TerrainPopulated",
            Tag::Byte(i8::from(populated)),
        );
        nbt::put_duped(
            &mut level,
            b"Entities",
            Tag::List(List {
                element_type: TagId::Compound,
                items: entities,
            }),
        );
        nbt::put_duped(
            &mut level,
            b"TileEntities",
            Tag::List(List {
                element_type: TagId::Compound,
                items: tile_entities,
            }),
        );

        let mut root = Compound::new();
        nbt::put_duped(&mut root, LEVEL_KEY, Tag::Compound(level));
        Tag::Compound(root)
    }

    pub struct Loaded {
        pub chunk: Chunk,
        pub populated: bool,
        pub entities: Vec<Tag>,
        pub tile_entities: Vec<Tag>,
    }

    fn compound_list(level: &Compound, key: &[u8]) -> Vec<Tag> {
        match level.get(key) {
            Some(Tag::List(list)) => list.items.clone(),
            _ => Vec::new(),
        }
    }

    pub fn load(root: &Tag) -> io::Result<Loaded> {
        let Tag::Compound(outer) = root else {
            return Err(wrong_type());
        };
        let level = match outer.get(LEVEL_KEY) {
            Some(Tag::Compound(level)) => level,
            Some(_) => return Err(wrong_type()),
            None => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "missing Level",
                ));
            }
        };

        let mut chunk = Chunk::init(int_field(level, b"xPos")?, int_field(level, b"zPos")?);
        chunk
            .blocks
            .copy_from_slice(bytes_field(level, b"Blocks", CHUNK_VOLUME)?);
        chunk
            .metadata
            .data
            .copy_from_slice(bytes_field(level, b"Data", CHUNK_VOLUME / 2)?);
        chunk
            .sky_light
            .data
            .copy_from_slice(bytes_field(level, b"SkyLight", CHUNK_VOLUME / 2)?);
        chunk
            .block_light
            .data
            .copy_from_slice(bytes_field(level, b"BlockLight", CHUNK_VOLUME / 2)?);
        chunk
            .height_map
            .copy_from_slice(bytes_field(level, b"HeightMap", CHUNK_WIDTH * CHUNK_WIDTH)?);

        let populated = match field(level, b"TerrainPopulated")? {
            Tag::Byte(value) => *value != 0,
            _ => return Err(wrong_type()),
        };

        Ok(Loaded {
            chunk,
            populated,
            entities: compound_list(level, b"Entities"),
            tile_entities: compound_list(level, b"TileEntities"),
        })
    }
}

// PORT-STUB: `src/world/tile.zig` is being ported in parallel. Covers the
// helpers save.zig's tile-entity tests need: `header`, `isKind`, `position`,
// `storeItems`, `loadItems`.
#[cfg(test)]
mod tile {
    use rosebed_core::world::block_pos::BlockPos;
    use rosebed_core::world::nbt::{self, Compound, List, Tag, TagId};

    use super::block::{self, Stack};

    pub fn header(compound: &mut Compound, id_key: &str, pos: BlockPos) {
        nbt::put_duped(compound, b"id", Tag::String(id_key.as_bytes().to_vec()));
        nbt::put_duped(compound, b"x", Tag::Int(pos.x));
        nbt::put_duped(compound, b"y", Tag::Int(pos.y));
        nbt::put_duped(compound, b"z", Tag::Int(pos.z));
    }

    pub fn is_kind(compound: &Compound, id_key: &str) -> bool {
        match compound.get(b"id".as_slice()) {
            Some(Tag::String(value)) => value == id_key.as_bytes(),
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
        stack.id.numeric()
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
            if let Some(stack) = maybe_stack {
                items.push(store_stack(index as u8, *stack));
            }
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
        let raw = nbt::short_field(compound, b"id");
        let count = match compound.get(b"Count".as_slice()) {
            Some(Tag::Byte(value)) => *value as u8,
            _ => return None,
        };
        if count == 0 {
            return None;
        }
        let id = block::Id::from_numeric(raw);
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

// PORT-STUB: `src/world/furnace.zig` is being ported in parallel. Only the
// pieces save.zig's furnace test touches: the state struct, `store` and `load`.
#[cfg(test)]
mod furnace {
    use rosebed_core::world::block_pos::BlockPos;
    use rosebed_core::world::nbt::{self, Compound, Tag};

    use super::block::{Id, Stack};
    use super::tile;

    pub const ID_KEY: &str = "Furnace";

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
    pub struct Furnace {
        pub input: Option<Stack>,
        pub fuel: Option<Stack>,
        pub output: Option<Stack>,
        pub burn_time: i16,
        pub item_burn_time: i16,
        pub cook_time: i16,
    }

    pub fn burn_time(maybe_stack: Option<Stack>) -> i16 {
        let Some(stack) = maybe_stack else {
            return 0;
        };
        if stack.id == Id::COAL {
            1600
        } else if stack.id == Id::STICK {
            100
        } else {
            0
        }
    }

    pub fn store(pos: BlockPos, state: &Furnace) -> Tag {
        let mut compound = Compound::new();
        tile::header(&mut compound, ID_KEY, pos);
        nbt::put_duped(&mut compound, b"BurnTime", Tag::Short(state.burn_time));
        nbt::put_duped(&mut compound, b"CookTime", Tag::Short(state.cook_time));
        tile::store_items(&mut compound, &[state.input, state.fuel, state.output]);
        Tag::Compound(compound)
    }

    #[derive(Debug, PartialEq)]
    pub struct Placed {
        pub pos: BlockPos,
        pub state: Furnace,
    }

    pub fn is_furnace(compound: &Compound) -> bool {
        tile::is_kind(compound, ID_KEY)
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

        let mut slots: [Option<Stack>; 3] = [None; 3];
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
}

// PORT-STUB: `src/world/chest.zig` is being ported in parallel. Only the
// pieces save.zig's chest test touches: the 27-slot state, `store` and `load`.
#[cfg(test)]
mod chest {
    use rosebed_core::world::block_pos::BlockPos;
    use rosebed_core::world::nbt::{Compound, Tag};

    use super::block::Stack;
    use super::tile;

    pub const ID_KEY: &str = "Chest";
    pub const SLOT_COUNT: usize = 27;

    #[derive(Clone, Debug, PartialEq)]
    pub struct Chest {
        pub items: [Option<Stack>; SLOT_COUNT],
    }

    impl Default for Chest {
        fn default() -> Chest {
            Chest {
                items: [None; SLOT_COUNT],
            }
        }
    }

    impl Chest {
        pub fn slot(&mut self, index: usize) -> &mut Option<Stack> {
            &mut self.items[index]
        }
    }

    #[derive(Debug, PartialEq)]
    pub struct Placed {
        pub pos: BlockPos,
        pub state: Chest,
    }

    pub fn store(pos: BlockPos, state: &Chest) -> Tag {
        let mut compound = Compound::new();
        tile::header(&mut compound, ID_KEY, pos);
        tile::store_items(&mut compound, &state.items);
        Tag::Compound(compound)
    }

    pub fn is_chest(compound: &Compound) -> bool {
        tile::is_kind(compound, ID_KEY)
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

pub const SAVES_DIR_NAME: &str = "saves";
pub const REGION_DIR_NAME: &str = "region";
pub const LEVEL_FILE: &str = "level.dat";
pub const LOCK_FILE: &str = "session.lock";
pub const LEVEL_FILE_NEW: &str = "level.dat_new";
pub const LEVEL_FILE_OLD: &str = "level.dat_old";
pub const DEFAULT_FOLDER: &str = "World";
pub const MAX_NAME_LEN: usize = 32;

const MAX_LEVEL_BYTES: usize = 1024 * 1024;
const DEFAULT_HEALTH: i16 = 10;

#[derive(Debug)]
pub enum SaveError {
    SaveInUse,
    BadPathName,
    MissingField,
    StreamTooLong,
    EndOfStream,
    Io(io::Error),
}

impl From<io::Error> for SaveError {
    fn from(value: io::Error) -> SaveError {
        SaveError::Io(value)
    }
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SaveError::SaveInUse => write!(f, "save in use"),
            SaveError::BadPathName => write!(f, "bad path name"),
            SaveError::MissingField => write!(f, "missing field"),
            SaveError::StreamTooLong => write!(f, "stream too long"),
            SaveError::EndOfStream => write!(f, "end of stream"),
            SaveError::Io(err) => write!(f, "{err}"),
        }
    }
}

impl std::error::Error for SaveError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            SaveError::Io(err) => Some(err),
            _ => None,
        }
    }
}

pub type SaveResult<T> = Result<T, SaveError>;

/// PORT-STUB-adjacent: the Zig `LockError` error set; `SaveError` carries it.
pub type LockError = SaveError;

#[derive(Default)]
pub struct InventoryEntry {
    pub slot: u8,
    pub id: i16,
    pub count: u8,
    pub damage: i16,
    pub key: &'static str,
}

impl fmt::Debug for InventoryEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("InventoryEntry")
            .field("slot", &self.slot)
            .field("id", &self.id)
            .field("count", &self.count)
            .field("damage", &self.damage)
            .field("key", &self.key)
            .finish()
    }
}

pub struct PlayerState {
    pub pos: Vec3,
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
    pub attack_time: i16,
    pub spawn: Option<[i32; 3]>,
    pub sleeping: bool,
    pub sleep_timer: i16,
    pub dimension: generator::Dimension,
    pub inventory: Vec<InventoryEntry>,
}

impl Default for PlayerState {
    fn default() -> PlayerState {
        PlayerState {
            pos: Vec3::ZERO,
            motion: Vec3::ZERO,
            yaw: 0.0,
            pitch: 0.0,
            fall_distance: 0.0,
            fire: 0,
            air: 300,
            on_ground: false,
            health: DEFAULT_HEALTH,
            hurt_time: 0,
            death_time: 0,
            attack_time: 0,
            spawn: None,
            sleeping: false,
            sleep_timer: 0,
            dimension: generator::Dimension::Overworld,
            inventory: Vec::new(),
        }
    }
}

impl PlayerState {
    /// Mirrors the Zig `deinit`; ownership in Rust makes the work a no-op
    /// beyond releasing the inventory.
    pub fn deinit(&mut self) {
        self.inventory.clear();
    }
}

pub struct LevelInfo {
    pub seed: i64,
    pub spawn: [i32; 3],
    pub time: i64,
    pub last_played: i64,
    pub size_on_disk: i64,
    pub name: Vec<u8>,
    pub player: Option<PlayerState>,
    pub raining: bool,
    pub rain_time: i32,
    pub thundering: bool,
    pub thunder_time: i32,
}

impl Default for LevelInfo {
    fn default() -> LevelInfo {
        LevelInfo {
            seed: 0,
            spawn: [0, 64, 0],
            time: 0,
            last_played: 0,
            size_on_disk: 0,
            name: Vec::new(),
            player: None,
            raining: false,
            rain_time: 0,
            thundering: false,
            thunder_time: 0,
        }
    }
}

impl LevelInfo {
    pub fn deinit(&mut self) {
        self.name.clear();
        self.player = None;
    }
}

pub struct Summary {
    pub folder: String,
    pub name: Vec<u8>,
    pub last_played: i64,
    pub size_bytes: u64,
}

impl Summary {
    fn newest_first(a: &Summary, b: &Summary) -> std::cmp::Ordering {
        if a.last_played != b.last_played {
            return b.last_played.cmp(&a.last_played);
        }
        a.folder.cmp(&b.folder)
    }
}

pub fn is_legal_folder_char(c: u8) -> bool {
    matches!(c, b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'_' | b' ' | b'.')
}

pub fn sanitize_folder_name<'a>(buffer: &'a mut [u8; MAX_NAME_LEN], name: &[u8]) -> &'a [u8] {
    let trimmed = trim_bytes(name, b" \t");
    let mut len: usize = 0;
    for &c in trimmed {
        if len == buffer.len() {
            break;
        }
        buffer[len] = if is_legal_folder_char(c) { c } else { b'_' };
        len += 1;
    }
    while len > 0 && (buffer[len - 1] == b' ' || buffer[len - 1] == b'.') {
        len -= 1;
    }

    let empty_or_dot = len == 0 || &buffer[..len] == b"." || &buffer[..len] == b"..";
    if empty_or_dot {
        buffer[..DEFAULT_FOLDER.len()].copy_from_slice(DEFAULT_FOLDER.as_bytes());
        return &buffer[..DEFAULT_FOLDER.len()];
    }
    &buffer[..len]
}

fn trim_bytes<'a>(bytes: &'a [u8], cutset: &[u8]) -> &'a [u8] {
    let mut start = 0;
    let mut end = bytes.len();
    while start < end && cutset.contains(&bytes[start]) {
        start += 1;
    }
    while end > start && cutset.contains(&bytes[end - 1]) {
        end -= 1;
    }
    &bytes[start..end]
}

pub fn open_saves_dir(base: &Path) -> io::Result<PathBuf> {
    let path = base.join(SAVES_DIR_NAME);
    fs::create_dir_all(&path)?;
    Ok(path)
}

pub fn folder_taken(saves_dir: &Path, folder: &str) -> bool {
    saves_dir.join(folder).is_dir()
}

pub fn unused_folder_name(saves_dir: &Path, name: &str) -> io::Result<String> {
    let mut buffer = [0u8; MAX_NAME_LEN];
    let base = sanitize_folder_name(&mut buffer, name.as_bytes()).to_vec();
    let mut candidate = String::from_utf8_lossy(&base).into_owned();

    while folder_taken(saves_dir, &candidate) {
        candidate.push('-');
    }
    Ok(candidate)
}

pub fn delete_world(saves_dir: &Path, folder: &str) -> SaveResult<()> {
    if folder == "." || folder == ".." {
        return Err(SaveError::BadPathName);
    }
    if !folder.bytes().all(is_legal_folder_char) {
        return Err(SaveError::BadPathName);
    }
    fs::remove_dir_all(saves_dir.join(folder))?;
    Ok(())
}

pub fn list(saves_dir: &Path) -> io::Result<Vec<Summary>> {
    let mut found: Vec<Summary> = Vec::new();

    for entry in fs::read_dir(saves_dir)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }

        let dir = entry.path();
        let Ok(info) = read_level_in(&dir) else {
            continue;
        };

        found.push(Summary {
            folder: entry.file_name().to_string_lossy().into_owned(),
            name: info.name.clone(),
            last_played: info.last_played,
            size_bytes: region_bytes(&dir),
        });
    }

    found.sort_by(Summary::newest_first);
    Ok(found)
}

pub fn read_level_in(dir: &Path) -> SaveResult<LevelInfo> {
    match read_level_file(dir, LEVEL_FILE) {
        Ok(info) => Ok(info),
        Err(_) => read_level_file(dir, LEVEL_FILE_OLD),
    }
}

fn read_level_file(dir: &Path, name: &str) -> SaveResult<LevelInfo> {
    let mut file = File::open(dir.join(name))?;

    let size = file.metadata()?.len();
    if size > MAX_LEVEL_BYTES as u64 {
        return Err(SaveError::StreamTooLong);
    }

    let mut raw = vec![0u8; size as usize];
    match file.read_exact(&mut raw) {
        Ok(()) => {}
        Err(err) if err.kind() == io::ErrorKind::UnexpectedEof => {
            return Err(SaveError::EndOfStream);
        }
        Err(err) => return Err(SaveError::Io(err)),
    }

    let plain = deflate::decompress(Container::Gzip, &raw, MAX_LEVEL_BYTES)?;

    let mut reader = &plain[..];
    let named = nbt::read_named(&mut reader)?;

    level_from_tag(&named.tag)
}

fn sum_file_sizes(dir: &Path) -> u64 {
    let mut total: u64 = 0;
    let Ok(entries) = fs::read_dir(dir) else {
        return total;
    };
    for entry in entries.flatten() {
        if !entry.file_type().map(|kind| kind.is_file()).unwrap_or(false) {
            continue;
        }
        let Ok(stat) = entry.metadata() else {
            continue;
        };
        total += stat.len();
    }
    total
}

pub fn region_bytes(dir: &Path) -> u64 {
    let region_dir = dir.join(REGION_DIR_NAME);
    if !region_dir.is_dir() {
        return 0;
    }
    sum_file_sizes(&region_dir)
}

fn write_lock(dir: &Path, stamp: i64) -> io::Result<()> {
    let mut file = File::create(dir.join(LOCK_FILE))?;
    file.write_all(&stamp.to_be_bytes())
}

fn read_lock(dir: &Path) -> io::Result<i64> {
    let mut file = File::open(dir.join(LOCK_FILE))?;
    let mut bytes = [0u8; 8];
    if file.read_exact(&mut bytes).is_err() {
        return Err(io::Error::from(io::ErrorKind::UnexpectedEof));
    }
    Ok(i64::from_be_bytes(bytes))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct RegionKey {
    x: i32,
    z: i32,
}

pub trait EntityVisitor {
    fn visit(&mut self, entity: &Compound) -> io::Result<()>;
}

pub struct Save {
    pub dir: PathBuf,
    pub region_dir: PathBuf,
    pub lock_stamp: i64,
    regions: HashMap<RegionKey, RegionFile>,
}

impl Save {
    pub fn use_dimension(&mut self, which: generator::Dimension) -> SaveResult<()> {
        self.regions.clear();

        let opened = self.dir.join(which.region_path());
        fs::create_dir_all(&opened)?;
        self.region_dir = opened;
        Ok(())
    }

    pub fn check_lock(&self) -> SaveResult<()> {
        let stamp = match read_lock(&self.dir) {
            Ok(stamp) => stamp,
            Err(_) => return Err(LockError::SaveInUse),
        };
        if stamp != self.lock_stamp {
            return Err(LockError::SaveInUse);
        }
        Ok(())
    }

    pub fn close(&mut self) {
        self.regions.clear();
    }

    pub fn disk_size(&self) -> u64 {
        sum_file_sizes(&self.region_dir)
    }

    fn region(&mut self, chunk_x: i32, chunk_z: i32) -> io::Result<&mut RegionFile> {
        let key = RegionKey {
            x: region_file::region_coord(chunk_x),
            z: region_file::region_coord(chunk_z),
        };
        if !self.regions.contains_key(&key) {
            let opened = RegionFile::open(&self.region_dir, key.x, key.z)?;
            self.regions.insert(key, opened);
        }
        Ok(self.regions.get_mut(&key).expect("region was just inserted"))
    }

    pub fn has_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> bool {
        let Ok(file) = self.region(chunk_x, chunk_z) else {
            return false;
        };
        file.has_chunk(
            region_file::local_coord(chunk_x),
            region_file::local_coord(chunk_z),
        )
    }

    pub fn read_chunk(
        &mut self,
        chunk_x: i32,
        chunk_z: i32,
        visitor: Option<&mut dyn EntityVisitor>,
        tile_visitor: Option<&mut dyn EntityVisitor>,
    ) -> SaveResult<Option<chunk_nbt::Loaded>> {
        let bytes = {
            let file = self.region(chunk_x, chunk_z)?;
            match file.read_chunk(
                region_file::local_coord(chunk_x),
                region_file::local_coord(chunk_z),
            )? {
                Some(bytes) => bytes,
                None => return Ok(None),
            }
        };

        let mut reader = &bytes[..];
        let named = nbt::read_named(&mut reader)?;

        let loaded = chunk_nbt::load(&named.tag)?;
        if let Some(sink) = visitor {
            for entity in &loaded.entities {
                if let Tag::Compound(compound) = entity {
                    sink.visit(compound)?;
                }
            }
        }
        if let Some(sink) = tile_visitor {
            for tile_entity in &loaded.tile_entities {
                if let Tag::Compound(compound) = tile_entity {
                    sink.visit(compound)?;
                }
            }
        }
        Ok(Some(loaded))
    }

    pub fn write_chunk(
        &mut self,
        chunk: &Chunk,
        world_time: i64,
        populated: bool,
        entities: Vec<Tag>,
        tile_entities: Vec<Tag>,
    ) -> SaveResult<()> {
        self.check_lock()?;

        let tag = chunk_nbt::store(chunk, world_time, populated, entities, tile_entities);

        let mut bytes = Vec::new();
        nbt::write_named(&mut bytes, b"", &tag)?;

        let file = self.region(chunk.x, chunk.z)?;
        file.write_chunk(
            region_file::local_coord(chunk.x),
            region_file::local_coord(chunk.z),
            &bytes,
        )?;
        Ok(())
    }

    pub fn read_level(&self) -> SaveResult<LevelInfo> {
        read_level_in(&self.dir)
    }

    pub fn write_level(&mut self, info: &LevelInfo) -> SaveResult<()> {
        self.check_lock()?;

        let tag = level_to_tag(info);

        let mut bytes = Vec::new();
        nbt::write_named(&mut bytes, b"", &tag)?;

        let packed_bytes = deflate::compress(Container::Gzip, &bytes)?;

        {
            let mut file = File::create(self.dir.join(LEVEL_FILE_NEW))?;
            file.write_all(&packed_bytes)?;
        }

        let _ = fs::remove_file(self.dir.join(LEVEL_FILE_OLD));
        let _ = fs::rename(self.dir.join(LEVEL_FILE), self.dir.join(LEVEL_FILE_OLD));
        fs::rename(self.dir.join(LEVEL_FILE_NEW), self.dir.join(LEVEL_FILE))?;
        Ok(())
    }
}

pub const DATA_DIR_NAME: &str = "data";
const MAX_DATA_BYTES: usize = 1 << 20;

fn data_file_name(name: &str) -> String {
    format!("{DATA_DIR_NAME}/{name}.dat")
}

pub fn read_data_tag(dir: &Path, name: &str, compressed: bool) -> SaveResult<Tag> {
    let mut file = File::open(dir.join(data_file_name(name)))?;

    let size = file.metadata()?.len();
    if size > MAX_DATA_BYTES as u64 {
        return Err(SaveError::StreamTooLong);
    }

    let mut raw = vec![0u8; size as usize];
    match file.read_exact(&mut raw) {
        Ok(()) => {}
        Err(err) if err.kind() == io::ErrorKind::UnexpectedEof => {
            return Err(SaveError::EndOfStream);
        }
        Err(err) => return Err(SaveError::Io(err)),
    }

    let plain = if compressed {
        deflate::decompress(Container::Gzip, &raw, MAX_DATA_BYTES)?
    } else {
        raw
    };

    let mut reader = &plain[..];
    let named = nbt::read_named(&mut reader)?;
    Ok(named.tag)
}

pub fn write_data_tag(
    dir: &Path,
    name: &str,
    tag: &Tag,
    compressed: bool,
) -> SaveResult<()> {
    fs::create_dir_all(dir.join(DATA_DIR_NAME))?;

    let mut bytes = Vec::new();
    nbt::write_named(&mut bytes, b"", tag)?;

    let bytes = if compressed {
        deflate::compress(Container::Gzip, &bytes)?
    } else {
        bytes
    };

    let mut file = File::create(dir.join(data_file_name(name)))?;
    file.write_all(&bytes)?;
    Ok(())
}

pub fn open(saves_dir: &Path, folder: &str) -> SaveResult<Save> {
    let dir = saves_dir.join(folder);
    fs::create_dir_all(&dir)?;

    let region_dir = dir.join(REGION_DIR_NAME);
    fs::create_dir_all(&region_dir)?;

    let stamp = RegionFile::unix_milliseconds();
    write_lock(&dir, stamp)?;

    Ok(Save {
        dir,
        region_dir,
        lock_stamp: stamp,
        regions: HashMap::new(),
    })
}

fn double_list(vector: Vec3) -> Tag {
    let values = [vector.x, vector.y, vector.z];
    Tag::List(List {
        element_type: TagId::Double,
        items: values.into_iter().map(Tag::Double).collect(),
    })
}

fn float_list(values: [f32; 2]) -> Tag {
    Tag::List(List {
        element_type: TagId::Float,
        items: values.into_iter().map(Tag::Float).collect(),
    })
}

fn player_to_tag(player: &PlayerState) -> Tag {
    let mut compound = Compound::new();

    nbt::put_duped(&mut compound, b"Pos", double_list(player.pos));
    nbt::put_duped(&mut compound, b"Motion", double_list(player.motion));
    nbt::put_duped(&mut compound, b"Rotation", float_list([player.yaw, player.pitch]));
    nbt::put_duped(&mut compound, b"FallDistance", Tag::Float(player.fall_distance));
    nbt::put_duped(&mut compound, b"Fire", Tag::Short(player.fire));
    nbt::put_duped(&mut compound, b"Air", Tag::Short(player.air));
    nbt::put_duped(&mut compound, b"OnGround", Tag::Byte(i8::from(player.on_ground)));
    nbt::put_duped(&mut compound, b"Health", Tag::Short(player.health));
    nbt::put_duped(&mut compound, b"HurtTime", Tag::Short(player.hurt_time));
    nbt::put_duped(&mut compound, b"DeathTime", Tag::Short(player.death_time));
    nbt::put_duped(&mut compound, b"AttackTime", Tag::Short(player.attack_time));
    nbt::put_duped(
        &mut compound,
        b"Dimension",
        Tag::Int(player.dimension.backing_int() as i32),
    );
    nbt::put_duped(&mut compound, b"Sleeping", Tag::Byte(i8::from(player.sleeping)));
    nbt::put_duped(&mut compound, b"SleepTimer", Tag::Short(player.sleep_timer));
    if let Some(spawn) = player.spawn {
        nbt::put_duped(&mut compound, b"SpawnX", Tag::Int(spawn[0]));
        nbt::put_duped(&mut compound, b"SpawnY", Tag::Int(spawn[1]));
        nbt::put_duped(&mut compound, b"SpawnZ", Tag::Int(spawn[2]));
    }

    let mut items = Vec::with_capacity(player.inventory.len());
    for entry in &player.inventory {
        let mut slot = Compound::new();
        nbt::put_duped(&mut slot, b"Slot", Tag::Byte(entry.slot as i8));
        nbt::put_duped(&mut slot, b"id", Tag::Short(entry.id));
        nbt::put_duped(&mut slot, b"Count", Tag::Byte(entry.count as i8));
        nbt::put_duped(&mut slot, b"Damage", Tag::Short(entry.damage));
        if !entry.key.is_empty() {
            nbt::put_duped(&mut slot, b"Key", Tag::String(entry.key.as_bytes().to_vec()));
        }
        items.push(Tag::Compound(slot));
    }
    nbt::put_duped(
        &mut compound,
        b"Inventory",
        Tag::List(List {
            element_type: TagId::Compound,
            items,
        }),
    );

    Tag::Compound(compound)
}

fn level_to_tag(info: &LevelInfo) -> Tag {
    let mut data = Compound::new();

    nbt::put_duped(&mut data, b"RandomSeed", Tag::Long(info.seed));
    nbt::put_duped(&mut data, b"SpawnX", Tag::Int(info.spawn[0]));
    nbt::put_duped(&mut data, b"SpawnY", Tag::Int(info.spawn[1]));
    nbt::put_duped(&mut data, b"SpawnZ", Tag::Int(info.spawn[2]));
    nbt::put_duped(&mut data, b"Time", Tag::Long(info.time));
    nbt::put_duped(&mut data, b"LastPlayed", Tag::Long(info.last_played));
    nbt::put_duped(&mut data, b"SizeOnDisk", Tag::Long(info.size_on_disk));
    nbt::put_duped(&mut data, b"LevelName", Tag::String(info.name.clone()));
    nbt::put_duped(&mut data, b"version", Tag::Int(19132));
    nbt::put_duped(&mut data, b"raining", Tag::Byte(i8::from(info.raining)));
    nbt::put_duped(&mut data, b"rainTime", Tag::Int(info.rain_time));
    nbt::put_duped(
        &mut data,
        b"thundering",
        Tag::Byte(i8::from(info.thundering)),
    );
    nbt::put_duped(&mut data, b"thunderTime", Tag::Int(info.thunder_time));
    if let Some(player) = &info.player {
        nbt::put_duped(&mut data, b"Player", player_to_tag(player));
    }

    let mut root = Compound::new();
    nbt::put_duped(&mut root, b"Data", Tag::Compound(data));
    Tag::Compound(root)
}

fn compound_field<'a>(compound: &'a Compound, key: &[u8]) -> Option<&'a Compound> {
    match compound.get(key)? {
        Tag::Compound(value) => Some(value),
        _ => None,
    }
}

fn long_field(compound: &Compound, key: &[u8], fallback: i64) -> i64 {
    match compound.get(key) {
        Some(Tag::Long(value)) => *value,
        _ => fallback,
    }
}

fn byte_field(compound: &Compound, key: &[u8], fallback: i8) -> i8 {
    match compound.get(key) {
        Some(Tag::Byte(value)) => *value,
        _ => fallback,
    }
}

fn int_field(compound: &Compound, key: &[u8], fallback: i32) -> i32 {
    match compound.get(key) {
        Some(Tag::Int(value)) => *value,
        _ => fallback,
    }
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

fn string_field<'a>(compound: &'a Compound, key: &[u8]) -> Option<&'a [u8]> {
    match compound.get(key)? {
        Tag::String(value) => Some(value),
        _ => None,
    }
}

fn doubles_from_list(compound: &Compound, key: &[u8], out: &mut Vec3) {
    let items = match compound.get(key) {
        Some(Tag::List(value)) => &value.items,
        _ => return,
    };
    let mut values = [out.x, out.y, out.z];
    for (i, item) in items.iter().enumerate() {
        if i >= values.len() {
            break;
        }
        if let Tag::Double(value) = item {
            values[i] = *value;
        }
    }
    *out = Vec3::new(values[0], values[1], values[2]);
}

fn player_from_tag(compound: &Compound) -> SaveResult<PlayerState> {
    let mut player = PlayerState {
        pos: Vec3::new(0.0, 64.0, 0.0),
        ..PlayerState::default()
    };
    doubles_from_list(compound, b"Pos", &mut player.pos);
    doubles_from_list(compound, b"Motion", &mut player.motion);

    if let Some(Tag::List(rotation)) = compound.get(b"Rotation".as_slice()) {
        if let Some(item) = rotation.items.first() {
            player.yaw = match item {
                Tag::Float(value) => *value,
                _ => 0.0,
            };
        }
        if let Some(item) = rotation.items.get(1) {
            player.pitch = match item {
                Tag::Float(value) => *value,
                _ => 0.0,
            };
        }
    }

    if let Some(Tag::Byte(value)) = compound.get(b"OnGround".as_slice()) {
        player.on_ground = *value != 0;
    }

    player.fall_distance = float_field(compound, b"FallDistance", 0.0);
    player.fire = short_field(compound, b"Fire", 0);
    player.air = short_field(compound, b"Air", 300);
    player.dimension = generator::Dimension::from_int(int_field(compound, b"Dimension", 0));
    player.health = short_field(compound, b"Health", DEFAULT_HEALTH);
    player.hurt_time = short_field(compound, b"HurtTime", 0);
    player.death_time = short_field(compound, b"DeathTime", 0);
    player.attack_time = short_field(compound, b"AttackTime", 0);
    player.sleeping = byte_field(compound, b"Sleeping", 0) != 0;
    player.sleep_timer = short_field(compound, b"SleepTimer", 0);

    if compound.get(b"SpawnX".as_slice()).is_some()
        && compound.get(b"SpawnY".as_slice()).is_some()
        && compound.get(b"SpawnZ".as_slice()).is_some()
    {
        player.spawn = Some([
            int_field(compound, b"SpawnX", 0),
            int_field(compound, b"SpawnY", 0),
            int_field(compound, b"SpawnZ", 0),
        ]);
    }

    let slots = match compound.get(b"Inventory".as_slice()) {
        Some(Tag::List(value)) => &value.items,
        _ => return Ok(player),
    };

    let mut entries: Vec<InventoryEntry> = Vec::new();
    for slot_tag in slots {
        let Tag::Compound(slot) = slot_tag else {
            continue;
        };
        let slot_index = match slot.get(b"Slot".as_slice()) {
            Some(Tag::Byte(value)) => *value,
            _ => continue,
        };
        let id = match slot.get(b"id".as_slice()) {
            Some(Tag::Short(value)) => *value,
            _ => continue,
        };
        let count = match slot.get(b"Count".as_slice()) {
            Some(Tag::Byte(value)) => *value,
            _ => continue,
        };
        let damage = match slot.get(b"Damage".as_slice()) {
            Some(Tag::Short(value)) => *value,
            _ => 0,
        };
        let stored_key: &[u8] = match slot.get(b"Key".as_slice()) {
            Some(Tag::String(value)) => value,
            _ => b"",
        };

        let Some(resolved) = block::Id::resolve(id, stored_key) else {
            continue;
        };

        entries.push(InventoryEntry {
            slot: slot_index as u8,
            id: resolved.numeric(),
            count: count as u8,
            damage,
            key: resolved.key(),
        });
    }

    player.inventory = entries;
    Ok(player)
}

fn level_from_tag(root: &Tag) -> SaveResult<LevelInfo> {
    let Tag::Compound(outer) = root else {
        return Err(SaveError::MissingField);
    };
    let data = compound_field(outer, b"Data").ok_or(SaveError::MissingField)?;

    let name = string_field(data, b"LevelName").unwrap_or(&[]);

    let mut info = LevelInfo {
        seed: long_field(data, b"RandomSeed", 0),
        spawn: [
            int_field(data, b"SpawnX", 0),
            int_field(data, b"SpawnY", 64),
            int_field(data, b"SpawnZ", 0),
        ],
        time: long_field(data, b"Time", 0),
        last_played: long_field(data, b"LastPlayed", 0),
        size_on_disk: long_field(data, b"SizeOnDisk", 0),
        name: name.to_vec(),
        raining: byte_field(data, b"raining", 0) != 0,
        rain_time: int_field(data, b"rainTime", 0),
        thundering: byte_field(data, b"thundering", 0) != 0,
        thunder_time: int_field(data, b"thunderTime", 0),
        player: None,
    };

    if let Some(player) = compound_field(data, b"Player") {
        info.player = Some(player_from_tag(player)?);
    }
    Ok(info)
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use rosebed_core::world::block_pos::BlockPos;

    use super::*;

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> TempDir {
            let mut path = std::env::temp_dir();
            path.push(format!(
                "rosebed-save-{}-{}",
                std::process::id(),
                COUNTER.fetch_add(1, Ordering::SeqCst)
            ));
            fs::create_dir_all(&path).unwrap();
            TempDir(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn folder_names_drop_characters_that_do_not_belong_in_a_path() {
        let mut buffer = [0u8; MAX_NAME_LEN];
        assert_eq!(sanitize_folder_name(&mut buffer, b"My World"), b"My World");
        assert_eq!(sanitize_folder_name(&mut buffer, b"bad/name"), b"bad_name");
        assert_eq!(sanitize_folder_name(&mut buffer, b"../../etc"), b".._.._etc");
        assert_eq!(sanitize_folder_name(&mut buffer, b"   "), b"World");
        assert_eq!(sanitize_folder_name(&mut buffer, b".."), b"World");
        assert_eq!(sanitize_folder_name(&mut buffer, b"  trimmed  "), b"trimmed");
    }

    #[test]
    fn a_level_dat_round_trips_seed_spawn_time_and_player_state() {
        let tmp = TempDir::new();

        let mut world = open(tmp.path(), "Test World").unwrap();

        let inventory = vec![
            InventoryEntry {
                slot: 0,
                id: 1,
                count: 42,
                ..InventoryEntry::default()
            },
            InventoryEntry {
                slot: 7,
                id: 264,
                count: 3,
                damage: 5,
                ..InventoryEntry::default()
            },
        ];

        let written = LevelInfo {
            seed: -8123456789,
            spawn: [12, 70, -34],
            time: 13000,
            last_played: 1700000000,
            name: b"Test World".to_vec(),
            player: Some(PlayerState {
                pos: Vec3::new(1.5, 72.25, -3.75),
                motion: Vec3::new(0.1, -0.2, 0.3),
                yaw: 45.5,
                pitch: -12.25,
                fall_distance: 3.5,
                fire: 120,
                air: 45,
                on_ground: true,
                health: 7,
                hurt_time: 6,
                death_time: 3,
                inventory,
                ..PlayerState::default()
            }),
            ..LevelInfo::default()
        };

        world.write_level(&written).unwrap();

        let read_back = world.read_level().unwrap();

        assert_eq!(written.seed, read_back.seed);
        assert_eq!(written.spawn, read_back.spawn);
        assert_eq!(written.time, read_back.time);
        assert_eq!(written.last_played, read_back.last_played);
        assert_eq!(written.name, read_back.name);

        let player = read_back.player.as_ref().unwrap();
        let written_player = written.player.as_ref().unwrap();
        assert_eq!(written_player.pos, player.pos);
        assert_eq!(written_player.motion, player.motion);
        assert_eq!(written_player.yaw, player.yaw);
        assert_eq!(written_player.pitch, player.pitch);
        assert!(player.on_ground);
        assert_eq!(written_player.fall_distance, player.fall_distance);
        assert_eq!(120, player.fire);
        assert_eq!(45, player.air);
        assert_eq!(7, player.health);
        assert_eq!(6, player.hurt_time);
        assert_eq!(3, player.death_time);
        assert_eq!(2, player.inventory.len());
        assert_eq!(264, player.inventory[1].id);
        assert_eq!(7, player.inventory[1].slot);
        assert_eq!(5, player.inventory[1].damage);

        world.close();
    }

    #[test]
    fn a_player_written_without_vitals_reads_back_at_the_originals_fallback_health() {
        let player = PlayerState {
            pos: Vec3::new(0.0, 64.0, 0.0),
            ..PlayerState::default()
        };

        let mut tag = player_to_tag(&player);
        let Tag::Compound(compound) = &mut tag else {
            panic!("expected compound");
        };
        let removed = compound.remove(b"Health".as_slice()).unwrap();
        drop(removed);

        let mut loaded = player_from_tag(compound).unwrap();
        assert_eq!(DEFAULT_HEALTH, loaded.health);
        loaded.deinit();
    }

    #[test]
    fn a_level_dat_without_a_player_still_loads() {
        let tmp = TempDir::new();

        let mut world = open(tmp.path(), "Fresh").unwrap();

        let written = LevelInfo {
            seed: 7,
            name: b"Fresh".to_vec(),
            ..LevelInfo::default()
        };
        world.write_level(&written).unwrap();

        let read_back = world.read_level().unwrap();
        assert_eq!(7, read_back.seed);
        assert!(read_back.player.is_none());
        world.close();
    }

    #[test]
    fn a_chunk_written_through_the_save_handler_comes_back_with_its_blocks() {
        let tmp = TempDir::new();

        let mut world = open(tmp.path(), "Chunky").unwrap();

        let mut chunk = Chunk::init(-40, 33);
        chunk.set_block(1, 2, 3, block::Id::STONE);
        chunk.set_block(15, 127, 15, block::Id::GLOWSTONE);
        chunk.set_block_metadata(1, 2, 3, 9);

        assert!(!world.has_chunk(-40, 33));
        world
            .write_chunk(&chunk, 1234, true, Vec::new(), Vec::new())
            .unwrap();
        assert!(world.has_chunk(-40, 33));

        let loaded = world.read_chunk(-40, 33, None, None).unwrap().unwrap();
        assert_eq!(-40, loaded.chunk.x);
        assert_eq!(33, loaded.chunk.z);
        assert!(loaded.populated);
        assert_eq!(
            Chunk::get_block(&chunk, 1, 2, 3),
            loaded.chunk.get_block(1, 2, 3)
        );
        assert_eq!(
            Chunk::get_block(&chunk, 15, 127, 15),
            loaded.chunk.get_block(15, 127, 15)
        );
        assert_eq!(9, loaded.chunk.get_block_metadata(1, 2, 3));

        assert!(world.read_chunk(0, 0, None, None).unwrap().is_none());
        world.close();
    }

    struct FurnaceSink {
        found: Option<furnace::Placed>,
    }

    impl EntityVisitor for FurnaceSink {
        fn visit(&mut self, compound: &Compound) -> io::Result<()> {
            self.found = furnace::load(compound);
            Ok(())
        }
    }

    #[test]
    fn a_furnace_written_with_its_chunk_comes_back_mid_smelt() {
        let tmp = TempDir::new();

        let mut world = open(tmp.path(), "Smelty").unwrap();

        let chunk = Chunk::init(2, -5);
        let state = furnace::Furnace {
            input: Some(block::Stack {
                id: block::Id::ORE_IRON,
                count: 6,
                meta: 0,
            }),
            fuel: Some(block::Stack {
                id: block::Id::COAL,
                count: 2,
                meta: 0,
            }),
            burn_time: 1200,
            item_burn_time: 1600,
            cook_time: 55,
            output: None,
        };

        let tile_entities = vec![furnace::store(BlockPos::new(33, 64, -71), &state)];
        world
            .write_chunk(&chunk, 1, true, Vec::new(), tile_entities)
            .unwrap();

        let mut sink = FurnaceSink { found: None };
        world
            .read_chunk(2, -5, None, Some(&mut sink))
            .unwrap()
            .unwrap();

        let found = sink.found.unwrap();
        assert_eq!(BlockPos::new(33, 64, -71), found.pos);
        assert_eq!(state, found.state);
        world.close();
    }

    struct ChestSink {
        found: Option<chest::Placed>,
    }

    impl EntityVisitor for ChestSink {
        fn visit(&mut self, compound: &Compound) -> io::Result<()> {
            self.found = chest::load(compound);
            Ok(())
        }
    }

    #[test]
    fn a_chest_written_with_its_chunk_comes_back_with_its_contents() {
        let tmp = TempDir::new();

        let mut world = open(tmp.path(), "Hoard").unwrap();

        let chunk = Chunk::init(2, -5);
        let mut state = chest::Chest::default();
        *state.slot(0) = Some(block::Stack {
            id: block::Id::DIAMOND,
            count: 7,
            meta: 0,
        });
        *state.slot(26) = Some(block::Stack {
            id: block::Id::WOOL,
            count: 12,
            meta: 14,
        });

        let tile_entities = vec![chest::store(BlockPos::new(33, 64, -71), &state)];
        world
            .write_chunk(&chunk, 1, true, Vec::new(), tile_entities)
            .unwrap();

        let mut sink = ChestSink { found: None };
        world
            .read_chunk(2, -5, None, Some(&mut sink))
            .unwrap()
            .unwrap();

        let found = sink.found.unwrap();
        assert_eq!(33, found.pos.x);
        assert_eq!(-71, found.pos.z);
        assert_eq!(state, found.state);
        world.close();
    }

    #[test]
    fn a_second_session_takes_the_lock_and_the_first_refuses_to_write_over_it() {
        let tmp = TempDir::new();

        let mut first = open(tmp.path(), "Contested").unwrap();

        let info = LevelInfo {
            seed: 1,
            name: b"Contested".to_vec(),
            ..LevelInfo::default()
        };
        first.write_level(&info).unwrap();

        let mut second = open(tmp.path(), "Contested").unwrap();
        second.lock_stamp = first.lock_stamp + 1;
        write_lock(&second.dir, second.lock_stamp).unwrap();

        assert!(matches!(
            first.write_level(&info),
            Err(SaveError::SaveInUse)
        ));

        let chunk = Chunk::init(0, 0);
        assert!(matches!(
            first.write_chunk(&chunk, 0, true, Vec::new(), Vec::new()),
            Err(SaveError::SaveInUse)
        ));

        second.write_level(&info).unwrap();
        first.close();
        second.close();
    }

    #[test]
    fn a_save_whose_lock_file_has_gone_refuses_to_write() {
        let tmp = TempDir::new();

        let mut world = open(tmp.path(), "Unlocked").unwrap();

        fs::remove_file(world.dir.join(LOCK_FILE)).unwrap();

        let info = LevelInfo {
            seed: 1,
            name: b"Unlocked".to_vec(),
            ..LevelInfo::default()
        };
        assert!(matches!(
            world.write_level(&info),
            Err(SaveError::SaveInUse)
        ));
        world.close();
    }

    #[test]
    fn listing_worlds_returns_them_newest_first_and_skips_folders_without_a_level_dat() {
        let tmp = TempDir::new();

        let names = ["Alpha", "Beta", "Gamma"];
        let played = [100i64, 300, 200];
        for (name, last_played) in names.into_iter().zip(played) {
            let mut world = open(tmp.path(), name).unwrap();
            let info = LevelInfo {
                seed: 1,
                last_played,
                name: name.as_bytes().to_vec(),
                ..LevelInfo::default()
            };
            world.write_level(&info).unwrap();
            world.close();
        }
        fs::create_dir_all(tmp.path().join("not-a-world")).unwrap();

        let summaries = list(tmp.path()).unwrap();

        assert_eq!(3, summaries.len());
        assert_eq!("Beta", summaries[0].folder);
        assert_eq!("Gamma", summaries[1].folder);
        assert_eq!("Alpha", summaries[2].folder);
    }

    #[test]
    fn an_unused_folder_name_gains_a_suffix_instead_of_overwriting_an_existing_world() {
        let tmp = TempDir::new();

        let first = unused_folder_name(tmp.path(), "New World").unwrap();
        assert_eq!("New World", first);

        let mut world = open(tmp.path(), &first).unwrap();
        world.close();

        let second = unused_folder_name(tmp.path(), "New World").unwrap();
        assert_eq!("New World-", second);
    }

    #[test]
    fn deleting_a_world_removes_it_and_refuses_to_escape_the_saves_directory() {
        let tmp = TempDir::new();

        let mut world = open(tmp.path(), "Doomed").unwrap();
        let info = LevelInfo {
            seed: 1,
            name: b"Doomed".to_vec(),
            ..LevelInfo::default()
        };
        world.write_level(&info).unwrap();
        world.close();

        assert!(matches!(
            delete_world(tmp.path(), ".."),
            Err(SaveError::BadPathName)
        ));
        assert!(matches!(
            delete_world(tmp.path(), "../escape"),
            Err(SaveError::BadPathName)
        ));

        delete_world(tmp.path(), "Doomed").unwrap();

        let summaries = list(tmp.path()).unwrap();
        assert_eq!(0, summaries.len());
    }

    #[test]
    fn each_dimension_keeps_its_chunks_in_its_own_region_folder() {
        let tmp = TempDir::new();

        let mut handle = open(tmp.path(), "Dimensions").unwrap();

        let mut overworld = Chunk::init(0, 0);
        overworld.set_block(0, 64, 0, block::Id::STONE);
        handle
            .write_chunk(&overworld, 0, true, Vec::new(), Vec::new())
            .unwrap();

        handle
            .use_dimension(generator::Dimension::Nether)
            .unwrap();

        let mut nether = Chunk::init(0, 0);
        nether.set_block(0, 64, 0, block::Id::NETHERRACK);
        handle
            .write_chunk(&nether, 0, true, Vec::new(), Vec::new())
            .unwrap();

        let from_nether = handle.read_chunk(0, 0, None, None).unwrap().unwrap();
        assert_eq!(
            block::Id::NETHERRACK,
            from_nether.chunk.get_block(0, 64, 0)
        );

        handle
            .use_dimension(generator::Dimension::Overworld)
            .unwrap();
        let from_overworld = handle.read_chunk(0, 0, None, None).unwrap().unwrap();
        assert_eq!(block::Id::STONE, from_overworld.chunk.get_block(0, 64, 0));

        let dim_dir = tmp.path().join("Dimensions/DIM-1/region");
        assert!(dim_dir.is_dir());
        handle.close();
    }

    #[test]
    fn the_dimension_a_player_logged_out_in_comes_back_with_them() {
        let tmp = TempDir::new();

        let mut handle = open(tmp.path(), "Travelled").unwrap();

        let info = LevelInfo {
            seed: 5,
            name: b"Travelled".to_vec(),
            player: Some(PlayerState {
                pos: Vec3::new(1.5, 70.0, 2.5),
                dimension: generator::Dimension::Nether,
                ..PlayerState::default()
            }),
            ..LevelInfo::default()
        };
        handle.write_level(&info).unwrap();

        let restored = handle.read_level().unwrap();
        assert_eq!(
            generator::Dimension::Nether,
            restored.player.as_ref().unwrap().dimension
        );
        handle.close();
    }

    #[test]
    fn a_world_saved_before_dimensions_existed_loads_as_the_overworld() {
        let tmp = TempDir::new();

        let mut handle = open(tmp.path(), "Legacy").unwrap();

        let info = LevelInfo {
            seed: 5,
            name: b"Legacy".to_vec(),
            player: Some(PlayerState {
                pos: Vec3::new(0.0, 64.0, 0.0),
                ..PlayerState::default()
            }),
            ..LevelInfo::default()
        };
        handle.write_level(&info).unwrap();

        let restored = handle.read_level().unwrap();
        assert_eq!(
            generator::Dimension::Overworld,
            restored.player.as_ref().unwrap().dimension
        );
        handle.close();
    }

    #[test]
    fn a_stormy_sky_is_written_into_level_dat_and_read_back_out() {
        let tag = level_to_tag(&LevelInfo {
            seed: 1234,
            name: b"Stormy".to_vec(),
            raining: true,
            rain_time: 4321,
            thundering: true,
            thunder_time: 99,
            ..LevelInfo::default()
        });

        let info = level_from_tag(&tag).unwrap();

        assert!(info.raining);
        assert_eq!(4321, info.rain_time);
        assert!(info.thundering);
        assert_eq!(99, info.thunder_time);
    }

    #[test]
    fn a_world_saved_under_a_clear_sky_comes_back_dry() {
        let tag = level_to_tag(&LevelInfo {
            seed: 5,
            name: b"Clear".to_vec(),
            ..LevelInfo::default()
        });

        let info = level_from_tag(&tag).unwrap();

        assert!(!info.raining);
        assert!(!info.thundering);
        assert_eq!(0, info.rain_time);
    }
}
