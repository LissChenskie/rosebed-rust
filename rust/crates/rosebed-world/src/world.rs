//! Port of `src/world/World.zig`.
//!
//! The central in-memory world: chunk storage, block access, lighting hooks,
//! tile-entity bookkeeping, scheduled and random ticking, saving hooks and
//! spawn helpers.
//!
//! Zig error handling is adapted the way the rest of the Rust port does it:
//! allocation failures abort in Rust, so methods that only fail with
//! `std.mem.Allocator.Error` in Zig are infallible here. The save/load methods,
//! which really do fail on I/O, return [`std::io::Result`].

use std::collections::{HashMap, HashSet};

use rosebed_core::math::{Aabb, Vec3, util as math_util};
use rosebed_core::world::block_pos::BlockPos;
use rosebed_core::world::java_random::JavaRandom;
use rosebed_core::world::nbt::{self, Compound, Tag};
use rosebed_core::world::weather::{FLASH_TICKS, Weather};

use crate::assets_shim as assets;
use crate::behavior_shims::{block_update, fluid, leaf_decay, portal, rail, redstone, tnt};
use rosebed_block::block::{self, Block, Side};
use rosebed_chunk::chunk::{Chunk, HEIGHT, WIDTH};
use rosebed_worldgen::biome::{self, Biome};

use crate::stack_shim::{Id, Stack};
use crate::generator_shim::Generator;
use crate::light_bridge as light;
use rosebed_map::map;
use crate::save_adapter::Save;
use crate::tile_shims::{chest, dispenser, furnace, jukebox, mob_spawner, note, piston, sign};

const LOAD_RADIUS: i32 = 8;
const RANDOM_TICK_CHUNK_RADIUS: i32 = 9;

// ---------------------------------------------------------------------------
// Public data types
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub struct Persistence {
    pub handle: *mut Save,
}

#[derive(Clone, Copy)]
pub struct EntityIo {
    pub context: *mut (),
    pub collect: fn(*mut (), i32, i32, &mut Vec<Tag>),
    pub restore: fn(*mut (), Compound),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ChunkCoord {
    pub x: i32,
    pub z: i32,
}

impl ChunkCoord {
    pub fn new(x: i32, z: i32) -> ChunkCoord {
        ChunkCoord { x, z }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DroppedBlock {
    pub pos: BlockPos,
    pub stack: Stack,
}

#[derive(Clone, Copy, Debug)]
pub struct Dispensed {
    pub pos: BlockPos,
    pub step: [i32; 2],
    pub stack: Stack,
}

#[derive(Clone, Copy, Debug)]
pub struct FallingBlock {
    pub pos: BlockPos,
    pub id: Block,
}

#[derive(Clone, Copy, Debug)]
pub struct PrimedTnt {
    pub pos: BlockPos,
    pub fuse: i32,
}

#[derive(Clone, Copy, Debug)]
pub struct TorchUpdate {
    pub pos: BlockPos,
    pub time: i64,
}

#[derive(Clone, Copy)]
pub struct Access {
    pub context: *mut (),
    pub mark_block_needs_update: fn(*mut (), BlockPos),
    pub update_all_renderers: fn(*mut ()),
}

#[derive(Clone, Copy)]
pub struct EntityProbe {
    pub context: *mut (),
    pub any_in_box: fn(*mut (), Aabb, bool) -> bool,
    pub closest_player: Option<fn(*mut (), Vec3, f64) -> Option<Vec3>>,
}

#[derive(Clone, Copy)]
pub struct SoundSink {
    pub context: *mut (),
    pub play_sound: fn(*mut (), assets::Sound, Vec3, f32, f32),
    pub play_record: fn(*mut (), Option<&[u8]>, BlockPos),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum AuxSfx {
    DispenserDispense = 1000,
    DispenserFail = 1001,
    DispenserLaunch = 1002,
    DoorToggle = 1003,
    Fizz = 1004,
    RecordPlay = 1005,
    DispenserSmoke = 2000,
    BlockBreak = 2001,
}

impl AuxSfx {
    pub fn from_id(id: i32) -> Option<AuxSfx> {
        match id {
            1000 => Some(AuxSfx::DispenserDispense),
            1001 => Some(AuxSfx::DispenserFail),
            1002 => Some(AuxSfx::DispenserLaunch),
            1003 => Some(AuxSfx::DoorToggle),
            1004 => Some(AuxSfx::Fizz),
            1005 => Some(AuxSfx::RecordPlay),
            2000 => Some(AuxSfx::DispenserSmoke),
            2001 => Some(AuxSfx::BlockBreak),
            _ => None,
        }
    }
}

#[derive(Clone, Copy)]
pub struct AuxSfxSink {
    pub context: *mut (),
    pub play: fn(*mut (), AuxSfx, BlockPos, i32),
}

#[derive(Clone, Copy)]
pub struct NoteSink {
    pub context: *mut (),
    pub play_note: fn(*mut (), BlockPos, note::Instrument, u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScheduledTick {
    pub pos: BlockPos,
    pub id: Block,
    pub time: i64,
}

impl ScheduledTick {
    fn key(self) -> ScheduledTickKey {
        ScheduledTickKey {
            pos: self.pos,
            id: self.id,
        }
    }

    fn soonest_first(a: &ScheduledTick, b: &ScheduledTick) -> std::cmp::Ordering {
        a.time.cmp(&b.time)
    }

    pub fn new(pos: BlockPos, id: Block, time: i64) -> ScheduledTick {
        ScheduledTick { pos, id, time }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ScheduledTickKey {
    pub pos: BlockPos,
    pub id: Block,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Difficulty {
    Peaceful = 0,
    Easy = 1,
    #[default]
    Normal = 2,
    Hard = 3,
}

impl Difficulty {
    pub fn label(self) -> &'static str {
        match self {
            Difficulty::Peaceful => "Peaceful",
            Difficulty::Easy => "Easy",
            Difficulty::Normal => "Normal",
            Difficulty::Hard => "Hard",
        }
    }

    pub fn next(self) -> Difficulty {
        match self {
            Difficulty::Peaceful => Difficulty::Easy,
            Difficulty::Easy => Difficulty::Normal,
            Difficulty::Normal => Difficulty::Hard,
            Difficulty::Hard => Difficulty::Peaceful,
        }
    }

    pub fn at_least(self, floor: Difficulty) -> bool {
        self as u8 >= floor as u8
    }

    pub fn scale_hostile_damage(self, amount: i32) -> i32 {
        match self {
            Difficulty::Peaceful => 0,
            Difficulty::Easy => amount / 3 + 1,
            Difficulty::Normal => amount,
            Difficulty::Hard => amount * 3 / 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecorateStep {
    Generated,
    Decorated,
    Done,
}

#[derive(Clone, Copy, Debug)]
pub struct ChestPair {
    pub upper: BlockPos,
    pub lower: Option<BlockPos>,
}

impl ChestPair {
    pub fn new(upper: BlockPos, lower: Option<BlockPos>) -> ChestPair {
        ChestPair { upper, lower }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PistonShove {
    pub pos: BlockPos,
    pub state: piston::Moving,
    pub progress: f32,
    pub amount: f32,
}

// ---------------------------------------------------------------------------
// World
// ---------------------------------------------------------------------------

pub struct World {
    pub chunks: HashMap<ChunkCoord, Chunk>,
    pub decorated: HashSet<ChunkCoord>,
    pub scheduled: Vec<ScheduledTick>,
    pub scheduled_keys: HashSet<ScheduledTickKey>,
    pub due: Vec<ScheduledTick>,
    pub changed: Vec<BlockPos>,
    pub dropped: Vec<DroppedBlock>,
    pub falling: Vec<FallingBlock>,
    pub primed: Vec<PrimedTnt>,
    pub burnt_out: Vec<BlockPos>,
    pub evaporated: Vec<BlockPos>,
    pub rand: JavaRandom,
    pub update_lcg: i32,
    pub sound_counter: i32,
    pub time: i64,
    pub difficulty: Difficulty,
    pub pvp: bool,
    pub skylight_subtracted: u8,
    pub scheduled_updates_are_immediate: bool,
    pub editing_blocks: bool,
    pub brightness: [f32; 16],
    pub torch_updates: Vec<TorchUpdate>,
    pub entity_probe: Option<EntityProbe>,
    pub remote: bool,
    pub sound_sink: Option<SoundSink>,
    pub note_sink: Option<NoteSink>,
    pub aux_sfx_sink: Option<AuxSfxSink>,
    pub weather: Weather,
    pub has_sky: bool,
    pub strikes: Vec<BlockPos>,
    pub access: Option<Access>,
    pub persistence: Option<Persistence>,
    pub entity_io: Option<EntityIo>,
    pub save_queue: Vec<ChunkCoord>,
    pub furnaces: HashMap<BlockPos, furnace::Furnace>,
    pub chests: HashMap<BlockPos, chest::Chest>,
    pub signs: HashMap<BlockPos, sign::Sign>,
    pub maps: HashMap<i16, map::MapData>,
    pub next_map_id: Option<i16>,
    pub jukeboxes: HashMap<BlockPos, jukebox::Jukebox>,
    pub notes: HashMap<BlockPos, note::Note>,
    pub dispensers: HashMap<BlockPos, dispenser::Dispenser>,
    pub mob_spawners: HashMap<BlockPos, mob_spawner::MobSpawner>,
    pub pistons: HashMap<BlockPos, piston::Moving>,
    pub furnace_updates: Vec<BlockPos>,
    pub chest_updates: Vec<BlockPos>,
    pub jukebox_updates: Vec<BlockPos>,
    pub note_updates: Vec<BlockPos>,
    pub spawner_updates: Vec<BlockPos>,
    pub dispenser_updates: Vec<BlockPos>,
    pub dispensed: Vec<Dispensed>,
    pub piston_updates: Vec<BlockPos>,
    pub piston_shoves: Vec<PistonShove>,
}

impl Default for World {
    fn default() -> Self {
        World {
            chunks: HashMap::new(),
            decorated: HashSet::new(),
            scheduled: Vec::new(),
            scheduled_keys: HashSet::new(),
            due: Vec::new(),
            changed: Vec::new(),
            dropped: Vec::new(),
            falling: Vec::new(),
            primed: Vec::new(),
            burnt_out: Vec::new(),
            evaporated: Vec::new(),
            rand: JavaRandom::new(0),
            update_lcg: 0,
            sound_counter: 0,
            time: 0,
            difficulty: Difficulty::Normal,
            pvp: true,
            skylight_subtracted: 0,
            scheduled_updates_are_immediate: false,
            editing_blocks: false,
            brightness: light::default_brightness_table(),
            torch_updates: Vec::new(),
            entity_probe: None,
            remote: false,
            sound_sink: None,
            note_sink: None,
            aux_sfx_sink: None,
            weather: Weather::default(),
            has_sky: true,
            strikes: Vec::new(),
            access: None,
            persistence: None,
            entity_io: None,
            save_queue: Vec::new(),
            furnaces: HashMap::new(),
            chests: HashMap::new(),
            signs: HashMap::new(),
            maps: HashMap::new(),
            next_map_id: None,
            jukeboxes: HashMap::new(),
            notes: HashMap::new(),
            dispensers: HashMap::new(),
            mob_spawners: HashMap::new(),
            pistons: HashMap::new(),
            furnace_updates: Vec::new(),
            chest_updates: Vec::new(),
            jukebox_updates: Vec::new(),
            note_updates: Vec::new(),
            spawner_updates: Vec::new(),
            dispenser_updates: Vec::new(),
            dispensed: Vec::new(),
            piston_updates: Vec::new(),
            piston_shoves: Vec::new(),
        }
    }
}

impl rosebed_block::world::WorldAccess for World {
    fn set_block_with_notify(&mut self, pos: BlockPos, block: Block) {
        World::set_block_with_notify(self, pos, block);
    }
}

impl World {
    pub const TICKS_PER_DAY: i64 = 24000;
    pub const MAX_TICKS_PER_UPDATE: usize = 1000;
    pub const RANDOM_TICK_SAMPLES: usize = 80;
    pub const LIGHTNING_ODDS: i32 = 100000;
    pub const SNOW_ODDS: i32 = 16;
    pub const FROST_LIGHT_LIMIT: u8 = 10;

    pub const CAVE_SOUND_RANGE: f64 = 8.0;
    pub const CAVE_SOUND_CLEARANCE_SQUARED: f64 = 4.0;
    pub const CAVE_SOUND_LIGHT_ROLL: i32 = 8;
    pub const CAVE_SOUND_VOLUME: f32 = 0.7;
    pub const CAVE_SOUND_INTERVAL: i32 = 12000;
    pub const CAVE_SOUND_FLOOR: i32 = 6000;

    pub const NOTE_VOLUME: f32 = 3.0;

    pub fn new() -> World {
        World::default()
    }

    pub fn init() -> World {
        World::default()
    }

    pub fn deinit(&mut self) {
        self.chunks.clear();
        self.decorated.clear();
        self.scheduled.clear();
        self.due.clear();
        self.scheduled_keys.clear();
        self.changed.clear();
        self.dropped.clear();
        self.falling.clear();
        self.primed.clear();
        self.burnt_out.clear();
        self.evaporated.clear();
        self.save_queue.clear();
        self.furnaces.clear();
        self.chests.clear();
        self.signs.clear();
        self.maps.clear();
        self.jukeboxes.clear();
        self.notes.clear();
        self.strikes.clear();
        self.note_updates.clear();
        self.spawner_updates.clear();
        self.dispensers.clear();
        self.mob_spawners.clear();
        self.pistons.clear();
        self.piston_updates.clear();
        self.piston_shoves.clear();
        self.furnace_updates.clear();
        self.chest_updates.clear();
        self.jukebox_updates.clear();
        self.dispenser_updates.clear();
        self.dispensed.clear();
        self.torch_updates.clear();
    }

    // -- time and weather --------------------------------------------------

    pub fn is_daytime(&self) -> bool {
        self.skylight_subtracted < 4
    }

    pub fn skip_to_dawn(&mut self) {
        let tomorrow = self.time + Self::TICKS_PER_DAY;
        self.time = tomorrow - tomorrow.rem_euclid(Self::TICKS_PER_DAY);
    }

    pub fn set_time(&mut self, time: i64) {
        let shift = time - self.time;
        for entry in &mut self.scheduled {
            entry.time += shift;
        }
        self.time = time;
    }

    pub fn celestial_angle(&self, partial_ticks: f32) -> f32 {
        let day_time: f32 = self.time.rem_euclid(Self::TICKS_PER_DAY) as f32;
        let mut fraction = (day_time + partial_ticks) / Self::TICKS_PER_DAY as f32 - 0.25;
        if fraction < 0.0 {
            fraction += 1.0;
        }
        if fraction > 1.0 {
            fraction -= 1.0;
        }

        let linear = fraction;
        let eased: f32 =
            1.0 - (((linear as f64 * std::f64::consts::PI).cos() + 1.0) / 2.0) as f32;
        linear + (eased - linear) / 3.0
    }

    pub fn calculate_skylight_subtracted(&self, partial_ticks: f32) -> u8 {
        let angle = self.celestial_angle(partial_ticks);
        let darkness = (1.0
            - (math_util::cos(angle * std::f32::consts::PI * 2.0) * 2.0 + 0.5))
            .clamp(0.0, 1.0);

        let mut daylight: f64 = (1.0 - darkness) as f64;
        daylight *= 1.0 - (self.weather.rain_strength(partial_ticks) * 5.0) as f64 / 16.0;
        daylight *= 1.0 - (self.weather.thunder_strength(partial_ticks) * 5.0) as f64 / 16.0;
        ((1.0 - daylight) * 11.0) as u8
    }

    pub fn tick_weather(&mut self) {
        if !self.has_sky {
            return;
        }
        self.weather.tick(&mut self.rand);
    }

    // -- terrain queries ---------------------------------------------------

    pub fn find_top_solid_block(&self, x: i32, z: i32) -> i32 {
        let mut y: i32 = HEIGHT as i32 - 1;
        while y > 0 {
            let material = self.get_block(BlockPos::new(x, y, z)).material();
            if material.is_solid() || material.is_liquid() {
                return y + 1;
            }
            y -= 1;
        }
        -1
    }

    pub fn can_block_be_rained_on(&self, pos: BlockPos) -> bool {
        if !self.weather.is_raining() {
            return false;
        }
        if !self.can_block_see_the_sky(pos) {
            return false;
        }
        if self.find_top_solid_block(pos.x, pos.z) > pos.y {
            return false;
        }
        self.biome_at(pos.x, pos.z).can_spawn_lightning_bolt()
    }

    // -- chunk storage -----------------------------------------------------

    pub fn get_chunk(&self, chunk_x: i32, chunk_z: i32) -> Option<&Chunk> {
        self.chunks.get(&ChunkCoord::new(chunk_x, chunk_z))
    }

    pub fn get_chunk_mut(&mut self, chunk_x: i32, chunk_z: i32) -> Option<&mut Chunk> {
        self.chunks.get_mut(&ChunkCoord::new(chunk_x, chunk_z))
    }

    pub fn create_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> &mut Chunk {
        self.chunks
            .entry(ChunkCoord::new(chunk_x, chunk_z))
            .or_insert_with(|| Chunk::init(chunk_x, chunk_z))
    }

    pub fn get_or_generate_chunk<G: Generator>(
        &mut self,
        generator: &mut G,
        chunk_x: i32,
        chunk_z: i32,
    ) -> &mut Chunk {
        if self.get_chunk(chunk_x, chunk_z).is_some() {
            return self.get_chunk_mut(chunk_x, chunk_z).unwrap();
        }

        if self.load_chunk(generator, chunk_x, chunk_z) {
            return self.get_chunk_mut(chunk_x, chunk_z).unwrap();
        }

        let chunk = self.create_chunk(chunk_x, chunk_z);
        generator.generate_shape(chunk);
        light::generate_skylight_map(chunk);
        chunk
    }

    fn restore_entity(&mut self, entity: Compound) {
        let Some(io) = self.entity_io else { return };
        (io.restore)(io.context, entity);
    }

    fn load_chunk<G: Generator>(
        &mut self,
        generator: &mut G,
        chunk_x: i32,
        chunk_z: i32,
    ) -> bool {
        let Some(persistence) = self.persistence else {
            return false;
        };
        let Ok(Some(found)) = (unsafe { (*persistence.handle).read_chunk(chunk_x, chunk_z) })
        else {
            return false;
        };
        let crate::save_adapter::Loaded {
            chunk: stored,
            entities,
            tile_entities,
            populated,
        } = found;

        let stored_entities = !entities.is_empty() || !tile_entities.is_empty();

        for entity in entities {
            if let Tag::Compound(compound) = entity {
                self.restore_entity(compound);
            }
        }
        for tile_entity in tile_entities {
            if let Tag::Compound(compound) = tile_entity {
                self.restore_tile_entity(compound);
            }
        }

        {
            let chunk = self.create_chunk(chunk_x, chunk_z);
            let climate =
                generator.sample_climate(chunk_x * WIDTH as i32, chunk_z * WIDTH as i32);
            *chunk = stored;
            chunk.stored_entities = stored_entities;
            for x in 0..WIDTH {
                for z in 0..WIDTH {
                    let i = x * WIDTH + z;
                    chunk.set_climate(
                        x as u32,
                        z as u32,
                        climate.temperature[i] as f32,
                        climate.humidity[i] as f32,
                    );
                }
            }
        }

        if populated {
            self.decorated.insert(ChunkCoord::new(chunk_x, chunk_z));
        }
        true
    }

    fn write_chunk_at(&mut self, coord: ChunkCoord) -> std::io::Result<bool> {
        let Some(persistence) = self.persistence else {
            return Ok(false);
        };
        if self.get_chunk(coord.x, coord.z).is_none() {
            return Ok(false);
        }

        let mut entities: Vec<Tag> = Vec::new();
        if let Some(io) = self.entity_io {
            (io.collect)(io.context, coord.x, coord.z, &mut entities);
        }

        let mut tile_entities: Vec<Tag> = Vec::new();
        self.collect_tile_entities(coord, &mut tile_entities);

        let holds_entities = !entities.is_empty() || !tile_entities.is_empty();
        let (modified, stored_entities) = {
            let chunk = self.get_chunk(coord.x, coord.z).unwrap();
            (chunk.modified, chunk.stored_entities)
        };
        if !modified && !stored_entities && !holds_entities {
            return Ok(false);
        }

        let populated = self.is_decorated(coord.x, coord.z);
        let time = self.time;
        {
            let chunk = self.get_chunk(coord.x, coord.z).unwrap();
            unsafe {
                (*persistence.handle).write_chunk(
                    chunk,
                    time,
                    populated,
                    &entities,
                    &tile_entities,
                )?;
            }
        }

        let chunk = self.get_chunk_mut(coord.x, coord.z).unwrap();
        chunk.modified = false;
        chunk.stored_entities = holds_entities;
        Ok(true)
    }

    pub fn save_loaded_chunks(&mut self) -> std::io::Result<()> {
        if self.persistence.is_none() {
            return Ok(());
        }

        let coords: Vec<ChunkCoord> = self.chunks.keys().copied().collect();
        for coord in coords {
            self.write_chunk_at(coord)?;
        }
        self.save_queue.clear();
        Ok(())
    }

    // -- maps ---------------------------------------------------------------

    pub fn map_file_name(id: i16) -> String {
        format!("map_{id}")
    }

    pub fn map_data(&mut self, id: i16) -> &mut map::MapData {
        if !self.maps.contains_key(&id) {
            let mut data = map::MapData::new(id);
            if let Some(store) = self.persistence {
                let name = Self::map_file_name(id);
                if let Ok(root) = unsafe { (*store.handle).read_data_tag(&name, true) } {
                    if let Tag::Compound(owned) = root {
                        if let Some(Tag::Compound(stored)) = owned.get(b"data".as_slice()) {
                            map::read_from_nbt(&mut data, stored);
                        }
                    }
                }
            }
            self.maps.insert(id, data);
        }
        self.maps.get_mut(&id).unwrap()
    }

    pub fn next_map_id(&mut self) -> i16 {
        if self.next_map_id.is_none() {
            self.next_map_id = Some(0);
            if let Some(store) = self.persistence {
                if let Ok(Tag::Compound(owned)) =
                    unsafe { (*store.handle).read_data_tag("idcounts", false) }
                {
                    if let Some(Tag::Short(stored)) = owned.get(b"map".as_slice()) {
                        self.next_map_id = Some(*stored + 1);
                    }
                }
            }
        }

        let claimed = self.next_map_id.unwrap();
        self.next_map_id = Some(claimed + 1);

        if let Some(store) = self.persistence {
            let mut counts = Compound::new();
            nbt::put_duped(&mut counts, b"map", Tag::Short(claimed));
            let _ = unsafe {
                (*store.handle).write_data_tag("idcounts", &Tag::Compound(counts), false)
            };
        }

        claimed
    }

    pub fn save_dirty_maps(&mut self) -> std::io::Result<()> {
        let Some(store) = self.persistence else {
            return Ok(());
        };

        let ids: Vec<i16> = self.maps.keys().copied().collect();
        for id in ids {
            if !self.maps.get(&id).unwrap().dirty {
                continue;
            }

            let mut body = Compound::new();
            map::write_to_nbt(self.maps.get(&id).unwrap(), &mut body);

            let mut root = Compound::new();
            nbt::put_duped(&mut root, b"data", Tag::Compound(body));

            let name = Self::map_file_name(id);
            if unsafe { (*store.handle).write_data_tag(&name, &Tag::Compound(root), true) }
                .is_err()
            {
                continue;
            }
            self.maps.get_mut(&id).unwrap().dirty = false;
        }
        Ok(())
    }

    // -- incremental saving -------------------------------------------------

    pub fn begin_save_round(&mut self) {
        self.save_queue.clear();
        if self.persistence.is_none() {
            return;
        }

        let coords: Vec<ChunkCoord> = self.chunks.keys().copied().collect();
        self.save_queue.extend(coords);
    }

    pub fn save_queued_chunks(&mut self, limit: usize) -> std::io::Result<usize> {
        let mut written = 0;
        while written < limit {
            let Some(coord) = self.save_queue.pop() else {
                break;
            };
            if self.write_chunk_at(coord)? {
                written += 1;
            }
        }
        Ok(self.save_queue.len())
    }

    // -- decoration ---------------------------------------------------------

    pub fn mark_decorated(&mut self, chunk_x: i32, chunk_z: i32) {
        self.decorated.insert(ChunkCoord::new(chunk_x, chunk_z));
    }

    pub fn forget_chunk(&mut self, chunk_x: i32, chunk_z: i32) {
        let coord = ChunkCoord::new(chunk_x, chunk_z);
        self.chunks.remove(&coord);
        self.decorated.remove(&coord);
    }

    pub fn is_decorated(&self, chunk_x: i32, chunk_z: i32) -> bool {
        self.decorated.contains(&ChunkCoord::new(chunk_x, chunk_z))
    }

    pub fn step_decorate<G: Generator>(
        &mut self,
        generator: &mut G,
        chunk_x: i32,
        chunk_z: i32,
    ) -> DecorateStep {
        if self.is_decorated(chunk_x, chunk_z) {
            return DecorateStep::Done;
        }

        for dx in -1..=1 {
            for dz in -1..=1 {
                if self.get_chunk(chunk_x + dx, chunk_z + dz).is_some() {
                    continue;
                }
                let _ = self.get_or_generate_chunk(generator, chunk_x + dx, chunk_z + dz);
                return DecorateStep::Generated;
            }
        }

        generator.decorate_chunk(self, chunk_x, chunk_z);
        self.decorated.insert(ChunkCoord::new(chunk_x, chunk_z));
        light::relight_chunk(self, chunk_x, chunk_z);
        DecorateStep::Decorated
    }

    pub fn ensure_decorated<G: Generator>(
        &mut self,
        generator: &mut G,
        chunk_x: i32,
        chunk_z: i32,
    ) {
        loop {
            let step = self.step_decorate(generator, chunk_x, chunk_z);
            if step != DecorateStep::Generated {
                return;
            }
        }
    }

    // -- block access -------------------------------------------------------

    fn floor_div(value: i32, divisor: i32) -> i32 {
        value.div_euclid(divisor)
    }

    fn floor_mod(value: i32, divisor: i32) -> i32 {
        value.rem_euclid(divisor)
    }

    fn local(pos: i32) -> u32 {
        Self::floor_mod(pos, WIDTH as i32) as u32
    }

    pub fn get_block(&self, pos: BlockPos) -> Block {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return Block::air;
        }
        let Some(chunk) = self.get_chunk(
            Self::floor_div(pos.x, WIDTH as i32),
            Self::floor_div(pos.z, WIDTH as i32),
        ) else {
            return Block::air;
        };
        chunk.get_block(
            Self::local(pos.x),
            pos.y as u32,
            Self::local(pos.z),
        )
    }

    pub fn biome_at(&self, x: i32, z: i32) -> Biome {
        let Some(chunk) = self.get_chunk(
            Self::floor_div(x, WIDTH as i32),
            Self::floor_div(z, WIDTH as i32),
        ) else {
            return Biome::Plains;
        };
        let local_x = Self::local(x);
        let local_z = Self::local(z);
        biome::classify(
            chunk.get_temperature(local_x, local_z) as f64,
            chunk.get_humidity(local_x, local_z) as f64,
        )
    }

    pub fn set_block(&mut self, pos: BlockPos, id: Block) {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return;
        }
        let Some(chunk) = self.get_chunk_mut(
            Self::floor_div(pos.x, WIDTH as i32),
            Self::floor_div(pos.z, WIDTH as i32),
        ) else {
            return;
        };
        chunk.set_block(Self::local(pos.x), pos.y as u32, Self::local(pos.z), id);
    }

    pub fn get_sky_light(&self, pos: BlockPos) -> u8 {
        if pos.y < 0 {
            return 0;
        }
        if pos.y >= HEIGHT as i32 {
            return 15;
        }
        let Some(chunk) = self.get_chunk(
            Self::floor_div(pos.x, WIDTH as i32),
            Self::floor_div(pos.z, WIDTH as i32),
        ) else {
            return 0;
        };
        chunk.get_sky_light(Self::local(pos.x), pos.y as u32, Self::local(pos.z))
    }

    pub fn set_sky_light(&mut self, pos: BlockPos, value: u8) {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return;
        }
        let Some(chunk) = self.get_chunk_mut(
            Self::floor_div(pos.x, WIDTH as i32),
            Self::floor_div(pos.z, WIDTH as i32),
        ) else {
            return;
        };
        chunk.set_sky_light(Self::local(pos.x), pos.y as u32, Self::local(pos.z), value);
    }

    pub fn get_block_light(&self, pos: BlockPos) -> u8 {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return 0;
        }
        let Some(chunk) = self.get_chunk(
            Self::floor_div(pos.x, WIDTH as i32),
            Self::floor_div(pos.z, WIDTH as i32),
        ) else {
            return 0;
        };
        chunk.get_block_light(Self::local(pos.x), pos.y as u32, Self::local(pos.z))
    }

    pub fn set_block_light(&mut self, pos: BlockPos, value: u8) {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return;
        }
        let Some(chunk) = self.get_chunk_mut(
            Self::floor_div(pos.x, WIDTH as i32),
            Self::floor_div(pos.z, WIDTH as i32),
        ) else {
            return;
        };
        chunk.set_block_light(Self::local(pos.x), pos.y as u32, Self::local(pos.z), value);
    }

    pub fn get_block_metadata(&self, pos: BlockPos) -> u8 {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return 0;
        }
        let Some(chunk) = self.get_chunk(
            Self::floor_div(pos.x, WIDTH as i32),
            Self::floor_div(pos.z, WIDTH as i32),
        ) else {
            return 0;
        };
        chunk.get_block_metadata(Self::local(pos.x), pos.y as u32, Self::local(pos.z))
    }

    pub fn set_block_metadata(&mut self, pos: BlockPos, value: u8) {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return;
        }
        let Some(chunk) = self.get_chunk_mut(
            Self::floor_div(pos.x, WIDTH as i32),
            Self::floor_div(pos.z, WIDTH as i32),
        ) else {
            return;
        };
        chunk.set_block_metadata(Self::local(pos.x), pos.y as u32, Self::local(pos.z), value);
    }

    pub fn can_block_see_the_sky(&self, pos: BlockPos) -> bool {
        let Some(chunk) = self.get_chunk(
            Self::floor_div(pos.x, WIDTH as i32),
            Self::floor_div(pos.z, WIDTH as i32),
        ) else {
            return false;
        };
        let height = chunk.get_height_value(Self::local(pos.x), Self::local(pos.z));
        pos.y >= height as i32
    }

    pub fn chunks_exist(
        &self,
        min_x: i32,
        min_y: i32,
        min_z: i32,
        max_x: i32,
        max_y: i32,
        max_z: i32,
    ) -> bool {
        if max_y < 0 || min_y >= HEIGHT as i32 {
            return false;
        }
        let width = WIDTH as i32;
        let mut chunk_x = Self::floor_div(min_x, width);
        while chunk_x <= Self::floor_div(max_x, width) {
            let mut chunk_z = Self::floor_div(min_z, width);
            while chunk_z <= Self::floor_div(max_z, width) {
                if self.get_chunk(chunk_x, chunk_z).is_none() {
                    return false;
                }
                chunk_z += 1;
            }
            chunk_x += 1;
        }
        true
    }

    // -- change notification ------------------------------------------------

    pub fn mark_changed(&mut self, pos: BlockPos) {
        self.changed.push(pos);
        if let Some(access) = self.access {
            (access.mark_block_needs_update)(access.context, pos);
        }
    }

    pub fn update_all_renderers(&mut self) {
        if let Some(access) = self.access {
            (access.update_all_renderers)(access.context);
        }
    }

    // -- sounds -------------------------------------------------------------

    pub fn play_ignite_at(&mut self, pos: BlockPos) {
        let pitch = self.rand.next_float() * 0.4 + 0.8;
        self.play_sound_effect(pos.center(), assets::sounds::fire::ignite, 1.0, pitch);
    }

    pub fn play_fizz_at(&mut self, pos: BlockPos) {
        let pitch = 2.6 + (self.rand.next_float() - self.rand.next_float()) * 0.8;
        self.play_sound_effect(pos.center(), assets::sounds::random::fizz, 0.5, pitch);
    }

    pub fn play_switch_click(&self, pos: BlockPos, y_offset: f64, pitch: f32) {
        let center = pos.center();
        self.play_sound_effect(
            Vec3::new(center.x, pos.y as f64 + y_offset, center.z),
            assets::sounds::random::click,
            0.3,
            pitch,
        );
    }

    pub fn play_aux_sfx(&self, effect: AuxSfx, pos: BlockPos, data: i32) {
        let Some(sink) = self.aux_sfx_sink else {
            return;
        };
        (sink.play)(sink.context, effect, pos, data);
    }

    pub fn launched_by_dispenser(stack: Stack) -> bool {
        match stack.id {
            Id::Item(id) => {
                id == rosebed_item::item::Item::arrow
                    || id == rosebed_item::item::Item::egg
                    || id == rosebed_item::item::Item::snowball
            }
            Id::Block(_) => false,
        }
    }

    pub fn play_door_toggle(&self, pos: BlockPos) {
        self.play_aux_sfx(AuxSfx::DoorToggle, pos, 0);
    }

    pub fn play_sound_effect(&self, at: Vec3, sound: assets::Sound, volume: f32, pitch: f32) {
        let Some(sink) = self.sound_sink else {
            return;
        };
        (sink.play_sound)(sink.context, sound, at, volume, pitch);
    }

    pub fn play_record(&self, name: Option<&[u8]>, pos: BlockPos) {
        let Some(sink) = self.sound_sink else {
            return;
        };
        (sink.play_record)(sink.context, name, pos);
    }

    // -- block interaction --------------------------------------------------

    pub fn on_block_hit(&mut self, pos: BlockPos, side: Side) {
        let step = side.step();
        let fire = BlockPos::new(pos.x + step[0], pos.y + step[1], pos.z + step[2]);
        if self.get_block(fire) != Block::fire {
            return;
        }

        self.play_fizz_at(fire);
        self.set_block_with_notify(fire, Block::air);
    }

    pub fn set_block_with_notify(&mut self, pos: BlockPos, id: Block) {
        self.set_block_and_metadata_with_notify(pos, id, 0);
    }

    pub fn set_block_and_metadata_with_notify(&mut self, pos: BlockPos, id: Block, meta: u8) {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return;
        }
        let chunk_x = Self::floor_div(pos.x, WIDTH as i32);
        let chunk_z = Self::floor_div(pos.z, WIDTH as i32);
        if self.get_chunk(chunk_x, chunk_z).is_none() {
            return;
        }
        let local_x = Self::local(pos.x);
        let local_z = Self::local(pos.z);

        let (previous, previous_meta) = {
            let chunk = self.get_chunk_mut(chunk_x, chunk_z).unwrap();
            let previous = chunk.get_block(local_x, pos.y as u32, local_z);
            let previous_meta = chunk.get_block_metadata(local_x, pos.y as u32, local_z);
            chunk.set_block(local_x, pos.y as u32, local_z, id);
            (previous, previous_meta)
        };
        if previous != id {
            redstone::on_block_removed(self, pos, previous, previous_meta);
        }
        self.get_chunk_mut(chunk_x, chunk_z)
            .unwrap()
            .set_block_metadata(local_x, pos.y as u32, local_z, meta);
        if previous != id {
            leaf_decay::on_block_removed(self, pos, previous);
        }
        self.on_block_added(pos, id);
        self.notify_block_change(pos);
    }

    pub fn set_block_metadata_with_notify(&mut self, pos: BlockPos, meta: u8) {
        if pos.y < 0 || pos.y >= HEIGHT as i32 {
            return;
        }
        if self
            .get_chunk(
                Self::floor_div(pos.x, WIDTH as i32),
                Self::floor_div(pos.z, WIDTH as i32),
            )
            .is_none()
        {
            return;
        }
        self.set_block_metadata(pos, meta);
        self.notify_block_change(pos);
    }

    // -- tile entity accessors ----------------------------------------------

    pub fn furnace_at(&mut self, pos: BlockPos) -> Option<&mut furnace::Furnace> {
        self.furnaces.get_mut(&pos)
    }

    pub fn add_furnace(&mut self, pos: BlockPos) -> &mut furnace::Furnace {
        self.furnaces.entry(pos).or_default()
    }

    pub fn remove_furnace(&mut self, pos: BlockPos) -> Option<furnace::Furnace> {
        self.furnaces.remove(&pos)
    }

    pub fn mob_spawner_at(&mut self, pos: BlockPos) -> Option<&mut mob_spawner::MobSpawner> {
        self.mob_spawners.get_mut(&pos)
    }

    pub fn add_mob_spawner(&mut self, pos: BlockPos) -> &mut mob_spawner::MobSpawner {
        self.mob_spawners.entry(pos).or_default()
    }

    pub fn forget_orphan_spawners(&mut self) {
        self.spawner_updates.clear();

        let keys: Vec<BlockPos> = self.mob_spawners.keys().copied().collect();
        for pos in keys {
            if self
                .get_chunk(
                    Self::floor_div(pos.x, WIDTH as i32),
                    Self::floor_div(pos.z, WIDTH as i32),
                )
                .is_none()
            {
                continue;
            }
            if self.get_block(pos) == Block::mob_spawner {
                continue;
            }
            self.spawner_updates.push(pos);
        }

        for pos in &self.spawner_updates {
            self.mob_spawners.remove(pos);
        }
    }

    pub fn chest_at(&mut self, pos: BlockPos) -> Option<&mut chest::Chest> {
        self.chests.get_mut(&pos)
    }

    pub fn add_chest(&mut self, pos: BlockPos) -> &mut chest::Chest {
        self.chests.entry(pos).or_default()
    }

    pub fn chest_pair_at(&mut self, pos: BlockPos) -> ChestPair {
        let here = BlockPos::new(pos.x, pos.y, pos.z);
        if self.get_block(pos.offset(-1, 0, 0)) == Block::chest {
            return ChestPair::new(BlockPos::new(pos.x - 1, pos.y, pos.z), Some(here));
        }
        if self.get_block(pos.offset(1, 0, 0)) == Block::chest {
            return ChestPair::new(here, Some(BlockPos::new(pos.x + 1, pos.y, pos.z)));
        }
        if self.get_block(pos.offset(0, 0, -1)) == Block::chest {
            return ChestPair::new(BlockPos::new(pos.x, pos.y, pos.z - 1), Some(here));
        }
        if self.get_block(pos.offset(0, 0, 1)) == Block::chest {
            return ChestPair::new(here, Some(BlockPos::new(pos.x, pos.y, pos.z + 1)));
        }
        ChestPair::new(here, None)
    }

    fn has_neighbor_chest(&mut self, pos: BlockPos) -> bool {
        if self.get_block(pos) != Block::chest {
            return false;
        }
        self.get_block(pos.offset(-1, 0, 0)) == Block::chest
            || self.get_block(pos.offset(1, 0, 0)) == Block::chest
            || self.get_block(pos.offset(0, 0, -1)) == Block::chest
            || self.get_block(pos.offset(0, 0, 1)) == Block::chest
    }

    pub fn can_place_chest_at(&mut self, pos: BlockPos) -> bool {
        let mut adjacent: u8 = 0;
        if self.get_block(pos.offset(-1, 0, 0)) == Block::chest {
            adjacent += 1;
        }
        if self.get_block(pos.offset(1, 0, 0)) == Block::chest {
            adjacent += 1;
        }
        if self.get_block(pos.offset(0, 0, -1)) == Block::chest {
            adjacent += 1;
        }
        if self.get_block(pos.offset(0, 0, 1)) == Block::chest {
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

    pub fn chest_is_blocked(&mut self, pos: BlockPos) -> bool {
        if self.get_block(pos.offset(0, 1, 0)).is_normal_cube() {
            return true;
        }
        if self.get_block(pos.offset(-1, 0, 0)) == Block::chest
            && self.get_block(pos.offset(-1, 1, 0)).is_normal_cube()
        {
            return true;
        }
        if self.get_block(pos.offset(1, 0, 0)) == Block::chest
            && self.get_block(pos.offset(1, 1, 0)).is_normal_cube()
        {
            return true;
        }
        if self.get_block(pos.offset(0, 0, -1)) == Block::chest
            && self.get_block(pos.offset(0, 1, -1)).is_normal_cube()
        {
            return true;
        }
        if self.get_block(pos.offset(0, 0, 1)) == Block::chest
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

    pub fn jukebox_at(&mut self, pos: BlockPos) -> Option<&mut jukebox::Jukebox> {
        self.jukeboxes.get_mut(&pos)
    }

    pub fn add_jukebox(&mut self, pos: BlockPos) -> &mut jukebox::Jukebox {
        self.jukeboxes.entry(pos).or_default()
    }

    pub fn remove_jukebox(&mut self, pos: BlockPos) -> Option<jukebox::Jukebox> {
        self.jukeboxes.remove(&pos)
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

    pub fn forget_orphan_notes(&mut self) {
        self.note_updates.clear();

        let keys: Vec<BlockPos> = self.notes.keys().copied().collect();
        for pos in keys {
            if self
                .get_chunk(
                    Self::floor_div(pos.x, WIDTH as i32),
                    Self::floor_div(pos.z, WIDTH as i32),
                )
                .is_none()
            {
                continue;
            }
            if self.get_block(pos) == Block::note_block {
                continue;
            }
            self.note_updates.push(pos);
        }

        for pos in &self.note_updates {
            self.notes.remove(pos);
        }
    }

    pub fn play_note_at(&mut self, pos: BlockPos, instrument: note::Instrument, pitch: u8) {
        self.play_sound_effect(
            pos.center(),
            instrument.sound_name().into(),
            Self::NOTE_VOLUME,
            note::pitch_of(pitch),
        );

        let Some(sink) = self.note_sink else {
            return;
        };
        (sink.play_note)(sink.context, pos, instrument, pitch);
    }

    pub fn dispenser_at(&mut self, pos: BlockPos) -> Option<&mut dispenser::Dispenser> {
        self.dispensers.get_mut(&pos)
    }

    pub fn add_dispenser(&mut self, pos: BlockPos) -> &mut dispenser::Dispenser {
        self.dispensers.entry(pos).or_default()
    }

    pub fn remove_dispenser(&mut self, pos: BlockPos) -> Option<dispenser::Dispenser> {
        self.dispensers.remove(&pos)
    }

    pub fn moving_piston_at(&mut self, pos: BlockPos) -> Option<&mut piston::Moving> {
        self.pistons.get_mut(&pos)
    }

    pub fn add_moving_piston(&mut self, pos: BlockPos, state: piston::Moving) {
        self.pistons.insert(pos, state);
    }

    pub fn remove_moving_piston(&mut self, pos: BlockPos) -> Option<piston::Moving> {
        self.pistons.remove(&pos)
    }

    pub fn finish_moving_piston(&mut self, pos: BlockPos) {
        let Some(state) = self.remove_moving_piston(pos) else {
            return;
        };
        if self.get_block(pos) != Block::piston_moving {
            return;
        }
        self.set_block_and_metadata_with_notify(pos, state.stored, state.stored_metadata);
    }

    pub fn tick_pistons(&mut self) {
        self.piston_updates.clear();
        self.piston_shoves.clear();

        let keys: Vec<BlockPos> = self.pistons.keys().copied().collect();
        for pos in keys {
            if self.get_block(pos) != Block::piston_moving {
                self.piston_updates.push(pos);
                continue;
            }

            let (shove, finished) = {
                let state = self.pistons.get_mut(&pos).unwrap();
                state.prev_progress = state.progress;
                if state.prev_progress >= 1.0 {
                    (
                        Some(PistonShove {
                            pos,
                            state: *state,
                            progress: 1.0,
                            amount: piston::final_shove,
                        }),
                        true,
                    )
                } else {
                    state.progress = (state.progress + piston::progress_per_tick).min(1.0);
                    if state.extending {
                        (
                            Some(PistonShove {
                                pos,
                                state: *state,
                                progress: state.progress,
                                amount: state.progress - state.prev_progress + piston::shove_lead,
                            }),
                            false,
                        )
                    } else {
                        (None, false)
                    }
                }
            };
            if let Some(shove) = shove {
                self.piston_shoves.push(shove);
            }
            if finished {
                self.piston_updates.push(pos);
            }
        }

        for index in 0..self.piston_updates.len() {
            let pos = self.piston_updates[index];
            self.finish_moving_piston(pos);
            self.pistons.remove(&pos);
        }
    }

    fn is_furnace_block(id: Block) -> bool {
        id == Block::furnace || id == Block::burning_furnace
    }

    pub fn tick_furnaces(&mut self) {
        self.furnace_updates.clear();

        let keys: Vec<BlockPos> = self.furnaces.keys().copied().collect();
        for pos in keys {
            if !Self::is_furnace_block(self.get_block(pos)) {
                self.furnace_updates.push(pos);
                continue;
            }
            if self.furnaces.get_mut(&pos).unwrap().tick() {
                self.furnace_updates.push(pos);
            }
        }

        for index in 0..self.furnace_updates.len() {
            let pos = self.furnace_updates[index];
            let Some(burning) = self.furnaces.get(&pos).map(|state| state.is_burning()) else {
                continue;
            };
            let id = self.get_block(pos);
            if !Self::is_furnace_block(id) {
                self.furnaces.remove(&pos);
                continue;
            }

            let lit: Block = if burning {
                Block::burning_furnace
            } else {
                Block::furnace
            };
            if id == lit {
                continue;
            }
            let meta = self.get_block_metadata(pos);
            self.set_block_and_metadata_with_notify(pos, lit, meta);
        }
    }

    pub fn spill_orphan_chests(&mut self) {
        self.chest_updates.clear();

        let keys: Vec<BlockPos> = self.chests.keys().copied().collect();
        for pos in keys {
            if self
                .get_chunk(
                    Self::floor_div(pos.x, WIDTH as i32),
                    Self::floor_div(pos.z, WIDTH as i32),
                )
                .is_none()
            {
                continue;
            }
            if self.get_block(pos) == Block::chest {
                continue;
            }

            let stacks: Vec<Stack> = self
                .chests
                .get(&pos)
                .unwrap()
                .items
                .iter()
                .flatten()
                .copied()
                .collect();
            for stack in stacks {
                self.dropped.push(DroppedBlock { pos, stack });
            }
            self.chest_updates.push(pos);
        }

        for pos in &self.chest_updates {
            self.chests.remove(pos);
        }
    }

    pub fn spill_orphan_jukeboxes(&mut self) {
        self.jukebox_updates.clear();

        let keys: Vec<BlockPos> = self.jukeboxes.keys().copied().collect();
        for pos in keys {
            if self
                .get_chunk(
                    Self::floor_div(pos.x, WIDTH as i32),
                    Self::floor_div(pos.z, WIDTH as i32),
                )
                .is_none()
            {
                continue;
            }
            if self.get_block(pos) == Block::jukebox {
                continue;
            }

            if let Some(record) = self.jukeboxes.get(&pos).unwrap().record {
                self.dropped.push(DroppedBlock {
                    pos,
                    stack: Stack::new(Id::Item(record), 1),
                });
            }
            self.jukebox_updates.push(pos);
        }

        for pos in &self.jukebox_updates {
            self.jukeboxes.remove(pos);
        }
    }

    pub fn spill_orphan_dispensers(&mut self) {
        self.dispenser_updates.clear();

        let keys: Vec<BlockPos> = self.dispensers.keys().copied().collect();
        for pos in keys {
            if self
                .get_chunk(
                    Self::floor_div(pos.x, WIDTH as i32),
                    Self::floor_div(pos.z, WIDTH as i32),
                )
                .is_none()
            {
                continue;
            }
            if self.get_block(pos) == Block::dispenser {
                continue;
            }

            let stacks: Vec<Stack> = self
                .dispensers
                .get(&pos)
                .unwrap()
                .items
                .iter()
                .flatten()
                .copied()
                .collect();
            for stack in stacks {
                self.dropped.push(DroppedBlock { pos, stack });
            }
            self.dispenser_updates.push(pos);
        }

        for pos in &self.dispenser_updates {
            self.dispensers.remove(pos);
        }
    }

    pub fn dispense(&mut self, pos: BlockPos) {
        let step = block::dispenser_step(self.get_block_metadata(pos));
        let taken = match self.dispensers.get_mut(&pos) {
            Some(state) => state.take_random_stack(&mut self.rand),
            None => return,
        };
        let Some(stack) = taken else {
            self.play_aux_sfx(AuxSfx::DispenserFail, pos, 0);
            return;
        };
        self.play_aux_sfx(
            if Self::launched_by_dispenser(stack) {
                AuxSfx::DispenserLaunch
            } else {
                AuxSfx::DispenserDispense
            },
            pos,
            0,
        );
        self.dispensed.push(Dispensed {
            pos: BlockPos::new(pos.x, pos.y, pos.z),
            step,
            stack,
        });
    }

    fn collect_tile_entities(&self, coord: ChunkCoord, out: &mut Vec<Tag>) {
        for (pos, state) in &self.furnaces {
            if Self::floor_div(pos.x, WIDTH as i32) != coord.x
                || Self::floor_div(pos.z, WIDTH as i32) != coord.z
            {
                continue;
            }
            out.push(furnace::store(*pos, state));
        }

        for (pos, state) in &self.chests {
            if Self::floor_div(pos.x, WIDTH as i32) != coord.x
                || Self::floor_div(pos.z, WIDTH as i32) != coord.z
            {
                continue;
            }
            out.push(chest::store(*pos, state));
        }

        for (pos, state) in &self.signs {
            if Self::floor_div(pos.x, WIDTH as i32) != coord.x
                || Self::floor_div(pos.z, WIDTH as i32) != coord.z
            {
                continue;
            }
            out.push(sign::store(*pos, state));
        }

        for (pos, state) in &self.pistons {
            if Self::floor_div(pos.x, WIDTH as i32) != coord.x
                || Self::floor_div(pos.z, WIDTH as i32) != coord.z
            {
                continue;
            }
            out.push(piston::store(*pos, state));
        }

        for (pos, state) in &self.jukeboxes {
            if Self::floor_div(pos.x, WIDTH as i32) != coord.x
                || Self::floor_div(pos.z, WIDTH as i32) != coord.z
            {
                continue;
            }
            out.push(jukebox::store(*pos, state));
        }

        for (pos, state) in &self.notes {
            if Self::floor_div(pos.x, WIDTH as i32) != coord.x
                || Self::floor_div(pos.z, WIDTH as i32) != coord.z
            {
                continue;
            }
            out.push(note::store(*pos, state));
        }

        for (pos, state) in &self.dispensers {
            if Self::floor_div(pos.x, WIDTH as i32) != coord.x
                || Self::floor_div(pos.z, WIDTH as i32) != coord.z
            {
                continue;
            }
            out.push(dispenser::store(*pos, state));
        }

        for (pos, state) in &self.mob_spawners {
            if Self::floor_div(pos.x, WIDTH as i32) != coord.x
                || Self::floor_div(pos.z, WIDTH as i32) != coord.z
            {
                continue;
            }
            out.push(mob_spawner::store(*pos, state));
        }
    }

    fn restore_tile_entity(&mut self, compound: Compound) {
        if let Some(placed) = sign::load(&compound) {
            *self.add_sign(placed.pos) = placed.state;
            return;
        }
        if let Some(placed) = piston::load(&compound) {
            self.add_moving_piston(placed.pos, placed.state);
            return;
        }
        if let Some(placed) = chest::load(&compound) {
            *self.add_chest(placed.pos) = placed.state;
            return;
        }
        if let Some(placed) = jukebox::load(&compound) {
            *self.add_jukebox(placed.pos) = placed.state;
            return;
        }
        if let Some(placed) = note::load(&compound) {
            *self.add_note(placed.pos) = placed.state;
            return;
        }
        if let Some(placed) = dispenser::load(&compound) {
            *self.add_dispenser(placed.pos) = placed.state;
            return;
        }
        if let Some(placed) = mob_spawner::load(&compound) {
            *self.add_mob_spawner(placed.pos) = placed.state;
            return;
        }
        if let Some(placed) = furnace::load(&compound) {
            *self.add_furnace(placed.pos) = placed.state;
        }
    }

    // -- neighbour updates --------------------------------------------------

    pub fn notify_block_change(&mut self, pos: BlockPos) {
        self.mark_changed(pos);
        let id = self.get_block(pos);
        self.notify_blocks_of_neighbor_change(pos, id);
    }

    pub fn notify_blocks_of_neighbor_change(&mut self, pos: BlockPos, source: Block) {
        if self.editing_blocks {
            return;
        }
        self.on_neighbor_block_change(pos.offset(-1, 0, 0), source);
        self.on_neighbor_block_change(pos.offset(1, 0, 0), source);
        self.on_neighbor_block_change(pos.offset(0, -1, 0), source);
        self.on_neighbor_block_change(pos.offset(0, 1, 0), source);
        self.on_neighbor_block_change(pos.offset(0, 0, -1), source);
        self.on_neighbor_block_change(pos.offset(0, 0, 1), source);
    }

    fn on_block_added(&mut self, pos: BlockPos, id: Block) {
        if id == Block::fire && self.get_block(pos.offset(0, -1, 0)) == Block::obsidian {
            let _ = portal::try_create(self, pos);
        }
        if id.is_liquid() {
            fluid::on_block_added(self, pos);
        }
        if id.is_falling() {
            self.schedule_block_update(pos, id, id.tick_rate());
        }
        if id == Block::dispenser {
            let facing = self.dispenser_default_facing(pos);
            self.set_block_metadata_with_notify(pos, facing);
        }
        if block::is_rail(id) {
            rail::refresh_at(self, pos, true);
        }
        if id == Block::tnt {
            tnt::on_block_added(self, pos);
        }
        redstone::on_block_added(self, pos, id);
    }

    fn dispenser_default_facing(&self, pos: BlockPos) -> u8 {
        let north = self.get_block(pos.offset(0, 0, -1)).is_opaque_cube();
        let south = self.get_block(pos.offset(0, 0, 1)).is_opaque_cube();
        let west = self.get_block(pos.offset(-1, 0, 0)).is_opaque_cube();
        let east = self.get_block(pos.offset(1, 0, 0)).is_opaque_cube();

        let mut facing: u8 = Side::South as u8;
        if north && !south {
            facing = Side::South as u8;
        }
        if south && !north {
            facing = Side::North as u8;
        }
        if west && !east {
            facing = Side::East as u8;
        }
        if east && !west {
            facing = Side::West as u8;
        }
        facing
    }

    fn on_neighbor_block_change(&mut self, pos: BlockPos, source: Block) {
        let id = self.get_block(pos);
        if id.is_liquid() {
            fluid::on_neighbor_change(self, pos);
        }
        if id.is_falling() {
            self.schedule_block_update(pos, id, id.tick_rate());
        }
        if id == Block::tnt {
            tnt::on_neighbor_change(self, pos, source);
        }
        block_update::on_neighbor_change(self, pos);
        redstone::on_neighbor_change(self, pos, source);
    }

    // -- scheduled updates --------------------------------------------------

    pub fn schedule_block_update(&mut self, pos: BlockPos, id: Block, delay: u32) {
        let radius = LOAD_RADIUS;
        if !self.chunks_exist(
            pos.x - radius,
            pos.y - radius,
            pos.z - radius,
            pos.x + radius,
            pos.y + radius,
            pos.z + radius,
        ) {
            return;
        }

        if self.scheduled_updates_are_immediate {
            if self.get_block(pos) != id {
                return;
            }
            if id.is_liquid() {
                fluid::tick(self, pos);
            }
            if id.is_falling() {
                block_update::tick_falling(self, pos);
            }
            if redstone::handles_tick(id) {
                redstone::tick(self, pos, id);
            }
            return;
        }

        let entry = ScheduledTick {
            pos: BlockPos::new(pos.x, pos.y, pos.z),
            id,
            time: self.time + delay as i64,
        };
        if self.scheduled_keys.contains(&entry.key()) {
            return;
        }
        self.scheduled_keys.insert(entry.key());
        self.scheduled.push(entry);
    }

    pub fn tick_updates(&mut self) {
        self.scheduled.sort_unstable_by(ScheduledTick::soonest_first);

        let mut count: usize = 0;
        while count < self.scheduled.len() && count < Self::MAX_TICKS_PER_UPDATE {
            if self.scheduled[count].time > self.time {
                break;
            }
            count += 1;
        }
        if count == 0 {
            return;
        }

        self.due.clear();
        self.due.extend_from_slice(&self.scheduled[0..count]);
        self.scheduled.drain(0..count);
        for index in 0..self.due.len() {
            let key = self.due[index].key();
            self.scheduled_keys.remove(&key);
        }

        let radius = LOAD_RADIUS;
        for index in 0..self.due.len() {
            let entry = self.due[index];
            let pos = entry.pos;
            if !self.chunks_exist(
                pos.x - radius,
                pos.y - radius,
                pos.z - radius,
                pos.x + radius,
                pos.y + radius,
                pos.z + radius,
            ) {
                continue;
            }
            if self.get_block(pos) != entry.id {
                continue;
            }
            if entry.id.is_liquid() {
                fluid::tick(self, pos);
            }
            if entry.id.is_falling() {
                block_update::tick_falling(self, pos);
            }
            if redstone::handles_tick(entry.id) {
                redstone::tick(self, pos, entry.id);
            }
            if let Some(hook) = entry.id.def().on_tick {
                hook(self, pos, entry.id);
            }
        }
    }

    // -- random ticks -------------------------------------------------------

    fn play_cave_ambience(&mut self, chunk_x: i32, chunk_z: i32, base_x: i32, base_z: i32) {
        self.update_lcg = self.update_lcg.wrapping_mul(3).wrapping_add(1013904223);
        let bits = self.update_lcg >> 2;
        let local_x = (bits & 15) as u32;
        let local_z = ((bits >> 8) & 15) as u32;
        let local_y = ((bits >> 16) & 127) as u32;

        let (sampled, sky_light, block_light) = {
            let chunk = self.get_chunk(chunk_x, chunk_z).unwrap();
            (
                chunk.get_block(local_x, local_y, local_z),
                chunk.get_sky_light(local_x, local_y, local_z),
                chunk.get_block_light(local_x, local_y, local_z),
            )
        };

        if sampled != Block::air {
            return;
        }

        let full_light = sky_light.max(block_light);
        if full_light as i32 > self.rand.next_int_bound(Self::CAVE_SOUND_LIGHT_ROLL) {
            return;
        }
        if sky_light > 0 {
            return;
        }

        let at = BlockPos::new(
            base_x + local_x as i32,
            local_y as i32,
            base_z + local_z as i32,
        )
        .center();

        let Some(probe) = self.entity_probe else {
            return;
        };
        let Some(find_closest) = probe.closest_player else {
            return;
        };
        let Some(listener) = find_closest(probe.context, at, Self::CAVE_SOUND_RANGE) else {
            return;
        };
        if listener.distance_squared_to(at) <= Self::CAVE_SOUND_CLEARANCE_SQUARED {
            return;
        }

        let pitch = 0.8 + self.rand.next_float() * 0.2;
        self.play_sound_effect(
            at,
            assets::sounds::ambient::cave::cave,
            Self::CAVE_SOUND_VOLUME,
            pitch,
        );
        self.sound_counter = self.rand.next_int_bound(Self::CAVE_SOUND_INTERVAL) + Self::CAVE_SOUND_FLOOR;
    }

    fn settle_frost(&mut self, x: i32, z: i32) {
        if !self.biome_at(x, z).snows() {
            return;
        }

        let y = self.find_top_solid_block(x, z);
        if y < 0 || y >= HEIGHT as i32 {
            return;
        }
        if self.get_block_light(BlockPos::new(x, y, z)) >= Self::FROST_LIGHT_LIMIT {
            return;
        }

        let below = self.get_block(BlockPos::new(x, y - 1, z));
        if self.weather.is_raining()
            && self.get_block(BlockPos::new(x, y, z)) == Block::air
            && block_update::can_place_at(self, BlockPos::new(x, y, z), Block::snow_layer)
            && below != Block::air
            && below != Block::ice
            && below.material().is_solid()
        {
            self.set_block_with_notify(BlockPos::new(x, y, z), Block::snow_layer);
        }

        if below == Block::stationary_water
            && self.get_block_metadata(BlockPos::new(x, y - 1, z)) == 0
        {
            self.set_block_with_notify(BlockPos::new(x, y - 1, z), Block::ice);
        }
    }

    pub fn take_strikes(&self) -> &[BlockPos] {
        &self.strikes
    }

    pub fn clear_strikes(&mut self) {
        self.strikes.clear();
    }

    pub fn tick_random_blocks(&mut self, center_chunk_x: i32, center_chunk_z: i32) {
        if self.sound_counter > 0 {
            self.sound_counter -= 1;
        }

        for chunk_x in (center_chunk_x - RANDOM_TICK_CHUNK_RADIUS)
            ..=(center_chunk_x + RANDOM_TICK_CHUNK_RADIUS)
        {
            for chunk_z in (center_chunk_z - RANDOM_TICK_CHUNK_RADIUS)
                ..=(center_chunk_z + RANDOM_TICK_CHUNK_RADIUS)
            {
                if self.get_chunk(chunk_x, chunk_z).is_none() {
                    continue;
                }
                let base_x = chunk_x * WIDTH as i32;
                let base_z = chunk_z * WIDTH as i32;

                if self.sound_counter == 0 {
                    self.play_cave_ambience(chunk_x, chunk_z, base_x, base_z);
                }

                if self.rand.next_int_bound(Self::LIGHTNING_ODDS) == 0
                    && self.weather.is_thundering()
                    && self.weather.is_raining()
                {
                    self.update_lcg = self.update_lcg.wrapping_mul(3).wrapping_add(1013904223);
                    let bits = self.update_lcg >> 2;
                    let strike_x = base_x + (bits & 15);
                    let strike_z = base_z + ((bits >> 8) & 15);
                    let strike_y = self.find_top_solid_block(strike_x, strike_z);
                    if self.can_block_be_rained_on(BlockPos::new(strike_x, strike_y, strike_z)) {
                        self.strikes.push(BlockPos::new(strike_x, strike_y, strike_z));
                        self.weather.flash = FLASH_TICKS;
                    }
                }

                if self.rand.next_int_bound(Self::SNOW_ODDS) == 0 {
                    self.update_lcg = self.update_lcg.wrapping_mul(3).wrapping_add(1013904223);
                    let bits = self.update_lcg >> 2;
                    let local_x = (bits & 15) as u32;
                    let local_z = ((bits >> 8) & 15) as u32;
                    self.settle_frost(
                        base_x + local_x as i32,
                        base_z + local_z as i32,
                    );
                }

                // The Zig source prefetches the blocks the sampler is about to
                // touch; Rust has no equivalent hint, so the same LCG walk is
                // kept only to mirror the original control flow.
                let mut ahead = self.update_lcg;
                for _ in 0..Self::RANDOM_TICK_SAMPLES {
                    ahead = ahead.wrapping_mul(3).wrapping_add(1013904223);
                    let bits = ahead >> 2;
                    let _index = (((bits & 15) << 11)
                        | (((bits >> 8) & 15) << 7)
                        | ((bits >> 16) & 127)) as usize;
                }

                for _ in 0..Self::RANDOM_TICK_SAMPLES {
                    self.update_lcg = self.update_lcg.wrapping_mul(3).wrapping_add(1013904223);
                    let bits = self.update_lcg >> 2;
                    let local_x = (bits & 15) as u32;
                    let local_z = ((bits >> 8) & 15) as u32;
                    let local_y = ((bits >> 16) & 127) as u32;
                    let at_x = chunk_x * WIDTH as i32 + local_x as i32;
                    let at_y: i32 = local_y as i32;
                    let at_z = chunk_z * WIDTH as i32 + local_z as i32;
                    let sampled = self.get_block(BlockPos::new(at_x, at_y, at_z));

                    if sampled == Block::leaves {
                        leaf_decay::tick(self, BlockPos::new(at_x, at_y, at_z));
                        continue;
                    }
                    if let Some(hook) = sampled.def().on_random_tick {
                        hook(self, BlockPos::new(at_x, at_y, at_z), sampled);
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Tests carried over from World.zig
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Mutex, MutexGuard};

    use rosebed_block::block::Def;
    use crate::generator_shim::FlatGenerator;
    use rosebed_item::item::Item;
    use crate::save_adapter::TempDir;

    static REGISTRY_LOCK: Mutex<()> = Mutex::new(());
    static HOOK_HITS: AtomicUsize = AtomicUsize::new(0);

    fn registry_guard() -> MutexGuard<'static, ()> {
        REGISTRY_LOCK.lock().unwrap()
    }

    struct RegistryReset;

    impl Drop for RegistryReset {
        fn drop(&mut self) {
            Block::reset_registry();
        }
    }

    fn pos(x: i32, y: i32, z: i32) -> BlockPos {
        BlockPos::new(x, y, z)
    }

    #[derive(Default)]
    struct HeardSound {
        key: &'static str,
        volume: f32,
        pitch: f32,
    }

    fn record_sound(context: *mut (), sound: assets::Sound, _: Vec3, volume: f32, pitch: f32) {
        let heard = unsafe { &mut *(context as *mut HeardSound) };
        heard.key = sound.key;
        heard.volume = volume;
        heard.pitch = pitch;
    }

    fn ignore_record(_: *mut (), _: Option<&[u8]>, _: BlockPos) {}

    impl HeardSound {
        fn sink(&mut self) -> SoundSink {
            SoundSink {
                context: self as *mut HeardSound as *mut (),
                play_sound: record_sound,
                play_record: ignore_record,
            }
        }
    }

    fn count_hook(_: &mut dyn rosebed_block::world::WorldAccess, _: BlockPos, _: Block) {
        HOOK_HITS.fetch_add(1, Ordering::SeqCst);
    }

    fn clear_hook(world: &mut dyn rosebed_block::world::WorldAccess, pos: BlockPos, _: Block) {
        HOOK_HITS.fetch_add(1, Ordering::SeqCst);
        world.set_block_with_notify(pos, Block::air);
    }

    fn loaded_world() -> World {
        let mut w = World::new();
        for chunk_x in -1..=1 {
            for chunk_z in -1..=1 {
                w.create_chunk(chunk_x, chunk_z);
            }
        }
        w
    }

    // -- block hits ---------------------------------------------------------

    #[test]
    fn punching_a_block_puts_out_the_fire_standing_on_the_face_that_was_hit() {
        let mut w = World::new();
        let chunk = w.create_chunk(0, 0);
        chunk.set_block(8, 5, 8, Block::netherrack);
        chunk.set_block(8, 6, 8, Block::fire);

        let mut heard = HeardSound::default();
        w.sound_sink = Some(heard.sink());

        w.on_block_hit(pos(8, 5, 8), Side::North);
        assert_eq!(Block::fire, w.get_block(pos(8, 6, 8)));
        assert_eq!("", heard.key);

        w.on_block_hit(pos(8, 5, 8), Side::Up);
        assert_eq!(Block::air, w.get_block(pos(8, 6, 8)));
        assert_eq!(assets::sounds::random::fizz.key, heard.key);
        assert_eq!(0.5, heard.volume);
        assert!(heard.pitch >= 2.6 - 0.8 && heard.pitch <= 2.6 + 0.8);
    }

    #[test]
    fn block_access_spans_chunk_boundaries_using_world_coordinates() {
        let mut w = World::new();

        w.create_chunk(0, 0).set_block(15, 5, 0, Block::stone);
        w.create_chunk(1, 0).set_block(0, 5, 0, Block::dirt);

        assert_eq!(Block::stone, w.get_block(pos(15, 5, 0)));
        assert_eq!(Block::dirt, w.get_block(pos(16, 5, 0)));
    }

    // -- furnaces -----------------------------------------------------------

    #[test]
    fn a_lit_furnace_swaps_the_block_for_its_burning_id_keeping_its_facing() {
        let mut w = World::new();
        w.create_chunk(0, 0);

        let facing = Side::West as u8;
        w.set_block_and_metadata_with_notify(pos(3, 10, 4), Block::furnace, facing);
        {
            let state = w.add_furnace(pos(3, 10, 4));
            state.input = Some(Stack::new(Id::Block(Block::sand), 1));
            state.fuel = Some(Stack::new(Id::Item(Item::coal), 1));
        }

        w.tick_furnaces();
        assert_eq!(Block::burning_furnace, w.get_block(pos(3, 10, 4)));
        assert_eq!(facing, w.get_block_metadata(pos(3, 10, 4)));
        assert!(w.furnace_at(pos(3, 10, 4)).unwrap().is_burning());

        w.furnace_at(pos(3, 10, 4)).unwrap().burn_time = 1;
        w.furnace_at(pos(3, 10, 4)).unwrap().fuel = None;
        w.tick_furnaces();
        assert_eq!(Block::furnace, w.get_block(pos(3, 10, 4)));
        assert_eq!(facing, w.get_block_metadata(pos(3, 10, 4)));
    }

    #[test]
    fn a_furnace_whose_block_is_gone_is_forgotten_on_the_next_tick() {
        let mut w = World::new();
        w.create_chunk(0, 0);

        w.set_block_and_metadata_with_notify(pos(1, 5, 1), Block::furnace, 3);
        w.add_furnace(pos(1, 5, 1));
        w.set_block(pos(1, 5, 1), Block::air);

        w.tick_furnaces();
        assert!(w.furnace_at(pos(1, 5, 1)).is_none());
    }

    #[test]
    fn breaking_a_furnace_hands_back_what_it_held() {
        let mut w = World::new();
        w.create_chunk(0, 0);

        let state = w.add_furnace(pos(2, 6, 2));
        state.output = Some(Stack::new(Id::Item(Item::ingot_iron), 3));

        let removed = w.remove_furnace(pos(2, 6, 2)).unwrap();
        assert_eq!(3, removed.output.unwrap().count);
        assert!(w.furnace_at(pos(2, 6, 2)).is_none());
        assert_eq!(None, w.remove_furnace(pos(2, 6, 2)));
    }

    // -- chests -------------------------------------------------------------

    #[test]
    fn a_chest_whose_block_is_gone_spills_what_it_held_and_is_forgotten() {
        let mut w = World::new();
        w.create_chunk(0, 0);

        w.set_block_with_notify(pos(4, 7, 5), Block::chest);
        {
            let state = w.add_chest(pos(4, 7, 5));
            *state.slot(2) = Some(Stack::new(Id::Item(Item::diamond), 3));
            *state.slot(9) = Some(Stack::new(Id::Block(Block::planks), 64));
        }

        w.spill_orphan_chests();
        assert!(w.chest_at(pos(4, 7, 5)).is_some());
        assert_eq!(0, w.dropped.len());

        w.set_block(pos(4, 7, 5), Block::air);
        w.spill_orphan_chests();
        assert!(w.chest_at(pos(4, 7, 5)).is_none());
        assert_eq!(2, w.dropped.len());
        match w.dropped[1].stack.id {
            Id::Block(id) => assert_eq!(Block::planks, id),
            other => panic!("expected planks, got {other:?}"),
        }
    }

    #[test]
    fn a_chest_in_an_unloaded_chunk_keeps_its_contents() {
        let mut w = World::new();

        let state = w.add_chest(pos(100, 40, 100));
        *state.slot(0) = Some(Stack::new(Id::Item(Item::diamond), 1));

        w.spill_orphan_chests();
        assert!(w.chest_at(pos(100, 40, 100)).is_some());
        assert_eq!(0, w.dropped.len());
    }

    #[test]
    fn chests_pair_with_the_lower_coordinate_first_the_way_inventory_large_chest_stacks_them() {
        let mut w = World::new();
        w.create_chunk(0, 0);

        w.set_block_with_notify(pos(4, 7, 5), Block::chest);
        let lone = w.chest_pair_at(pos(4, 7, 5));
        assert_eq!(None, lone.lower);
        assert_eq!(4, lone.upper.x);

        w.set_block_with_notify(pos(5, 7, 5), Block::chest);
        let west = w.chest_pair_at(pos(4, 7, 5));
        assert_eq!(4, west.upper.x);
        assert_eq!(5, west.lower.unwrap().x);

        let east = w.chest_pair_at(pos(5, 7, 5));
        assert_eq!(4, east.upper.x);
        assert_eq!(5, east.lower.unwrap().x);
    }

    #[test]
    fn a_third_chest_cannot_join_a_pair_and_none_may_make_a_neighbour_a_triple() {
        let mut w = World::new();
        w.create_chunk(0, 0);

        assert!(w.can_place_chest_at(pos(4, 7, 5)));
        w.set_block_with_notify(pos(4, 7, 5), Block::chest);
        assert!(w.can_place_chest_at(pos(5, 7, 5)));
        w.set_block_with_notify(pos(5, 7, 5), Block::chest);

        assert!(!w.can_place_chest_at(pos(6, 7, 5)));
        assert!(!w.can_place_chest_at(pos(4, 7, 6)));
        assert!(!w.can_place_chest_at(pos(5, 7, 4)));
        assert!(w.can_place_chest_at(pos(4, 7, 8)));
    }

    #[test]
    fn a_solid_block_over_either_half_seals_the_chest_shut() {
        let mut w = World::new();
        w.create_chunk(0, 0);

        w.set_block_with_notify(pos(4, 7, 5), Block::chest);
        w.set_block_with_notify(pos(5, 7, 5), Block::chest);
        assert!(!w.chest_is_blocked(pos(4, 7, 5)));

        w.set_block_with_notify(pos(5, 8, 5), Block::stone);
        assert!(w.chest_is_blocked(pos(4, 7, 5)));
        assert!(w.chest_is_blocked(pos(5, 7, 5)));

        w.set_block_with_notify(pos(5, 8, 5), Block::glass);
        assert!(!w.chest_is_blocked(pos(4, 7, 5)));
    }

    // -- decoration ---------------------------------------------------------

    #[test]
    fn ensure_decorated_shape_generates_the_full_3x3_neighbor_block() {
        let mut generator = FlatGenerator::default();
        let mut w = World::new();
        w.ensure_decorated(&mut generator, 0, 0);

        for dx in -1..=1 {
            for dz in -1..=1 {
                assert!(w.get_chunk(dx, dz).is_some());
            }
        }
    }

    #[test]
    fn step_decorate_walks_one_chunk_of_work_at_a_time() {
        let mut generator = FlatGenerator::default();
        let mut w = World::new();

        let mut generated: usize = 0;
        loop {
            let step = w.step_decorate(&mut generator, 0, 0);
            if step != DecorateStep::Generated {
                assert_eq!(DecorateStep::Decorated, step);
                break;
            }
            generated += 1;
            assert!(!w.is_decorated(0, 0));
        }

        assert_eq!(9, generated);
        assert!(w.is_decorated(0, 0));
        assert_eq!(DecorateStep::Done, w.step_decorate(&mut generator, 0, 0));
    }

    #[test]
    fn stepping_a_chunk_decorates_it_exactly_as_one_ensure_decorated_call_would() {
        let mut generator = FlatGenerator::default();

        let mut whole = World::new();
        whole.ensure_decorated(&mut generator, 0, 0);

        let mut stepped = World::new();
        loop {
            let step = stepped.step_decorate(&mut generator, 0, 0);
            if step != DecorateStep::Generated {
                break;
            }
        }

        for x in 0..16 {
            for y in 0..128 {
                for z in 0..16 {
                    assert_eq!(
                        whole.get_block(pos(x, y, z)),
                        stepped.get_block(pos(x, y, z))
                    );
                }
            }
        }
    }

    #[test]
    fn ensure_decorated_only_decorates_a_chunk_once() {
        let mut generator = FlatGenerator::default();
        let mut w = World::new();
        w.ensure_decorated(&mut generator, 0, 0);

        let mut before: Vec<Block> = Vec::new();
        for x in 0..16 {
            for y in 0..128 {
                for z in 0..16 {
                    before.push(w.get_block(pos(x, y, z)));
                }
            }
        }

        w.ensure_decorated(&mut generator, 0, 0);

        let mut index = 0;
        for x in 0..16 {
            for y in 0..128 {
                for z in 0..16 {
                    assert_eq!(before[index], w.get_block(pos(x, y, z)));
                    index += 1;
                }
            }
        }
    }

    // -- clock / sky --------------------------------------------------------

    #[test]
    fn celestial_angle_matches_world_provider_across_the_day() {
        let mut w = World::new();

        let cases: [(i64, f32); 6] = [
            (0, 0.784517825),
            (1000, 0.826669991),
            (6000, 0.0),
            (12000, 0.215482190),
            (18000, 0.5),
            (22000, 0.694444478),
        ];
        for (time, angle) in cases {
            w.time = time;
            assert!(
                (angle - w.celestial_angle(0.0)).abs() < 1.0e-6,
                "time {time}: expected {angle}, got {}",
                w.celestial_angle(0.0)
            );
        }
    }

    #[test]
    fn skylight_is_only_subtracted_between_dusk_and_dawn() {
        let mut w = World::new();

        let cases: [(i64, u8); 8] = [
            (0, 0),
            (6000, 0),
            (12000, 0),
            (13000, 6),
            (15000, 11),
            (18000, 11),
            (22000, 11),
            (23999, 0),
        ];
        for (time, subtracted) in cases {
            w.time = time;
            assert_eq!(subtracted, w.calculate_skylight_subtracted(0.0));
        }
    }

    // -- saving -------------------------------------------------------------

    #[test]
    fn a_world_with_a_save_reloads_its_chunks_from_disk_instead_of_regenerating_them() {
        let tmp = TempDir::new();
        let mut generator = FlatGenerator::default();
        let mut handle = Save::open(tmp.path(), "Persisted").unwrap();

        {
            let mut w = World::new();
            w.persistence = Some(Persistence {
                handle: &mut handle as *mut Save,
            });

            w.ensure_decorated(&mut generator, 0, 0);
            w.set_block(pos(4, 100, 6), Block::glowstone);
            w.save_loaded_chunks().unwrap();
        }

        let mut reloaded = World::new();
        reloaded.persistence = Some(Persistence {
            handle: &mut handle as *mut Save,
        });

        let chunk = reloaded.get_or_generate_chunk(&mut generator, 0, 0);
        assert_eq!(Block::glowstone, chunk.get_block(4, 100, 6));
        assert!(reloaded.is_decorated(0, 0));
    }

    #[test]
    fn a_second_save_skips_chunks_that_have_not_changed_since_the_first() {
        let tmp = TempDir::new();
        let mut generator = FlatGenerator::default();
        let mut handle = Save::open(tmp.path(), "Unchanged").unwrap();

        let mut w = World::new();
        w.persistence = Some(Persistence {
            handle: &mut handle as *mut Save,
        });

        w.ensure_decorated(&mut generator, 0, 0);
        w.save_loaded_chunks().unwrap();

        assert!(!w.get_chunk(0, 0).unwrap().modified);

        w.set_block(pos(4, 100, 6), Block::glowstone);
        assert!(w.get_chunk(0, 0).unwrap().modified);
        w.save_loaded_chunks().unwrap();
        assert!(!w.get_chunk(0, 0).unwrap().modified);
    }

    #[test]
    fn a_chunk_loaded_from_disk_is_clean_until_something_changes_it() {
        let tmp = TempDir::new();
        let mut generator = FlatGenerator::default();
        let mut handle = Save::open(tmp.path(), "Clean").unwrap();

        {
            let mut w = World::new();
            w.persistence = Some(Persistence {
                handle: &mut handle as *mut Save,
            });
            w.ensure_decorated(&mut generator, 0, 0);
            w.save_loaded_chunks().unwrap();
        }

        let mut reloaded = World::new();
        reloaded.persistence = Some(Persistence {
            handle: &mut handle as *mut Save,
        });

        let chunk = reloaded.get_or_generate_chunk(&mut generator, 0, 0);
        assert!(!chunk.modified);
    }

    #[test]
    fn a_chunk_keeps_being_written_while_it_still_holds_the_entities_it_stored() {
        let tmp = TempDir::new();
        let mut generator = FlatGenerator::default();
        let mut handle = Save::open(tmp.path(), "Tenants").unwrap();

        let mut w = World::new();
        w.persistence = Some(Persistence {
            handle: &mut handle as *mut Save,
        });

        w.ensure_decorated(&mut generator, 0, 0);
        *w.add_sign(pos(3, 90, 5)) = sign::Sign::default();
        w.save_loaded_chunks().unwrap();

        assert!(w.get_chunk(0, 0).unwrap().stored_entities);

        w.remove_sign(pos(3, 90, 5));
        w.get_chunk_mut(0, 0).unwrap().modified = false;
        w.save_loaded_chunks().unwrap();
        assert!(!w.get_chunk(0, 0).unwrap().stored_entities);
    }

    #[test]
    fn a_world_without_a_save_still_generates_chunks() {
        let mut generator = FlatGenerator::default();

        let mut w = World::new();
        let chunk = w.get_or_generate_chunk(&mut generator, 0, 0);
        assert_eq!(Block::bedrock, chunk.get_block(0, 0, 0));
        w.save_loaded_chunks().unwrap();
    }

    #[test]
    fn an_incremental_save_round_writes_every_loaded_chunk_a_few_at_a_time() {
        let tmp = TempDir::new();
        let mut generator = FlatGenerator::default();
        let mut handle = Save::open(tmp.path(), "Incremental").unwrap();

        {
            let mut w = World::new();
            w.persistence = Some(Persistence {
                handle: &mut handle as *mut Save,
            });

            for chunk_x in 0..2 {
                let _ = w.get_or_generate_chunk(&mut generator, chunk_x, 0);
                w.set_block(pos(chunk_x * 16 + 1, 90, 1), Block::glowstone);
            }

            w.begin_save_round();
            let mut rounds: usize = 0;
            while w.save_queued_chunks(1).unwrap() > 0 {
                assert!(rounds < 16);
                rounds += 1;
            }
            assert!(rounds > 0);
        }

        let mut reloaded = World::new();
        reloaded.persistence = Some(Persistence {
            handle: &mut handle as *mut Save,
        });

        for chunk_x in 0..2 {
            let _ = reloaded.get_or_generate_chunk(&mut generator, chunk_x, 0);
            assert_eq!(
                Block::glowstone,
                reloaded.get_block(pos(chunk_x * 16 + 1, 90, 1))
            );
        }
    }

    // -- clock helpers ------------------------------------------------------

    #[test]
    fn sleeping_rounds_the_clock_up_to_the_next_dawn() {
        let mut w = World::new();

        w.time = 13000;
        w.skip_to_dawn();
        assert_eq!(24000, w.time);

        w.time = 24001;
        w.skip_to_dawn();
        assert_eq!(48000, w.time);

        w.time = 0;
        w.skip_to_dawn();
        assert_eq!(24000, w.time);
    }

    #[test]
    fn moving_the_clock_drags_the_pending_scheduled_ticks_along_with_it() {
        let mut w = World::new();
        for (x, z) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            w.create_chunk(x, z);
        }

        w.time = 100;
        w.set_block(pos(8, 10, 8), Block::flowing_water);
        w.schedule_block_update(pos(8, 10, 8), Block::flowing_water, 5);
        assert_eq!(105, w.scheduled[0].time);

        w.set_time(18000);
        assert_eq!(18000, w.time);
        assert_eq!(18005, w.scheduled[0].time);

        w.set_time(0);
        assert_eq!(5, w.scheduled[0].time);
    }

    #[test]
    fn a_water_source_spreads_through_the_real_fluid_simulation() {
        let mut w = loaded_world();
        for x in 0..16 {
            for z in 0..16 {
                w.set_block(pos(x, 4, z), Block::stone);
            }
        }

        w.set_block_and_metadata_with_notify(pos(8, 5, 8), Block::flowing_water, 0);
        for _ in 0..100 {
            w.time += 1;
            w.tick_updates();
        }

        assert_eq!(Block::stationary_water, w.get_block(pos(8, 5, 8)));
        assert_eq!(0, w.get_block_metadata(pos(8, 5, 8)));
        for offset in [[-1, 0], [1, 0], [0, -1], [0, 1]] {
            let neighbour = pos(8 + offset[0], 5, 8 + offset[1]);
            assert!(w.get_block(neighbour).is_liquid());
            assert_eq!(1, w.get_block_metadata(neighbour));
        }
    }

    #[test]
    fn day_and_night_follow_how_much_skylight_is_taken_away() {
        let mut w = World::new();

        w.skylight_subtracted = 0;
        assert!(w.is_daytime());
        w.skylight_subtracted = 3;
        assert!(w.is_daytime());
        w.skylight_subtracted = 4;
        assert!(!w.is_daytime());
        w.skylight_subtracted = 11;
        assert!(!w.is_daytime());
    }

    // -- registered hooks ---------------------------------------------------

    #[test]
    fn a_registered_blocks_scheduled_tick_hook_runs_when_its_update_falls_due() {
        let _guard = registry_guard();
        let _reset = RegistryReset;
        Block::reset_registry();
        HOOK_HITS.store(0, Ordering::SeqCst);

        let custom = Block::from_id(200);
        custom.register(Def {
            key: "rosebed:ticker",
            on_tick: Some(count_hook),
            ..Def::default()
        });

        let mut w = loaded_world();
        w.set_block(pos(8, 5, 8), custom);
        w.schedule_block_update(pos(8, 5, 8), custom, 1);
        w.time += 2;
        w.tick_updates();

        assert_eq!(1, HOOK_HITS.load(Ordering::SeqCst));
    }

    #[test]
    fn a_block_with_no_tick_hook_costs_nothing_on_the_same_path() {
        let _guard = registry_guard();
        let _reset = RegistryReset;
        Block::reset_registry();
        HOOK_HITS.store(0, Ordering::SeqCst);

        let mut w = loaded_world();
        w.set_block(pos(8, 5, 8), Block::stone);
        w.schedule_block_update(pos(8, 5, 8), Block::stone, 1);
        w.time += 2;
        w.tick_updates();

        assert_eq!(0, HOOK_HITS.load(Ordering::SeqCst));
    }

    #[test]
    fn a_registered_blocks_neighbour_hook_runs_when_the_block_beside_it_changes() {
        let _guard = registry_guard();
        let _reset = RegistryReset;
        Block::reset_registry();
        HOOK_HITS.store(0, Ordering::SeqCst);

        let custom = Block::from_id(201);
        custom.register(Def {
            key: "rosebed:listener",
            on_neighbor_change: Some(count_hook),
            ..Def::default()
        });

        let mut w = loaded_world();
        w.set_block(pos(8, 5, 8), custom);
        w.set_block_with_notify(pos(9, 5, 8), Block::stone);

        assert!(HOOK_HITS.load(Ordering::SeqCst) >= 1);
    }

    #[test]
    fn a_neighbour_hook_that_removes_its_own_block_stops_the_support_check_running_on_air() {
        let _guard = registry_guard();
        let _reset = RegistryReset;
        Block::reset_registry();
        HOOK_HITS.store(0, Ordering::SeqCst);

        let custom = Block::from_id(202);
        custom.register(Def {
            key: "rosebed:crumbler",
            on_neighbor_change: Some(clear_hook),
            ..Def::default()
        });

        let mut w = loaded_world();
        w.set_block(pos(8, 5, 8), custom);
        w.set_block_with_notify(pos(9, 5, 8), Block::stone);

        assert_eq!(Block::air, w.get_block(pos(8, 5, 8)));
        assert!(HOOK_HITS.load(Ordering::SeqCst) >= 1);
    }

    // -- random ticks -------------------------------------------------------

    #[test]
    fn a_locked_chest_rots_away_the_first_time_a_random_tick_lands_on_it() {
        let mut w = loaded_world();

        w.get_chunk_mut(0, 0).unwrap().blocks.fill(Block::locked_chest);

        w.tick_random_blocks(0, 0);

        let chunk = w.get_chunk(0, 0).unwrap();
        let vanished = chunk
            .blocks
            .iter()
            .filter(|id| **id == Block::air)
            .count();
        assert!(vanished >= 1);
    }

    #[test]
    fn a_registered_blocks_random_tick_hook_runs_when_the_sampler_lands_on_it() {
        let _guard = registry_guard();
        let _reset = RegistryReset;
        Block::reset_registry();
        HOOK_HITS.store(0, Ordering::SeqCst);

        let custom = Block::from_id(203);
        custom.register(Def {
            key: "rosebed:grower",
            on_random_tick: Some(count_hook),
            ..Def::default()
        });

        let mut w = loaded_world();
        w.get_chunk_mut(0, 0).unwrap().blocks.fill(custom);

        w.tick_random_blocks(0, 0);
        assert_eq!(
            World::RANDOM_TICK_SAMPLES,
            HOOK_HITS.load(Ordering::SeqCst)
        );
    }
}
