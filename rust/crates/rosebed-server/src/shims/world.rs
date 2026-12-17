//! The world-facing half of the server adapter.
//!
//! Block, item, chunk, chunk-payload, map, sign, note data and dimension types
//! come from the real `rosebed-block`, `rosebed-item`, `rosebed-chunk`,
//! `rosebed-inventory`, `rosebed-map`, `rosebed-tiles` and `rosebed-core`
//! ports.
//!
//! The world container itself is [`rosebed_world::world::World`], adopted in
//! full for chunk storage, block access, lighting, time/weather, maps and the
//! primed-TNT list. [`World`] is a thin adapter over it that only keeps the
//! tile-entity stores:
//!
//! - `rosebed-world`'s chest/furnace/dispenser records carry its own
//!   `stack_shim::Stack`, while the server's window model points one slot table
//!   at the player inventory, the crafting grids and the tile stores at once,
//!   and those all use `rosebed_inventory::inventory::Stack`. Rust cannot give
//!   one raw pointer two pointee types, so the three stores stay typed with the
//!   inventory stack and live next to the real world.
//! - the sign and note records stay the real `rosebed-tiles` types for the
//!   same reason: `rosebed-world` still carries its own copies of them behind
//!   its stack shim.
//!
//! The world-coupled helpers stay local where the real port takes its own
//! concrete `World` shim (`tnt`, `portal`, `farming`); `redstone` moves this
//! world into `rosebed-redstone`'s wrapper for the call, `note` and `jukebox`
//! delegate to the real `rosebed-world` methods, and `block_update` uses the
//! real `rosebed-world` placement subset where it can.

use std::collections::HashMap;
use std::ops::{Deref, DerefMut};

use rosebed_core::math::Vec3;
pub use rosebed_core::world::block_pos::BlockPos;
pub use rosebed_core::world::dimension::Dimension;
pub use rosebed_core::world::java_random::JavaRandom;
pub use rosebed_core::world::weather::Weather;

pub fn floor_div(value: i32, divisor: i32) -> i32 {
    value.div_euclid(divisor)
}

pub fn floor_mod(value: i32, divisor: i32) -> i32 {
    value.rem_euclid(divisor)
}

// ---------------------------------------------------------------------------
// Blocks, items and stacks
// ---------------------------------------------------------------------------

pub mod block {
    // The real block registry, ported in `rosebed-block`, is used directly.
    pub use rosebed_block::block::{
        bed_facing_from_yaw, bed_is_occupied, bed_pillow_bit, bed_step, door_facing_from_yaw,
        door_hinge_step, door_is_top, door_open_bit, door_top_bit, is_rail,
        sign_post_facing_from_yaw, trapdoor_open_bit, Block, Material, Side,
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
    const LADDER: Block = Block::ladder;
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

/// Converts the server's stack to the one `rosebed-world` stores in its tile
/// entities and dropped-block list. Both wrap the same real `Block`/`Item`
/// registries; only the nominal wrapper differs.
pub fn to_world_stack(stack: Stack) -> rosebed_world::stack_shim::Stack {
    rosebed_world::stack_shim::Stack {
        id: to_world_id(stack.id),
        count: stack.count,
        meta: stack.meta,
    }
}

fn to_world_id(id: Id) -> rosebed_world::stack_shim::Id {
    match id {
        Id::Block(block) => rosebed_world::stack_shim::Id::Block(block),
        Id::Item(item) => rosebed_world::stack_shim::Id::Item(item),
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

pub use rosebed_world::world::{ChunkCoord, PrimedTnt};

// `rosebed-world`'s `ChestPair` carries the same fields but has no
// `PartialEq`/`Eq`, which `session::Open` derives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChestPair {
    pub upper: BlockPos,
    pub lower: Option<BlockPos>,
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

/// PORT-STUB: adapter over the real [`rosebed_world::world::World`].
///
/// Everything is delegated through `Deref`/`DerefMut`; the only local state is
/// the tile-entity stores listed in the module docs, which cannot live in the
/// real world because their stack type is `rosebed-inventory`'s while
/// `rosebed-world`'s tiles use its own `stack_shim::Stack`. The real world's
/// own tile maps stay empty.
pub struct World {
    pub inner: rosebed_world::world::World,
    pub signs: HashMap<BlockPos, sign::Sign>,
    pub notes: HashMap<BlockPos, note::Note>,
    pub furnaces: HashMap<BlockPos, Furnace>,
    pub chests: HashMap<BlockPos, Chest>,
    pub dispensers: HashMap<BlockPos, Dispenser>,
}

impl Default for World {
    fn default() -> World {
        World {
            inner: rosebed_world::world::World::default(),
            signs: HashMap::new(),
            notes: HashMap::new(),
            furnaces: HashMap::new(),
            chests: HashMap::new(),
            dispensers: HashMap::new(),
        }
    }
}

impl Deref for World {
    type Target = rosebed_world::world::World;

    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl DerefMut for World {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.inner
    }
}

// The real block registry's activation hooks receive a `WorldAccess`; the
// server world provides its `setBlockWithNotify` equivalent through the real
// world.
impl rosebed_block::world::WorldAccess for World {
    fn set_block_with_notify(&mut self, pos: BlockPos, block: Block) {
        rosebed_world::world::World::set_block_with_notify(&mut self.inner, pos, block);
    }
}

impl World {
    pub fn init() -> World {
        World::default()
    }

    pub fn deinit(&mut self) {
        self.inner.deinit();
        self.signs.clear();
        self.notes.clear();
        self.furnaces.clear();
        self.chests.clear();
        self.dispensers.clear();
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

    pub fn chest_pair_at(&mut self, pos: BlockPos) -> ChestPair {
        let pair = self.inner.chest_pair_at(pos);
        ChestPair {
            upper: pair.upper,
            lower: pair.lower,
        }
    }

    pub fn can_place_chest_at(&mut self, pos: BlockPos) -> bool {
        self.inner.can_place_chest_at(pos)
    }

    pub fn chest_is_blocked(&mut self, pos: BlockPos) -> bool {
        self.inner.chest_is_blocked(pos)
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
}

// ---------------------------------------------------------------------------
// Generator
// ---------------------------------------------------------------------------

/// Adapter over `rosebed-terrain`'s real generator.
///
/// `rosebed-terrain::generator::Generator` is written against its own
/// `shim::chunk::Chunk`/`shim::world::World` containers and its own `Dimension`
/// enum. The containers hold the same real `rosebed-chunk`/`rosebed-world`
/// data, so each pass mirrors the chunk/world in, runs the real generation and
/// copies the result back; the dimension converts at the boundary.
pub struct Generator {
    inner: rosebed_terrain::generator::Generator,
}

impl Generator {
    fn to_terrain(which: Dimension) -> rosebed_terrain::generator::Dimension {
        match which {
            Dimension::Overworld => rosebed_terrain::generator::Dimension::Overworld,
            Dimension::Nether => rosebed_terrain::generator::Dimension::Nether,
        }
    }

    fn from_terrain(which: rosebed_terrain::generator::Dimension) -> Dimension {
        match which {
            rosebed_terrain::generator::Dimension::Overworld => Dimension::Overworld,
            rosebed_terrain::generator::Dimension::Nether => Dimension::Nether,
        }
    }

    pub fn init(dimension: Dimension, seed: i64) -> Generator {
        Generator {
            inner: rosebed_terrain::generator::Generator::new(Self::to_terrain(dimension), seed),
        }
    }

    pub fn deinit(&mut self) {}

    pub fn dimension(&self) -> Dimension {
        Self::from_terrain(self.inner.dimension())
    }

    pub fn world_seed(&self) -> i64 {
        self.inner.world_seed()
    }
}

// `rosebed_world::World` drives its generator through this trait; the terrain
// generator behind the adapter has the same passes, so each call mirrors the
// containers, runs the real pass and copies the result back.
impl rosebed_world::generator_shim::Generator for Generator {
    fn generate_shape(&mut self, chunk: &mut Chunk) {
        let mut mirror = rosebed_terrain::shim::chunk::Chunk::new(chunk.x, chunk.z);
        *mirror = chunk.clone();
        self.inner.generate_shape(&mut mirror);
        *chunk = (*mirror).clone();
    }

    fn decorate_chunk(&mut self, world: &mut rosebed_world::world::World, chunk_x: i32, chunk_z: i32) {
        let mut mirror = rosebed_terrain::shim::world::World::new();
        for (coord, chunk) in &world.chunks {
            let mut wrapped = rosebed_terrain::shim::chunk::Chunk::new(coord.x, coord.z);
            *wrapped = chunk.clone();
            mirror.chunks.insert((coord.x, coord.z), wrapped);
        }
        let _ = self.inner.decorate_chunk(&mut mirror, chunk_x, chunk_z);
        for (coord, chunk) in &mut world.chunks {
            let Some(source) = mirror.chunks.get(&(coord.x, coord.z)) else {
                continue;
            };
            *chunk = (**source).clone();
        }
    }

    fn sample_climate(&mut self, x: i32, z: i32) -> rosebed_worldgen::climate::Sample {
        self.inner.sample_climate(x, z)
    }
}

// ---------------------------------------------------------------------------
// Submodules
// ---------------------------------------------------------------------------

// The real world map data and the real tile-entity sign are used directly.
pub use rosebed_map::map;
pub use rosebed_tiles::sign;

/// Converts the canonical dimension to the map crate's own copy.
pub fn to_map_dimension(dimension: Dimension) -> map::Dimension {
    match dimension {
        Dimension::Overworld => map::Dimension::Overworld,
        Dimension::Nether => map::Dimension::Nether,
    }
}

pub mod note {
    use super::*;

    // The real note data and its pure helpers, ported in `rosebed-tiles`.
    pub use rosebed_tiles::note::{pitch_of, Instrument, Note};

    pub const PITCH_COUNT: u8 = rosebed_tiles::note::pitch_count;

    /// PORT-STUB: `rosebed-tiles`' note triggers take its own `World` shim;
    /// the server world is a different type, so the block-level bookkeeping is
    /// kept here. Playback goes through the real `rosebed-world` `play_note_at`.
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
        let pitch = world_map.add_note(pos).note;
        world_map.play_note_at(pos, instrument, pitch);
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
        // PORT-STUB: `rosebed-world` has the sound sink the real
        // `primeByPlayer` calls, but this server installs none and
        // `rosebed-net` has no sound packet, so the fuse stays silent.
    }

    pub fn prime_by_explosion(world_map: &mut World, pos: BlockPos, rand: &mut JavaRandom) {
        let shortened = rand.next_int_bound(FUSE_TICKS / 4) + FUSE_TICKS / 8;
        prime(world_map, pos, shortened);
    }
}

pub mod block_update {
    use super::*;
    use super::block::{
        bed_facing_from_yaw, bed_pillow_bit, bed_step, door_facing_from_yaw, door_hinge_step,
        door_is_top, door_open_bit, door_top_bit, trapdoor_open_bit,
    };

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

    pub fn can_place_on_side(world_map: &World, pos: BlockPos, id: Block, face: Side) -> bool {
        let _ = face;
        if matches!(
            id,
            Block::LEVER | Block::BUTTON | Block::ladder | Block::TRAPDOOR
        ) {
            // PORT-STUB: the side-specific support rules (lever/button on a
            // face, ladder backing, trapdoor facing) live in
            // `rosebed-block-update`. It now uses the real `rosebed-block`
            // ids and `rosebed-chunk` storage, but still drives its own
            // `World` container, which cannot hold this world.
            return true;
        }
        // The real `canPlaceAt` subset that only needs block queries is
        // already ported against this world in `rosebed-world`.
        rosebed_world::behavior_shims::block_update::can_place_at(world_map, pos, id)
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
        let id = world_map.get_block(pos);
        let metadata = world_map.get_block_metadata(pos);

        if door_is_top(metadata) {
            if world_map.get_block(pos.offset(0, -1, 0)) == id {
                toggle_door(world_map, pos.offset(0, -1, 0));
            }
            return;
        }

        if world_map.get_block(pos.offset(0, 1, 0)) == id {
            world_map.set_block_metadata_with_notify(
                pos.offset(0, 1, 0),
                (metadata ^ door_open_bit) + door_top_bit,
            );
        }
        world_map.set_block_metadata_with_notify(pos, metadata ^ door_open_bit);
        world_map.play_door_toggle(pos);
    }

    pub fn toggle_trapdoor(world_map: &mut World, pos: BlockPos) {
        let metadata = world_map.get_block_metadata(pos);
        world_map.set_block_metadata_with_notify(pos, metadata ^ trapdoor_open_bit);
        world_map.play_door_toggle(pos);
    }

    pub fn can_place_door_at(world_map: &World, pos: BlockPos) -> bool {
        if pos.y < 1 || pos.y + 1 >= rosebed_chunk::chunk::HEIGHT as i32 {
            return false;
        }
        if !world_map.get_block(pos.offset(0, -1, 0)).is_opaque_cube() {
            return false;
        }
        world_map.get_block(pos).is_replaceable()
            && world_map.get_block(pos.offset(0, 1, 0)).is_replaceable()
    }

    fn normal_cubes_beside(world_map: &World, pos: BlockPos) -> u8 {
        let mut count = 0;
        if world_map.get_block(pos).is_opaque_cube() {
            count += 1;
        }
        if world_map.get_block(pos.offset(0, 1, 0)).is_opaque_cube() {
            count += 1;
        }
        count
    }

    fn door_beside(world_map: &World, pos: BlockPos, id: Block) -> bool {
        world_map.get_block(pos) == id || world_map.get_block(pos.offset(0, 1, 0)) == id
    }

    pub fn place_door(world_map: &mut World, pos: BlockPos, id: Block, yaw: f32) -> bool {
        if !can_place_door_at(world_map, pos) {
            return false;
        }

        let facing = door_facing_from_yaw(yaw);
        let step = door_hinge_step(facing);
        let behind = BlockPos::new(pos.x - step[0], pos.y, pos.z - step[1]);
        let ahead = BlockPos::new(pos.x + step[0], pos.y, pos.z + step[1]);

        let behind_solid = normal_cubes_beside(world_map, behind);
        let ahead_solid = normal_cubes_beside(world_map, ahead);
        let behind_door = door_beside(world_map, behind, id);
        let ahead_door = door_beside(world_map, ahead, id);

        let hinged_right = (behind_door && !ahead_door) || ahead_solid > behind_solid;
        let metadata = if hinged_right {
            (facing.wrapping_sub(1) & 3) + door_open_bit
        } else {
            facing
        };

        world_map.set_block_and_metadata_with_notify(pos, id, metadata);
        world_map.set_block_and_metadata_with_notify(
            pos.offset(0, 1, 0),
            id,
            metadata + door_top_bit,
        );
        true
    }

    pub fn can_place_bed_at(world_map: &World, pos: BlockPos, facing: u8) -> bool {
        let step = bed_step(facing);
        if !world_map.get_block(pos).is_replaceable() {
            return false;
        }
        if !world_map
            .get_block(pos.offset(step[0], 0, step[1]))
            .is_replaceable()
        {
            return false;
        }
        if !world_map.get_block(pos.offset(0, -1, 0)).is_opaque_cube() {
            return false;
        }
        world_map
            .get_block(pos.offset(step[0], -1, step[1]))
            .is_opaque_cube()
    }

    pub fn place_bed(world_map: &mut World, pos: BlockPos, yaw: f32) -> bool {
        let facing = bed_facing_from_yaw(yaw);
        if !can_place_bed_at(world_map, pos, facing) {
            return false;
        }

        let step = bed_step(facing);
        world_map.set_block_and_metadata_with_notify(pos, Block::BED, facing);
        world_map.set_block_and_metadata_with_notify(
            pos.offset(step[0], 0, step[1]),
            Block::BED,
            facing + bed_pillow_bit,
        );
        true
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
        world_map.set_block_with_notify(pos, Block::from_id(poured.id()));
        true
    }
}

pub mod redstone {
    use super::*;

    pub fn activate(world_map: &mut World, pos: BlockPos) -> bool {
        // `rosebed-redstone` drives its own `World`, but that type is the real
        // `rosebed-world` world plus the redstone callback glue its
        // `behavior_shims` cannot provide. The wrapper adds no state of its
        // own, so the world moves across for the call and back afterwards.
        let mut redstone_world = rosebed_redstone::redstone::world::World::init();
        std::mem::swap(&mut *redstone_world, &mut world_map.inner);
        let activated = rosebed_redstone::redstone::activate(&mut redstone_world, pos);
        std::mem::swap(&mut *redstone_world, &mut world_map.inner);
        activated
    }
}

pub mod portal {
    use super::*;

    pub fn place_into(world_map: &mut World, rand: &mut JavaRandom, at: Vec3) -> Vec3 {
        let _ = (world_map, rand);
        // PORT-STUB: `rosebed-nether`'s portal entry points are the real port,
        // but they take their own `shim::world::World` (a local chunk map with
        // its own metadata and notification chain), which cannot hold this
        // world. The target stands in place.
        at
    }
}

pub mod farming {
    use super::*;

    pub fn apply_bone_meal(world_map: &mut World, pos: BlockPos) -> bool {
        let _ = (world_map, pos);
        // PORT-STUB: `rosebed-block-behavior`'s `farming::apply_bone_meal` is
        // the real port, but it takes that crate's own `shims::world::World`
        // (local chunk map and random source), which cannot hold this world.
        false
    }
}

pub mod jukebox {
    use super::*;

    pub fn insert_record(world_map: &mut World, pos: BlockPos, record: Item) {
        world_map.add_jukebox(pos).record = Some(record);
        world_map.set_block_metadata_with_notify(pos, 1);
        world_map.play_aux_sfx(
            rosebed_world::world::AuxSfx::RecordPlay,
            pos,
            record.raw() as i32,
        );
    }
}


pub use rosebed_chunk::chunk_payload;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn activating_a_lever_runs_the_real_redstone_engine_on_the_same_world() {
        let mut world = World::init();
        world.create_chunk(0, 0);
        let at = BlockPos::new(8, 64, 8);
        world.set_block_with_notify(at.offset(0, -1, 0), Block::stone);
        world.set_block_with_notify(at, Block::lever);
        world.set_block_metadata(at, 0);

        assert!(redstone::activate(&mut world, at));

        // The lever flipped to powered and the world came back from the
        // `rosebed-redstone` wrapper with its chunk and block intact.
        assert_eq!(rosebed_block::block::power_bit, world.get_block_metadata(at));
        assert_eq!(Block::lever, world.get_block(at));
        assert_eq!(1, world.chunks.len());
    }
}
