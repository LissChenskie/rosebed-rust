//! PORT-STUB: minimal stand-in for the `world` package modules the three
//! ported files import (`World`, `Chunk`, `block`, `gen/biome`,
//! `mob_spawner`, `light`, `testing`, `block_update`, `pathfinder`).
//!
//! Only the pieces those files reach are kept, with the original semantics
//! where a test depends on them.

use std::collections::HashMap;

use rosebed_core::world::block_pos::BlockPos;

use crate::shim::MobResult;

pub mod block {
    //! PORT-STUB: minimal stand-in for `src/world/block.zig`, keeping the
    //! real block ids and the properties the spawner tests depend on.

    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    #[repr(u8)]
    pub enum Block {
        #[default]
        Air = 0,
        Stone = 1,
        Grass = 2,
        Dirt = 3,
        FlowingWater = 8,
        StationaryWater = 9,
        Sand = 12,
        Bed = 26,
        MobSpawner = 52,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Material {
        Air,
        Rock,
        Grass,
        Ground,
        Sand,
        Wood,
        Water,
    }

    impl Material {
        pub fn is_liquid(self) -> bool {
            matches!(self, Material::Water)
        }
    }

    impl Block {
        pub fn material(self) -> Material {
            match self {
                Block::Air => Material::Air,
                Block::Stone | Block::MobSpawner => Material::Rock,
                Block::Grass => Material::Grass,
                Block::Dirt => Material::Ground,
                Block::Sand => Material::Sand,
                Block::Bed => Material::Wood,
                Block::FlowingWater | Block::StationaryWater => Material::Water,
            }
        }

        pub fn is_liquid(self) -> bool {
            self.material().is_liquid()
        }

        /// Mirrors `Block.isOpaqueCube` for the variants the shim keeps.
        pub fn is_opaque_cube(self) -> bool {
            !matches!(
                self,
                Block::Air | Block::FlowingWater | Block::StationaryWater | Block::Bed | Block::MobSpawner
            )
        }

        pub fn has_collision(self) -> bool {
            !matches!(self, Block::Air | Block::FlowingWater | Block::StationaryWater)
        }
    }
}

pub mod biome {
    //! PORT-STUB: only the classification from `src/world/gen/biome.zig`.

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum Biome {
        Tundra,
        Savanna,
        Desert,
        Swampland,
        Taiga,
        Shrubland,
        Forest,
        Plains,
        SeasonalForest,
        Rainforest,
    }

    impl Biome {
        /// `std.enums.values(Biome)` in declaration order.
        pub const VALUES: [Biome; 10] = [
            Biome::Tundra,
            Biome::Savanna,
            Biome::Desert,
            Biome::Swampland,
            Biome::Taiga,
            Biome::Shrubland,
            Biome::Forest,
            Biome::Plains,
            Biome::SeasonalForest,
            Biome::Rainforest,
        ];
    }

    fn classify_exact(temperature: f32, humidity: f32) -> Biome {
        let rainfall = humidity * temperature;
        if temperature < 0.1 {
            return Biome::Tundra;
        }
        if rainfall < 0.2 {
            if temperature < 0.5 {
                return Biome::Tundra;
            }
            if temperature < 0.95 {
                return Biome::Savanna;
            }
            return Biome::Desert;
        }
        if rainfall > 0.5 && temperature < 0.7 {
            return Biome::Swampland;
        }
        if temperature < 0.5 {
            return Biome::Taiga;
        }
        if temperature < 0.97 {
            if rainfall < 0.35 {
                return Biome::Shrubland;
            }
            return Biome::Forest;
        }
        if rainfall < 0.45 {
            return Biome::Plains;
        }
        if rainfall < 0.9 {
            return Biome::SeasonalForest;
        }
        Biome::Rainforest
    }

    pub fn classify(temperature: f64, humidity: f64) -> Biome {
        let q_temp: i32 = (temperature * 63.0) as i32;
        let q_humidity: i32 = (humidity * 63.0) as i32;
        classify_exact(q_temp as f32 / 63.0, q_humidity as f32 / 63.0)
    }
}

pub mod mob_spawner {
    //! PORT-STUB: minimal stand-in for `src/world/mob_spawner.zig`. Only the
    //! state `mob_spawner.zig` ticks is kept (NBT store/load is not needed).

    pub const ID_KEY: &str = "MobSpawner";
    pub const DEFAULT_MOB: &str = "Pig";
    pub const MAX_MOB_NAME: usize = 32;
    pub const INITIAL_DELAY: i32 = 20;
    pub const IDLE_DELAY: i32 = -1;
    pub const DELAY_FLOOR: i32 = 200;
    pub const DELAY_SPREAD: i32 = 600;
    pub const SPIN_NUMERATOR: f64 = 1000.0;
    pub const SPIN_DENOMINATOR: f64 = 200.0;

    fn name_buffer(name: &str) -> [u8; MAX_MOB_NAME] {
        let mut out = [0u8; MAX_MOB_NAME];
        out[..name.len()].copy_from_slice(name.as_bytes());
        out
    }

    #[derive(Clone, Debug)]
    pub struct MobSpawner {
        pub mob: [u8; MAX_MOB_NAME],
        pub mob_length: u8,
        pub delay: i32,
        pub yaw: f64,
        pub prev_yaw: f64,
    }

    impl Default for MobSpawner {
        fn default() -> MobSpawner {
            MobSpawner {
                mob: name_buffer(DEFAULT_MOB),
                mob_length: DEFAULT_MOB.len() as u8,
                delay: INITIAL_DELAY,
                yaw: 0.0,
                prev_yaw: 0.0,
            }
        }
    }

    impl MobSpawner {
        pub fn mob_name(&self) -> &str {
            std::str::from_utf8(&self.mob[..self.mob_length as usize]).unwrap_or("")
        }

        pub fn set_mob_name(&mut self, name: &str) {
            let kept = name.len().min(MAX_MOB_NAME);
            self.mob[..kept].copy_from_slice(&name.as_bytes()[..kept]);
            self.mob_length = kept as u8;
        }

        pub fn spin(&mut self) {
            self.prev_yaw = self.yaw;
            self.yaw += SPIN_NUMERATOR / (self.delay as f64 + SPIN_DENOMINATOR);
            while self.yaw > 360.0 {
                self.yaw -= 360.0;
                self.prev_yaw -= 360.0;
            }
        }

        pub fn render_yaw(&self, partial_ticks: f64) -> f64 {
            self.prev_yaw + (self.yaw - self.prev_yaw) * partial_ticks
        }
    }
}

pub mod light {
    //! PORT-STUB: minimal stand-in for `src/world/light.zig`.

    use rosebed_core::world::block_pos::BlockPos;

    use super::World;
    use crate::shim::{Gpa, MobResult};

    pub const fn brightness_table(ambient: f32) -> [f32; 16] {
        let mut table = [0.0f32; 16];
        let mut level = 0;
        while level < 16 {
            let darkness = 1.0 - level as f32 / 15.0;
            table[level] = (1.0 - darkness) / (darkness * 3.0 + 1.0) * (1.0 - ambient) + ambient;
            level += 1;
        }
        table
    }

    pub const BRIGHTNESS_TABLE: [f32; 16] = brightness_table(0.05);

    pub fn level_at(world_map: &World, pos: BlockPos) -> u8 {
        let sky = world_map
            .get_sky_light(pos)
            .saturating_sub(world_map.skylight_subtracted);
        sky.max(world_map.get_block_light(pos))
    }

    pub fn brightness_at(world_map: &World, pos: BlockPos, minimum: u8) -> f32 {
        BRIGHTNESS_TABLE[level_at(world_map, pos).max(minimum) as usize]
    }

    /// PORT-STUB: the real relight propagates light across neighbours; this
    /// fills each column top-down, which is exact for the flat test worlds.
    pub fn relight_chunk(
        _gpa: Gpa,
        world_map: &mut World,
        chunk_x: i32,
        chunk_z: i32,
    ) -> MobResult<()> {
        let Some(chunk) = world_map.get_chunk_mut(chunk_x, chunk_z) else {
            return Ok(());
        };
        for x in 0..super::Chunk::WIDTH {
            for z in 0..super::Chunk::WIDTH {
                let mut light: u8 = 15;
                for y in (0..super::Chunk::HEIGHT).rev() {
                    if chunk.get_block(x, y, z).is_opaque_cube() {
                        light = 0;
                    }
                    chunk.set_sky_light(x, y, z, light);
                }
            }
        }
        Ok(())
    }
}

pub mod testing {
    //! PORT-STUB: `flatWorld` from `src/world/testing.zig`.

    use super::block::Block;
    use super::{Chunk, World};

    pub fn flat_world(floor_height: u32) -> World {
        let mut w = World::init();
        let chunk = w.create_chunk(0, 0);
        for x in 0..Chunk::WIDTH {
            for z in 0..Chunk::WIDTH {
                let mut y: u32 = 0;
                while y < floor_height {
                    chunk.set_block(x, y as usize, z, Block::Stone);
                    y += 1;
                }
            }
        }
        w
    }
}

pub mod block_update {
    //! PORT-STUB: only `bedRespawnSpot` from `src/world/block_update.zig`.

    use rosebed_core::world::block_pos::BlockPos;

    use super::block::Block;
    use super::World;

    const BED_FACING_MASK: u8 = 3;

    fn bed_facing(metadata: u8) -> u8 {
        metadata & BED_FACING_MASK
    }

    fn bed_step(facing: u8) -> [i32; 2] {
        match facing {
            0 => [0, 1],
            1 => [-1, 0],
            2 => [0, -1],
            _ => [1, 0],
        }
    }

    pub fn bed_respawn_spot(world_map: &World, pos: BlockPos, skip: i32) -> Option<[i32; 3]> {
        if world_map.get_block(pos) != Block::Bed {
            return None;
        }

        let step = bed_step(bed_facing(world_map.get_block_metadata(pos)));
        let mut remaining = skip;

        let mut ring: i32 = 0;
        while ring <= 1 {
            let from_x = pos.x - step[0] * ring - 1;
            let from_z = pos.z - step[1] * ring - 1;

            let mut sx = from_x;
            while sx <= from_x + 2 {
                let mut sz = from_z;
                while sz <= from_z + 2 {
                    if world_map
                        .get_block(BlockPos::new(sx, pos.y - 1, sz))
                        .is_opaque_cube()
                        && world_map.get_block(BlockPos::new(sx, pos.y, sz)) == Block::Air
                        && world_map.get_block(BlockPos::new(sx, pos.y + 1, sz)) == Block::Air
                    {
                        if remaining <= 0 {
                            return Some([sx, pos.y, sz]);
                        }
                        remaining -= 1;
                    }
                    sz += 1;
                }
                sx += 1;
            }
            ring += 1;
        }
        None
    }
}

pub mod pathfinder {
    //! PORT-STUB: minimal stand-in for `src/world/pathfinder.zig`. The A*
    //! search is not ported here, so `to_position` always finds no path.

    use rosebed_core::math::Vec3;
    use rosebed_core::world::block_pos::BlockPos;

    use crate::shim::{Gpa, MobResult};

    use super::World;

    #[derive(Clone, Copy, Debug, Default)]
    pub struct Mob {
        pub min_x: f64,
        pub min_y: f64,
        pub min_z: f64,
        pub width: f32,
        pub height: f32,
    }

    #[derive(Clone, Debug, Default)]
    pub struct Path {
        pub points: Vec<BlockPos>,
        pub index: usize,
    }

    impl Path {
        pub fn deinit(&mut self, _gpa: Gpa) {
            self.points.clear();
        }

        pub fn increment_index(&mut self) {
            self.index += 1;
        }

        pub fn is_finished(&self) -> bool {
            self.index >= self.points.len()
        }

        pub fn destination(&self) -> Option<BlockPos> {
            self.points.last().copied()
        }

        pub fn position(&self, _mob: Mob) -> Vec3 {
            let point = self.points[self.index];
            Vec3::new(point.x as f64, point.y as f64, point.z as f64)
        }
    }

    pub fn to_position(
        _gpa: Gpa,
        _world_map: &World,
        _mob: Mob,
        _target_x: f64,
        _target_y: f64,
        _target_z: f64,
        _max_distance: f32,
    ) -> MobResult<Option<Path>> {
        Ok(None)
    }

    pub fn to_block(
        gpa: Gpa,
        world_map: &World,
        mob: Mob,
        pos: BlockPos,
        max_distance: f32,
    ) -> MobResult<Option<Path>> {
        to_position(
            gpa,
            world_map,
            mob,
            pos.x as f64,
            pos.y as f64,
            pos.z as f64,
            max_distance,
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct ChunkCoord {
    pub x: i32,
    pub z: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Dimension {
    #[default]
    Overworld,
    Nether,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Difficulty {
    Peaceful,
    Easy,
    #[default]
    Normal,
    Hard,
}

impl Difficulty {
    fn rank(self) -> u8 {
        self as u8
    }

    pub fn at_least(self, floor: Difficulty) -> bool {
        self.rank() >= floor.rank()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stack {
    pub id: i16,
    pub count: i8,
    pub damage: i16,
}

#[derive(Clone)]
pub struct Chunk {
    pub x: i32,
    pub z: i32,
    blocks: Vec<block::Block>,
    metadata: Vec<u8>,
    sky_light: Vec<u8>,
    block_light: Vec<u8>,
    temperature: Vec<f32>,
    humidity: Vec<f32>,
    pub modified: bool,
}

impl Chunk {
    pub const WIDTH: usize = 16;
    pub const HEIGHT: usize = 128;

    pub fn new(x: i32, z: i32) -> Chunk {
        let climate_cells = Self::WIDTH * Self::WIDTH;
        Chunk {
            x,
            z,
            blocks: vec![block::Block::Air; Self::WIDTH * Self::HEIGHT * Self::WIDTH],
            metadata: vec![0; Self::WIDTH * Self::HEIGHT * Self::WIDTH],
            sky_light: vec![0; Self::WIDTH * Self::HEIGHT * Self::WIDTH],
            block_light: vec![0; Self::WIDTH * Self::HEIGHT * Self::WIDTH],
            temperature: vec![0.5; climate_cells],
            humidity: vec![0.5; climate_cells],
            modified: false,
        }
    }

    fn block_index(x: usize, y: usize, z: usize) -> usize {
        (x << 11) | (z << 7) | y
    }

    fn climate_index(x: usize, z: usize) -> usize {
        (z << 4) | x
    }

    pub fn get_block(&self, x: usize, y: usize, z: usize) -> block::Block {
        self.blocks[Self::block_index(x, y, z)]
    }

    pub fn set_block(&mut self, x: usize, y: usize, z: usize, id: block::Block) {
        self.blocks[Self::block_index(x, y, z)] = id;
        self.modified = true;
    }

    pub fn get_block_metadata(&self, x: usize, y: usize, z: usize) -> u8 {
        self.metadata[Self::block_index(x, y, z)]
    }

    pub fn set_block_metadata(&mut self, x: usize, y: usize, z: usize, value: u8) {
        self.metadata[Self::block_index(x, y, z)] = value;
        self.modified = true;
    }

    pub fn get_sky_light(&self, x: usize, y: usize, z: usize) -> u8 {
        self.sky_light[Self::block_index(x, y, z)]
    }

    pub fn set_sky_light(&mut self, x: usize, y: usize, z: usize, value: u8) {
        self.sky_light[Self::block_index(x, y, z)] = value;
        self.modified = true;
    }

    pub fn get_block_light(&self, x: usize, y: usize, z: usize) -> u8 {
        self.block_light[Self::block_index(x, y, z)]
    }

    pub fn set_block_light(&mut self, x: usize, y: usize, z: usize, value: u8) {
        self.block_light[Self::block_index(x, y, z)] = value;
        self.modified = true;
    }

    pub fn get_temperature(&self, x: usize, z: usize) -> f32 {
        self.temperature[Self::climate_index(x, z)]
    }

    pub fn get_humidity(&self, x: usize, z: usize) -> f32 {
        self.humidity[Self::climate_index(x, z)]
    }

    pub fn set_climate(&mut self, x: usize, z: usize, temperature: f32, humidity: f32) {
        let index = Self::climate_index(x, z);
        self.temperature[index] = temperature;
        self.humidity[index] = humidity;
    }
}

pub struct World {
    pub chunks: HashMap<ChunkCoord, Chunk>,
    pub difficulty: Difficulty,
    pub mob_spawners: HashMap<BlockPos, mob_spawner::MobSpawner>,
    pub skylight_subtracted: u8,
}

impl Default for World {
    fn default() -> World {
        World::init()
    }
}

impl World {
    pub fn init() -> World {
        World {
            chunks: HashMap::new(),
            difficulty: Difficulty::Normal,
            mob_spawners: HashMap::new(),
            skylight_subtracted: 0,
        }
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
            .or_insert_with(|| Chunk::new(chunk_x, chunk_z))
    }

    pub fn get_block(&self, pos: BlockPos) -> block::Block {
        if pos.y < 0 || pos.y >= Chunk::HEIGHT as i32 {
            return block::Block::Air;
        }
        let chunk = match self.get_chunk(
            pos.x.div_euclid(Chunk::WIDTH as i32),
            pos.z.div_euclid(Chunk::WIDTH as i32),
        ) {
            Some(chunk) => chunk,
            None => return block::Block::Air,
        };
        chunk.get_block(
            pos.x.rem_euclid(Chunk::WIDTH as i32) as usize,
            pos.y as usize,
            pos.z.rem_euclid(Chunk::WIDTH as i32) as usize,
        )
    }

    pub fn set_block(&mut self, pos: BlockPos, id: block::Block) {
        if pos.y < 0 || pos.y >= Chunk::HEIGHT as i32 {
            return;
        }
        let chunk = match self.chunks.get_mut(&ChunkCoord {
            x: pos.x.div_euclid(Chunk::WIDTH as i32),
            z: pos.z.div_euclid(Chunk::WIDTH as i32),
        }) {
            Some(chunk) => chunk,
            None => return,
        };
        chunk.set_block(
            pos.x.rem_euclid(Chunk::WIDTH as i32) as usize,
            pos.y as usize,
            pos.z.rem_euclid(Chunk::WIDTH as i32) as usize,
            id,
        );
    }

    /// PORT-STUB: the notification machinery of the real `World` (redstone,
    /// leaf decay, neighbour updates) is not needed here; only the block write.
    pub fn set_block_with_notify(&mut self, pos: BlockPos, id: block::Block) -> MobResult<()> {
        self.set_block(pos, id);
        Ok(())
    }

    pub fn get_sky_light(&self, pos: BlockPos) -> u8 {
        if pos.y < 0 {
            return 0;
        }
        if pos.y >= Chunk::HEIGHT as i32 {
            return 15;
        }
        let chunk = match self.get_chunk(
            pos.x.div_euclid(Chunk::WIDTH as i32),
            pos.z.div_euclid(Chunk::WIDTH as i32),
        ) {
            Some(chunk) => chunk,
            None => return 0,
        };
        chunk.get_sky_light(
            pos.x.rem_euclid(Chunk::WIDTH as i32) as usize,
            pos.y as usize,
            pos.z.rem_euclid(Chunk::WIDTH as i32) as usize,
        )
    }

    pub fn set_sky_light(&mut self, pos: BlockPos, value: u8) {
        if pos.y < 0 || pos.y >= Chunk::HEIGHT as i32 {
            return;
        }
        let Some(chunk) = self.chunks.get_mut(&ChunkCoord {
            x: pos.x.div_euclid(Chunk::WIDTH as i32),
            z: pos.z.div_euclid(Chunk::WIDTH as i32),
        }) else {
            return;
        };
        chunk.set_sky_light(
            pos.x.rem_euclid(Chunk::WIDTH as i32) as usize,
            pos.y as usize,
            pos.z.rem_euclid(Chunk::WIDTH as i32) as usize,
            value,
        );
    }

    pub fn get_block_light(&self, pos: BlockPos) -> u8 {
        if pos.y < 0 || pos.y >= Chunk::HEIGHT as i32 {
            return 0;
        }
        let chunk = match self.get_chunk(
            pos.x.div_euclid(Chunk::WIDTH as i32),
            pos.z.div_euclid(Chunk::WIDTH as i32),
        ) {
            Some(chunk) => chunk,
            None => return 0,
        };
        chunk.get_block_light(
            pos.x.rem_euclid(Chunk::WIDTH as i32) as usize,
            pos.y as usize,
            pos.z.rem_euclid(Chunk::WIDTH as i32) as usize,
        )
    }

    pub fn set_block_light(&mut self, pos: BlockPos, value: u8) {
        if pos.y < 0 || pos.y >= Chunk::HEIGHT as i32 {
            return;
        }
        let Some(chunk) = self.chunks.get_mut(&ChunkCoord {
            x: pos.x.div_euclid(Chunk::WIDTH as i32),
            z: pos.z.div_euclid(Chunk::WIDTH as i32),
        }) else {
            return;
        };
        chunk.set_block_light(
            pos.x.rem_euclid(Chunk::WIDTH as i32) as usize,
            pos.y as usize,
            pos.z.rem_euclid(Chunk::WIDTH as i32) as usize,
            value,
        );
    }

    pub fn get_block_metadata(&self, pos: BlockPos) -> u8 {
        if pos.y < 0 || pos.y >= Chunk::HEIGHT as i32 {
            return 0;
        }
        let chunk = match self.get_chunk(
            pos.x.div_euclid(Chunk::WIDTH as i32),
            pos.z.div_euclid(Chunk::WIDTH as i32),
        ) {
            Some(chunk) => chunk,
            None => return 0,
        };
        chunk.get_block_metadata(
            pos.x.rem_euclid(Chunk::WIDTH as i32) as usize,
            pos.y as usize,
            pos.z.rem_euclid(Chunk::WIDTH as i32) as usize,
        )
    }

    pub fn biome_at(&self, x: i32, z: i32) -> biome::Biome {
        let chunk = match self.get_chunk(
            x.div_euclid(Chunk::WIDTH as i32),
            z.div_euclid(Chunk::WIDTH as i32),
        ) {
            Some(chunk) => chunk,
            None => return biome::Biome::Plains,
        };
        let local_x = x.rem_euclid(Chunk::WIDTH as i32) as usize;
        let local_z = z.rem_euclid(Chunk::WIDTH as i32) as usize;
        biome::classify(
            chunk.get_temperature(local_x, local_z) as f64,
            chunk.get_humidity(local_x, local_z) as f64,
        )
    }

    pub fn mob_spawner_at(&mut self, pos: BlockPos) -> Option<&mut mob_spawner::MobSpawner> {
        self.mob_spawners.get_mut(&pos)
    }

    pub fn add_mob_spawner(&mut self, pos: BlockPos) -> &mut mob_spawner::MobSpawner {
        self.mob_spawners.entry(pos).or_default()
    }

    pub fn forget_orphan_spawners(&mut self) {
        let orphans: Vec<BlockPos> = self
            .mob_spawners
            .keys()
            .copied()
            .filter(|pos| {
                if self.get_chunk(
                    pos.x.div_euclid(Chunk::WIDTH as i32),
                    pos.z.div_euclid(Chunk::WIDTH as i32),
                ).is_none()
                {
                    return false;
                }
                self.get_block(*pos) != block::Block::MobSpawner
            })
            .collect();
        for pos in orphans {
            self.mob_spawners.remove(&pos);
        }
    }

    /// The positions of every registered spawner, for `tickAll` to iterate.
    pub fn mob_spawner_positions(&self) -> Vec<BlockPos> {
        self.mob_spawners.keys().copied().collect()
    }
}

pub use biome::Biome;
pub use block::{Block, Material};
