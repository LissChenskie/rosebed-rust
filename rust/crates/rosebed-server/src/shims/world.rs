//! The world-facing half of the server adapter.
//!
//! Block, item, chunk, chunk-payload, map, sign, note data and dimension types
//! come from the real `rosebed-block`, `rosebed-item`, `rosebed-chunk`,
//! `rosebed-inventory`, `rosebed-map` and `rosebed-tiles` ports.
//!
//! Kept locally (each marked `PORT-STUB:` with its reason): the [`World`]
//! container that holds the server's tile-entity stores, and the world-coupled
//! helpers (`tnt`, `block_update`, `portal`, `farming`, `jukebox`, `redstone`).

use std::collections::HashMap;

use rosebed_core::math::Vec3;
pub use rosebed_core::world::block_pos::BlockPos;
pub use rosebed_core::world::java_random::JavaRandom;
pub use rosebed_core::world::weather::Weather;

pub fn floor_div(value: i32, divisor: i32) -> i32 {
    value.div_euclid(divisor)
}

pub fn floor_mod(value: i32, divisor: i32) -> i32 {
    value.rem_euclid(divisor)
}

// The map crate carries the real `Dimension` enum; the server adds the two
// helpers it used from its old shim.
pub use rosebed_map::map::Dimension;

pub trait DimensionExt {
    fn as_i8(self) -> i8;
    fn other(self) -> Dimension;
}

impl DimensionExt for Dimension {
    fn as_i8(self) -> i8 {
        self as i8
    }

    fn other(self) -> Dimension {
        match self {
            Dimension::Overworld => Dimension::Nether,
            Dimension::Nether => Dimension::Overworld,
        }
    }
}

// ---------------------------------------------------------------------------
// Blocks, items and stacks
// ---------------------------------------------------------------------------

pub mod block {
    // The real block registry, ported in `rosebed-block`, is used directly.
    pub use rosebed_block::block::{
        bed_is_occupied, is_rail, sign_post_facing_from_yaw, Block, Material, Side,
    };
}

pub use block::{is_rail, Block, Material, Side};

/// The Zig registry names blocks in upper case; the Rust port uses snake_case
/// associated constants. This trait keeps the names `Session.zig` and its tests
/// use without wrapping the real type.
pub trait BlockConsts {
    const AIR: Block = Block::air;
    const STONE: Block = Block::stone;
    const GRASS: Block = Block::grass;
    const DIRT: Block = Block::dirt;
    const COBBLESTONE: Block = Block::cobblestone;
    const PLANKS: Block = Block::planks;
    const BEDROCK: Block = Block::bedrock;
    const SAND: Block = Block::sand;
    const GRAVEL: Block = Block::gravel;
    const LOG: Block = Block::log;
    const GLASS: Block = Block::glass;
    const DISPENSER: Block = Block::dispenser;
    const NOTE_BLOCK: Block = Block::note_block;
    const BED: Block = Block::bed;
    const WOOL: Block = Block::wool;
    const TNT: Block = Block::tnt;
    const FIRE: Block = Block::fire;
    const CHEST: Block = Block::chest;
    const WORKBENCH: Block = Block::workbench;
    const FURNACE: Block = Block::furnace;
    const BURNING_FURNACE: Block = Block::burning_furnace;
    const SIGN_POST: Block = Block::sign_post;
    const DOOR_WOOD: Block = Block::door_wood;
    const WALL_SIGN: Block = Block::wall_sign;
    const LEVER: Block = Block::lever;
    const DOOR_IRON: Block = Block::door_iron;
    const BUTTON: Block = Block::button;
    const SNOW_LAYER: Block = Block::snow_layer;
    const JUKEBOX: Block = Block::jukebox;
    const PUMPKIN: Block = Block::pumpkin;
    const CAKE: Block = Block::cake;
    const REPEATER_OFF: Block = Block::repeater_off;
    const REPEATER_ON: Block = Block::repeater_on;
    const TRAPDOOR: Block = Block::trapdoor;
    const FLOWING_WATER: Block = Block::flowing_water;
    const FLOWING_LAVA: Block = Block::flowing_lava;
    const LEAVES: Block = Block::leaves;
    const WEB: Block = Block::web;
    const CROPS: Block = Block::crops;
}

impl BlockConsts for Block {}

/// `Side.fromFace` from `block.zig`; the real registry keeps the wire order in
/// `Side` itself but has no reverse mapping.
pub fn side_from_face(face: u8) -> Option<Side> {
    Side::ALL.get(face as usize).copied()
}


pub mod item {
    // The real item registry, ported in `rosebed-item`, is used directly.
    pub use rosebed_item::item::{Fill, Item, MinecartKind};

    #[allow(non_upper_case_globals)]
    pub const dye_meta_bone: u16 = rosebed_item::item::DYE_META_BONE;
}

pub use item::{Item, MinecartKind};

// The real inventory bridge types, shared by the inventory and the world.
pub use rosebed_inventory::inventory::{Id, Stack};

/// Converts the server's bridge stack to the block registry's own stack type.
pub fn to_registry_stack(stack: Option<Stack>) -> Option<rosebed_block::block::Stack> {
    let stack = stack?;
    Some(rosebed_block::block::Stack {
        id: rosebed_block::block::Id::from_numeric(stack.id.numeric()),
        count: stack.count,
        meta: stack.meta,
    })
}

/// Converts a stack produced by the block registry back to the server's.
pub fn from_registry_stack(stack: rosebed_block::block::Stack) -> Stack {
    Stack {
        id: Id::from_numeric(stack.id.numeric()),
        count: stack.count,
        meta: stack.meta,
    }
}

// ---------------------------------------------------------------------------
// Chunks
// ---------------------------------------------------------------------------

pub use rosebed_chunk::chunk::Chunk;

/// The Zig chunk names its size as associated constants; the Rust port keeps
/// them as module constants. This trait preserves `Chunk.WIDTH`/`Chunk.HEIGHT`
/// at their old integer type.
pub trait ChunkDims {
    const WIDTH: i32 = rosebed_chunk::chunk::WIDTH as i32;
    const HEIGHT: i32 = rosebed_chunk::chunk::HEIGHT as i32;
}

impl ChunkDims for Chunk {}

// ---------------------------------------------------------------------------
// World
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ChunkCoord {
    pub x: i32,
    pub z: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChestPair {
    pub upper: BlockPos,
    pub lower: Option<BlockPos>,
}

#[derive(Clone, Copy, Debug)]
pub struct PrimedTnt {
    pub pos: BlockPos,
    pub fuse: i32,
}

#[derive(Clone, Copy, Debug)]
pub struct DroppedBlock {
    pub pos: BlockPos,
    pub stack: Stack,
}

#[derive(Clone, Default)]
pub struct Chest {
    pub items: [Option<Stack>; 27],
}

#[derive(Clone, Default)]
pub struct Furnace {
    pub input: Option<Stack>,
    pub fuel: Option<Stack>,
    pub output: Option<Stack>,
    pub cook_time: i16,
    pub burn_time: i16,
    pub item_burn_time: i16,
}

#[derive(Clone, Default)]
pub struct Dispenser {
    pub items: [Option<Stack>; 9],
}

pub struct World {
    pub chunks: HashMap<ChunkCoord, Chunk>,
    pub decorated: HashMap<ChunkCoord, ()>,
    pub rand: JavaRandom,
    pub time: i64,
    pub pvp: bool,
    pub has_sky: bool,
    pub skylight_subtracted: u8,
    pub weather: Weather,
    pub primed: Vec<PrimedTnt>,
    pub signs: HashMap<BlockPos, sign::Sign>,
    pub notes: HashMap<BlockPos, note::Note>,
    pub furnaces: HashMap<BlockPos, Furnace>,
    pub chests: HashMap<BlockPos, Chest>,
    pub dispensers: HashMap<BlockPos, Dispenser>,
    pub maps: HashMap<i16, map::MapData>,
    pub next_map_id: Option<i16>,
    pub dropped: Vec<DroppedBlock>,
    pub changed: Vec<BlockPos>,
}

impl Default for World {
    fn default() -> World {
        World {
            chunks: HashMap::new(),
            decorated: HashMap::new(),
            rand: JavaRandom::new(0),
            time: 0,
            pvp: true,
            has_sky: true,
            skylight_subtracted: 0,
            weather: Weather::default(),
            primed: Vec::new(),
            signs: HashMap::new(),
            notes: HashMap::new(),
            furnaces: HashMap::new(),
            chests: HashMap::new(),
            dispensers: HashMap::new(),
            maps: HashMap::new(),
            next_map_id: None,
            dropped: Vec::new(),
            changed: Vec::new(),
        }
    }
}

// The real block registry's activation hooks receive a `WorldAccess`; the
// server world provides its `setBlockWithNotify` equivalent.
impl rosebed_block::world::WorldAccess for World {
    fn set_block_with_notify(&mut self, pos: BlockPos, block: Block) {
        World::set_block_with_notify(self, pos, block);
    }
}

impl World {
    pub fn init() -> World {
        World::default()
    }

    pub fn deinit(&mut self) {}

    pub fn is_daytime(&self) -> bool {
        self.skylight_subtracted < 4
    }

    pub fn get_chunk(&self, chunk_x: i32, chunk_z: i32) -> Option<&Chunk> {
        self.chunks.get(&ChunkCoord { x: chunk_x, z: chunk_z })
    }

    pub fn get_chunk_mut(&mut self, chunk_x: i32, chunk_z: i32) -> Option<&mut Chunk> {
        self.chunks.get_mut(&ChunkCoord { x: chunk_x, z: chunk_z })
    }

    pub fn create_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> &mut Chunk {
        self.chunks
            .entry(ChunkCoord { x: chunk_x, z: chunk_z })
            .or_insert_with(|| Chunk::init(chunk_x, chunk_z))
    }

    /// PORT-STUB: world generation is not ported; decoration is a no-op.
    pub fn ensure_decorated(&mut self, generator: &mut Generator, chunk_x: i32, chunk_z: i32) {
        let _ = generator;
        self.decorated.insert(ChunkCoord { x: chunk_x, z: chunk_z }, ());
    }

    pub fn get_block(&self, pos: BlockPos) -> Block {
        if pos.y < 0 || pos.y >= Chunk::HEIGHT {
            return Block::AIR;
        }
        let Some(chunk) = self.get_chunk(floor_div(pos.x, Chunk::WIDTH), floor_div(pos.z, Chunk::WIDTH)) else {
            return Block::AIR;
        };
        chunk.get_block(
            floor_mod(pos.x, Chunk::WIDTH) as u32,
            pos.y as u32,
            floor_mod(pos.z, Chunk::WIDTH) as u32,
        )
    }

    pub fn set_block(&mut self, pos: BlockPos, id: Block) {
        if pos.y < 0 || pos.y >= Chunk::HEIGHT {
            return;
        }
        let Some(chunk) = self.get_chunk_mut(floor_div(pos.x, Chunk::WIDTH), floor_div(pos.z, Chunk::WIDTH)) else {
            return;
        };
        chunk.set_block(
            floor_mod(pos.x, Chunk::WIDTH) as u32,
            pos.y as u32,
            floor_mod(pos.z, Chunk::WIDTH) as u32,
            id,
        );
    }

    pub fn get_block_metadata(&self, pos: BlockPos) -> u8 {
        if pos.y < 0 || pos.y >= Chunk::HEIGHT {
            return 0;
        }
        let Some(chunk) = self.get_chunk(floor_div(pos.x, Chunk::WIDTH), floor_div(pos.z, Chunk::WIDTH)) else {
            return 0;
        };
        chunk.get_block_metadata(
            floor_mod(pos.x, Chunk::WIDTH) as u32,
            pos.y as u32,
            floor_mod(pos.z, Chunk::WIDTH) as u32,
        )
    }

    pub fn set_block_metadata(&mut self, pos: BlockPos, value: u8) {
        if pos.y < 0 || pos.y >= Chunk::HEIGHT {
            return;
        }
        let Some(chunk) = self.get_chunk_mut(floor_div(pos.x, Chunk::WIDTH), floor_div(pos.z, Chunk::WIDTH)) else {
            return;
        };
        chunk.set_block_metadata(
            floor_mod(pos.x, Chunk::WIDTH) as u32,
            pos.y as u32,
            floor_mod(pos.z, Chunk::WIDTH) as u32,
            value,
        );
    }

    pub fn on_block_hit(&mut self, pos: BlockPos, side: Side) {
        let step = side.step();
        let at = BlockPos::new(pos.x + step[0], pos.y + step[1], pos.z + step[2]);
        if self.get_block(at) != Block::FIRE {
            return;
        }
        self.set_block_with_notify(at, Block::AIR);
    }

    pub fn set_block_with_notify(&mut self, pos: BlockPos, id: Block) {
        self.set_block_and_metadata_with_notify(pos, id, 0);
    }

    pub fn set_block_and_metadata_with_notify(&mut self, pos: BlockPos, id: Block, meta: u8) {
        if pos.y < 0 || pos.y >= Chunk::HEIGHT {
            return;
        }
        let Some(chunk) = self.get_chunk_mut(floor_div(pos.x, Chunk::WIDTH), floor_div(pos.z, Chunk::WIDTH)) else {
            return;
        };
        let local_x = floor_mod(pos.x, Chunk::WIDTH) as u32;
        let local_z = floor_mod(pos.z, Chunk::WIDTH) as u32;
        let local_y = pos.y as u32;
        let previous = chunk.get_block(local_x, local_y, local_z);
        let previous_meta = chunk.get_block_metadata(local_x, local_y, local_z);
        chunk.set_block(local_x, local_y, local_z, id);
        chunk.set_block_metadata(local_x, local_y, local_z, meta);
        // PORT-STUB: redstone, leaf decay, onBlockAdded and neighbour
        // notification are part of the unported world layer.
        let _ = (previous, previous_meta);
    }

    pub fn set_block_metadata_with_notify(&mut self, pos: BlockPos, meta: u8) {
        if pos.y < 0 || pos.y >= Chunk::HEIGHT {
            return;
        }
        if self.get_chunk(floor_div(pos.x, Chunk::WIDTH), floor_div(pos.z, Chunk::WIDTH)).is_none() {
            return;
        }
        self.set_block_metadata(pos, meta);
    }

    pub fn furnace_at(&mut self, pos: BlockPos) -> Option<&mut Furnace> {
        self.furnaces.get_mut(&pos)
    }

    pub fn add_furnace(&mut self, pos: BlockPos) -> &mut Furnace {
        self.furnaces.entry(pos).or_default()
    }

    pub fn remove_furnace(&mut self, pos: BlockPos) -> Option<Furnace> {
        self.furnaces.remove(&pos)
    }

    pub fn chest_at(&mut self, pos: BlockPos) -> Option<&mut Chest> {
        self.chests.get_mut(&pos)
    }

    pub fn add_chest(&mut self, pos: BlockPos) -> &mut Chest {
        self.chests.entry(pos).or_default()
    }

    pub fn chest_pair_at(&self, pos: BlockPos) -> ChestPair {
        let here = BlockPos::new(pos.x, pos.y, pos.z);
        if self.get_block(pos.offset(-1, 0, 0)) == Block::CHEST {
            return ChestPair {
                upper: BlockPos::new(pos.x - 1, pos.y, pos.z),
                lower: Some(here),
            };
        }
        if self.get_block(pos.offset(1, 0, 0)) == Block::CHEST {
            return ChestPair {
                upper: here,
                lower: Some(BlockPos::new(pos.x + 1, pos.y, pos.z)),
            };
        }
        if self.get_block(pos.offset(0, 0, -1)) == Block::CHEST {
            return ChestPair {
                upper: BlockPos::new(pos.x, pos.y, pos.z - 1),
                lower: Some(here),
            };
        }
        if self.get_block(pos.offset(0, 0, 1)) == Block::CHEST {
            return ChestPair {
                upper: here,
                lower: Some(BlockPos::new(pos.x, pos.y, pos.z + 1)),
            };
        }
        ChestPair { upper: here, lower: None }
    }

    fn has_neighbor_chest(&self, pos: BlockPos) -> bool {
        if self.get_block(pos) != Block::CHEST {
            return false;
        }
        self.get_block(pos.offset(-1, 0, 0)) == Block::CHEST
            || self.get_block(pos.offset(1, 0, 0)) == Block::CHEST
            || self.get_block(pos.offset(0, 0, -1)) == Block::CHEST
            || self.get_block(pos.offset(0, 0, 1)) == Block::CHEST
    }

    pub fn can_place_chest_at(&self, pos: BlockPos) -> bool {
        let mut adjacent: u8 = 0;
        if self.get_block(pos.offset(-1, 0, 0)) == Block::CHEST {
            adjacent += 1;
        }
        if self.get_block(pos.offset(1, 0, 0)) == Block::CHEST {
            adjacent += 1;
        }
        if self.get_block(pos.offset(0, 0, -1)) == Block::CHEST {
            adjacent += 1;
        }
        if self.get_block(pos.offset(0, 0, 1)) == Block::CHEST {
            adjacent += 1;
        }
        if adjacent > 1 {
            return false;
        }
        !self.has_neighbor_chest(pos.offset(-1, 0, 0))
            && !self.has_neighbor_chest(pos.offset(1, 0, 0))
            && !self.has_neighbor_chest(pos.offset(0, 0, -1))
            && !self.has_neighbor_chest(pos.offset(0, 0, 1))
    }

    pub fn chest_is_blocked(&self, pos: BlockPos) -> bool {
        if self.get_block(pos.offset(0, 1, 0)).is_normal_cube() {
            return true;
        }
        if self.get_block(pos.offset(-1, 0, 0)) == Block::CHEST
            && self.get_block(pos.offset(-1, 1, 0)).is_normal_cube()
        {
            return true;
        }
        if self.get_block(pos.offset(1, 0, 0)) == Block::CHEST
            && self.get_block(pos.offset(1, 1, 0)).is_normal_cube()
        {
            return true;
        }
        if self.get_block(pos.offset(0, 0, -1)) == Block::CHEST
            && self.get_block(pos.offset(0, 1, -1)).is_normal_cube()
        {
            return true;
        }
        if self.get_block(pos.offset(0, 0, 1)) == Block::CHEST
            && self.get_block(pos.offset(0, 1, 1)).is_normal_cube()
        {
            return true;
        }
        false
    }

    pub fn sign_at(&mut self, pos: BlockPos) -> Option<&mut sign::Sign> {
        self.signs.get_mut(&pos)
    }

    pub fn add_sign(&mut self, pos: BlockPos) -> &mut sign::Sign {
        self.signs.entry(pos).or_default()
    }

    pub fn remove_sign(&mut self, pos: BlockPos) -> Option<sign::Sign> {
        self.signs.remove(&pos)
    }

    pub fn note_at(&mut self, pos: BlockPos) -> Option<&mut note::Note> {
        self.notes.get_mut(&pos)
    }

    pub fn add_note(&mut self, pos: BlockPos) -> &mut note::Note {
        self.notes.entry(pos).or_default()
    }

    pub fn remove_note(&mut self, pos: BlockPos) -> Option<note::Note> {
        self.notes.remove(&pos)
    }

    pub fn dispenser_at(&mut self, pos: BlockPos) -> Option<&mut Dispenser> {
        self.dispensers.get_mut(&pos)
    }

    pub fn add_dispenser(&mut self, pos: BlockPos) -> &mut Dispenser {
        self.dispensers.entry(pos).or_default()
    }

    pub fn map_data(&mut self, id: i16) -> &mut map::MapData {
        self.maps.entry(id).or_insert_with(|| map::MapData::new(id))
    }

    pub fn next_map_id(&mut self) -> i16 {
        let mut candidate = 0i16;
        while self.maps.contains_key(&candidate) {
            candidate += 1;
        }
        self.next_map_id = Some(candidate);
        candidate
    }

    pub fn play_fizz_at(&mut self, pos: BlockPos) {
        // PORT-STUB: sound sinks are part of the unported runtime.
        let _ = pos;
    }
}

// ---------------------------------------------------------------------------
// Generator
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct Generator {
    dimension: Dimension,
    seed: i64,
}

impl Generator {
    pub fn init(dimension: Dimension, seed: i64) -> Generator {
        Generator { dimension, seed }
    }

    pub fn deinit(&mut self) {}

    pub fn dimension(&self) -> Dimension {
        self.dimension
    }

    pub fn world_seed(&self) -> i64 {
        self.seed
    }

    /// PORT-STUB: shape generation is not ported.
    pub fn generate_shape(&mut self, chunk: &mut Chunk) {
        let _ = chunk;
    }
}

// ---------------------------------------------------------------------------
// Submodules
// ---------------------------------------------------------------------------

// The real tile-entity sign and the real world map data are used directly.
pub use rosebed_map::map;
pub use rosebed_tiles::sign;

pub mod note {
    use super::*;

    // The real note data and its pure helpers, ported in `rosebed-tiles`.
    pub use rosebed_tiles::note::{pitch_of, Instrument, Note};

    pub const PITCH_COUNT: u8 = rosebed_tiles::note::pitch_count;

    /// PORT-STUB: `rosebed-tiles`' note triggers take its own `World` shim;
    /// the server world is a different type, so the block-level bookkeeping is
    /// kept here. Playback still goes through the unported sound sinks.
    pub fn instrument_under(world_map: &World, pos: BlockPos) -> Instrument {
        match world_map.get_block(pos.offset(0, -1, 0)).material() {
            Material::Rock => Instrument::BassDrum,
            Material::Sand => Instrument::Snare,
            Material::Glass => Instrument::Click,
            Material::Wood => Instrument::Bass,
            _ => Instrument::Harp,
        }
    }

    pub fn change_pitch(world_map: &mut World, pos: BlockPos) {
        let state = world_map.add_note(pos);
        state.note = (state.note + 1) % PITCH_COUNT;
    }

    pub fn trigger(world_map: &mut World, pos: BlockPos) {
        if world_map.get_block(pos.offset(0, 1, 0)).material() != Material::Air {
            return;
        }
        let instrument = instrument_under(world_map, pos);
        let state = world_map.add_note(pos);
        let _ = instrument;
        let _ = state.note;
        // PORT-STUB: note playback goes through the unported sound sinks.
    }

    pub fn on_activated(world_map: &mut World, pos: BlockPos, id: Block) -> bool {
        if id != Block::note_block {
            return false;
        }
        change_pitch(world_map, pos);
        trigger(world_map, pos);
        true
    }

    pub fn on_punched(world_map: &mut World, pos: BlockPos) {
        if world_map.get_block(pos) != Block::note_block {
            return;
        }
        trigger(world_map, pos);
    }
}

pub mod tnt {
    // PORT-STUB: the real `rosebed-bed-tnt` TNT module takes its own `World`
    // shim (with its own `PrimedTnt` list); the server world is a different
    // type, so the fuse bookkeeping stays here. `is_lit` is the same test.
    use super::*;

    pub const FUSE_TICKS: i32 = 80;
    pub const LIT_BIT: u8 = 1;

    pub fn is_lit(metadata: u8) -> bool {
        metadata & LIT_BIT != 0
    }

    pub fn mark_lit(world_map: &mut World, pos: BlockPos) {
        if world_map.get_block(pos) != Block::TNT {
            return;
        }
        let meta = world_map.get_block_metadata(pos) | LIT_BIT;
        world_map.set_block_metadata(pos, meta);
    }

    pub fn prime(world_map: &mut World, pos: BlockPos, fuse: i32) {
        world_map.primed.push(PrimedTnt { pos, fuse });
    }

    pub fn prime_by_player(world_map: &mut World, pos: BlockPos) {
        prime(world_map, pos, FUSE_TICKS);
        // PORT-STUB: the fuse sound is part of the unported sound sinks.
    }

    pub fn prime_by_explosion(world_map: &mut World, pos: BlockPos, rand: &mut JavaRandom) {
        let shortened = rand.next_int_bound(FUSE_TICKS / 4) + FUSE_TICKS / 8;
        prime(world_map, pos, shortened);
    }
}

pub mod block_update {
    use super::*;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Placement {
        pub pos: BlockPos,
        pub face: Side,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Pillow {
        pub at: [i32; 3],
        pub metadata: u8,
    }

    pub fn placement_target(world_map: &World, pos: BlockPos, face: Side) -> Placement {
        if world_map.get_block(pos) == Block::SNOW_LAYER {
            return Placement { pos, face: Side::Down };
        }
        let step = face.step();
        Placement {
            pos: pos.offset(step[0], step[1], step[2]),
            face,
        }
    }

    pub fn can_place_on_side(world_map: &World, _pos: BlockPos, id: Block, face: Side) -> bool {
        let _ = (world_map, face);
        // PORT-STUB: full placement rules live in the unported world layer.
        !is_rail(id) || true
    }

    pub fn placement_metadata(world_map: &World, pos: BlockPos, id: Block, face: Side, metadata: u8) -> u8 {
        let _ = (world_map, pos, id, face);
        metadata
    }

    pub fn bed_pillow_at(world_map: &World, pos: BlockPos) -> Option<Pillow> {
        if world_map.get_block(pos) != Block::BED {
            return None;
        }
        Some(Pillow {
            at: [pos.x, pos.y, pos.z],
            metadata: world_map.get_block_metadata(pos),
        })
    }

    pub fn set_bed_occupied(world_map: &mut World, pos: BlockPos, occupied: bool) {
        let metadata = world_map.get_block_metadata(pos);
        let bit = 8u8;
        let next = if occupied { metadata | bit } else { metadata & !bit };
        world_map.set_block_metadata_with_notify(pos, next);
    }

    pub fn bed_respawn_spot(world_map: &World, pos: BlockPos, skip: i32) -> Option<[i32; 3]> {
        let _ = skip;
        if world_map.get_block(pos) != Block::BED {
            return None;
        }
        Some([pos.x, pos.y, pos.z])
    }

    pub fn toggle_door(world_map: &mut World, pos: BlockPos) {
        let metadata = world_map.get_block_metadata(pos);
        let _ = world_map.set_block_metadata_with_notify(pos, metadata ^ 4);
    }

    pub fn toggle_trapdoor(world_map: &mut World, pos: BlockPos) {
        let metadata = world_map.get_block_metadata(pos);
        let _ = world_map.set_block_metadata_with_notify(pos, metadata ^ 4);
    }

    pub fn place_door(world_map: &mut World, pos: BlockPos, id: Block, yaw: f32) -> bool {
        let _ = (world_map, pos, id, yaw);
        // PORT-STUB: door placement rules live in the unported world layer.
        false
    }

    pub fn place_bed(world_map: &mut World, pos: BlockPos, yaw: f32) -> bool {
        let _ = (world_map, pos, yaw);
        // PORT-STUB: bed placement rules live in the unported world layer.
        false
    }

    pub fn scoop_liquid(world_map: &mut World, pos: BlockPos) -> Option<item::Fill> {
        if world_map.get_block_metadata(pos) != 0 {
            return None;
        }
        let filled = match world_map.get_block(pos).material() {
            Material::Water => item::Fill::Water,
            Material::Lava => item::Fill::Lava,
            _ => return None,
        };
        world_map.set_block_with_notify(pos, Block::AIR);
        Some(filled)
    }

    pub fn pour_liquid(world_map: &mut World, pos: BlockPos, fill: item::Fill) -> bool {
        let Some(poured) = fill.poured() else { return false };
        let target = world_map.get_block(pos);
        if target != Block::AIR && target.material().is_solid() {
            return false;
        }
        world_map.set_block_with_notify(pos, Block::from_id(poured.raw()));
        true
    }
}

pub mod redstone {
    use super::*;

    pub fn activate(world_map: &mut World, pos: BlockPos) -> bool {
        let _ = (world_map, pos);
        // PORT-STUB: the redstone engine is not ported.
        false
    }
}

pub mod portal {
    use super::*;

    pub fn place_into(world_map: &mut World, rand: &mut JavaRandom, at: Vec3) -> Vec3 {
        let _ = (world_map, rand);
        // PORT-STUB: portal placement is not ported; the target stands in place.
        at
    }
}

pub mod farming {
    use super::*;

    pub fn apply_bone_meal(world_map: &mut World, pos: BlockPos) -> bool {
        let _ = (world_map, pos);
        // PORT-STUB: bone meal growth is not ported.
        false
    }
}

pub mod jukebox {
    use super::*;

    pub fn insert_record(world_map: &mut World, pos: BlockPos, record: Item) {
        let _ = (world_map, pos, record);
        // PORT-STUB: record playback is not ported.
    }
}


pub use rosebed_chunk::chunk_payload;
