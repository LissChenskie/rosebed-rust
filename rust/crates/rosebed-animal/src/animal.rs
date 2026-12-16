//! Port of `src/game/entity/Animal.zig`.
//!
//! The Zig file pulls in `Entity`, `mob`, `physics`, the `world` package and
//! the generated `assets` package. Only `rosebed-core` (math, `JavaRandom`,
//! `BlockPos`, `Aabb`) has been ported so far, so this crate carries local
//! shims for exactly the surface Animal uses. Every shim is marked
//! `PORT-STUB` and keeps the original signatures and behavior for the subset
//! this file exercises.

use rosebed_core::math::Vec3;
use rosebed_core::math::util;

use world::{Block, BlockPos, JavaRandom, World};

// ---------------------------------------------------------------------------
// PORT-STUB: `assets` package (`src/assets/root.zig`).
//
// The generated asset table is not part of this repository checkout. Animal
// only passes `Sound` values around, so the shim keeps the type and the handful
// of sound constants it names.
// ---------------------------------------------------------------------------
pub mod assets {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Sound {
        pub key: &'static str,
    }

    impl Sound {
        pub const fn new(key: &'static str) -> Sound {
            Sound { key }
        }
    }

    pub mod sounds {
        pub mod random {
            use super::super::Sound;

            pub const HURT: Sound = Sound::new("random.hurt");
            pub const FIZZ: Sound = Sound::new("random.fizz");
        }

        pub mod step {
            use super::super::Sound;

            pub const STONE: Sound = Sound::new("step.stone");
            pub const WOOD: Sound = Sound::new("step.wood");
            pub const GRAVEL: Sound = Sound::new("step.gravel");
            pub const GRASS: Sound = Sound::new("step.grass");
            pub const CLOTH: Sound = Sound::new("step.cloth");
            pub const SAND: Sound = Sound::new("step.sand");
        }
    }
}

// ---------------------------------------------------------------------------
// PORT-STUB: `mob` (`src/game/mob.zig`).
//
// Animal only mentions `Mob.Id` (a `u16`); the full mob registry is not
// modelled here.
// ---------------------------------------------------------------------------
pub mod mob {
    pub type Id = u16;
}

// ---------------------------------------------------------------------------
// PORT-STUB: `world` package (`src/world/root.zig`).
//
// In-memory chunks, lighting, weather, the blocks Animal's tests place, the A*
// pathfinder and entity NBT are mirrored. Everything else the real World holds
// (updates, saving, fluids simulation, block behaviors, ...) is out of scope.
// ---------------------------------------------------------------------------
pub mod world {
    use std::collections::HashMap;

    use rosebed_core::math::Vec3;

    pub use rosebed_core::world::block_pos::BlockPos;
    pub use rosebed_core::world::java_random::JavaRandom;

    pub const CHUNK_WIDTH: usize = 16;
    pub const CHUNK_HEIGHT: usize = 128;
    pub const CHUNK_VOLUME: usize = CHUNK_WIDTH * CHUNK_HEIGHT * CHUNK_WIDTH;

    // -- block.zig ---------------------------------------------------------

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub enum Material {
        Air,
        Fire,
        Grass,
        Ground,
        Sand,
        Wood,
        Plants,
        Water,
        Lava,
        Rock,
        Cactus,
        Circuits,
        Snow,
        Web,
    }

    impl Material {
        pub fn blocks_grass(self) -> bool {
            !matches!(
                self,
                Material::Air
                    | Material::Fire
                    | Material::Plants
                    | Material::Snow
                    | Material::Circuits
            )
        }

        pub fn is_liquid(self) -> bool {
            matches!(self, Material::Water | Material::Lava)
        }

        pub fn is_solid(self) -> bool {
            self.blocks_grass() && !self.is_liquid()
        }
    }

    /// PORT-STUB: only the block kinds Animal and its tests can meet are
    /// listed; the real `Block` is a `u8` enum with the full vanilla table in a
    /// registry. Discriminants match the original.
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    #[repr(u8)]
    pub enum Block {
        Air = 0,
        Stone = 1,
        Grass = 2,
        Dirt = 3,
        FlowingWater = 8,
        StationaryWater = 9,
        FlowingLava = 10,
        StationaryLava = 11,
        Web = 30,
        Fire = 51,
        Farmland = 60,
        Ladder = 65,
        SnowLayer = 78,
        Cactus = 81,
        Fence = 85,
        SoulSand = 88,
    }

    impl Block {
        pub fn material(self) -> Material {
            match self {
                Block::Air => Material::Air,
                Block::Stone => Material::Rock,
                Block::Grass => Material::Grass,
                Block::Dirt => Material::Ground,
                Block::FlowingWater | Block::StationaryWater => Material::Water,
                Block::FlowingLava | Block::StationaryLava => Material::Lava,
                Block::Web => Material::Web,
                Block::Fire => Material::Fire,
                Block::Farmland => Material::Ground,
                Block::Ladder => Material::Circuits,
                Block::SnowLayer => Material::Snow,
                Block::Cactus => Material::Cactus,
                Block::Fence => Material::Wood,
                Block::SoulSand => Material::Sand,
            }
        }

        pub fn step_sound(self) -> StepSound {
            match self {
                Block::Stone => StepSound::Stone,
                Block::Grass => StepSound::Grass,
                Block::Dirt | Block::Farmland => StepSound::Gravel,
                Block::Fire | Block::Ladder | Block::Fence => StepSound::Wood,
                Block::SnowLayer | Block::Cactus => StepSound::Cloth,
                Block::SoulSand => StepSound::Sand,
                _ => StepSound::Powder,
            }
        }

        pub fn has_collision(self) -> bool {
            match self {
                Block::Air
                | Block::FlowingWater
                | Block::StationaryWater
                | Block::FlowingLava
                | Block::StationaryLava
                | Block::Fire
                | Block::Web => false,
                // `if (self == .ladder) return true;` in the original.
                Block::Ladder => true,
                _ => self.material().is_solid(),
            }
        }

        pub fn is_opaque_cube(self) -> bool {
            match self {
                Block::Air
                | Block::FlowingWater
                | Block::StationaryWater
                | Block::FlowingLava
                | Block::StationaryLava
                | Block::Web
                | Block::Fire
                | Block::Ladder
                | Block::SnowLayer
                | Block::Cactus => false,
                _ => true,
            }
        }

        pub fn is_liquid(self) -> bool {
            self.material().is_liquid()
        }

        pub fn is_solid(self) -> bool {
            self.material().is_solid()
        }

        pub fn slipperiness(self) -> f32 {
            DEFAULT_SLIPPERINESS
        }
    }

    pub const LADDER_CLIMB_CAP: f64 = 0.15f32 as f64;
    pub const LADDER_CLIMB_LIFT: f64 = 0.2;
    pub const DEFAULT_SLIPPERINESS: f32 = 0.6;
    pub const SOUL_SAND_DRAG: f64 = 0.4;
    pub const WEB_DRAG: f64 = 0.25;
    pub const WEB_VERTICAL_DRAG: f64 = 0.05f32 as f64;

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub enum StepSound {
        Powder,
        Wood,
        Gravel,
        Grass,
        Stone,
        Metal,
        Glass,
        Cloth,
        Sand,
    }

    impl StepSound {
        pub fn walk(self) -> super::assets::Sound {
            use super::assets::sounds::step;
            match self {
                StepSound::Powder | StepSound::Stone | StepSound::Metal | StepSound::Glass => {
                    step::STONE
                }
                StepSound::Wood => step::WOOD,
                StepSound::Gravel => step::GRAVEL,
                StepSound::Grass => step::GRASS,
                StepSound::Cloth => step::CLOTH,
                StepSound::Sand => step::SAND,
            }
        }

        pub fn volume(self) -> f32 {
            1.0
        }

        pub fn pitch(self) -> f32 {
            match self {
                StepSound::Metal => 1.5,
                _ => 1.0,
            }
        }
    }

    // -- NibbleArray.zig / Chunk.zig ---------------------------------------

    fn block_index(x: u32, y: u32, z: u32) -> usize {
        (((x as usize) << 11) | ((z as usize) << 7)) | y as usize
    }

    fn nibble_get(data: &[u8], x: u32, y: u32, z: u32) -> u8 {
        let i = block_index(x, y, z);
        let byte = data[i >> 1];
        if i & 1 == 0 { byte & 0x0F } else { byte >> 4 }
    }

    fn nibble_set(data: &mut [u8], x: u32, y: u32, z: u32, value: u8) {
        let i = block_index(x, y, z);
        let b = i >> 1;
        if i & 1 == 0 {
            data[b] = (data[b] & 0xF0) | (value & 0x0F);
        } else {
            data[b] = (data[b] & 0x0F) | ((value & 0x0F) << 4);
        }
    }

    fn height_map_index(x: u32, z: u32) -> usize {
        ((z as usize) << 4) | x as usize
    }

    #[derive(Clone)]
    pub struct Chunk {
        pub x: i32,
        pub z: i32,
        blocks: Vec<Block>,
        metadata: Vec<u8>,
        sky_light: Vec<u8>,
        block_light: Vec<u8>,
        height_map: Vec<u8>,
        temperature: Vec<f32>,
        humidity: Vec<f32>,
        pub modified: bool,
    }

    impl Chunk {
        pub fn init(x: i32, z: i32) -> Chunk {
            Chunk {
                x,
                z,
                blocks: vec![Block::Air; CHUNK_VOLUME],
                metadata: vec![0; CHUNK_VOLUME / 2],
                sky_light: vec![0; CHUNK_VOLUME / 2],
                block_light: vec![0; CHUNK_VOLUME / 2],
                height_map: vec![0; CHUNK_WIDTH * CHUNK_WIDTH],
                temperature: vec![0.5; CHUNK_WIDTH * CHUNK_WIDTH],
                humidity: vec![0.5; CHUNK_WIDTH * CHUNK_WIDTH],
                modified: false,
            }
        }

        pub fn get_block(&self, x: u32, y: u32, z: u32) -> Block {
            self.blocks[block_index(x, y, z)]
        }

        pub fn set_block(&mut self, x: u32, y: u32, z: u32, id: Block) {
            self.blocks[block_index(x, y, z)] = id;
            self.modified = true;
        }

        pub fn get_block_metadata(&self, x: u32, y: u32, z: u32) -> u8 {
            nibble_get(&self.metadata, x, y, z)
        }

        pub fn set_block_metadata(&mut self, x: u32, y: u32, z: u32, value: u8) {
            nibble_set(&mut self.metadata, x, y, z, value);
            self.modified = true;
        }

        pub fn get_height_value(&self, x: u32, z: u32) -> u8 {
            self.height_map[height_map_index(x, z)]
        }

        pub fn set_height_value(&mut self, x: u32, z: u32, value: u8) {
            self.height_map[height_map_index(x, z)] = value;
            self.modified = true;
        }

        pub fn get_sky_light(&self, x: u32, y: u32, z: u32) -> u8 {
            nibble_get(&self.sky_light, x, y, z)
        }

        pub fn set_sky_light(&mut self, x: u32, y: u32, z: u32, value: u8) {
            nibble_set(&mut self.sky_light, x, y, z, value);
            self.modified = true;
        }

        pub fn get_block_light(&self, x: u32, y: u32, z: u32) -> u8 {
            nibble_get(&self.block_light, x, y, z)
        }

        pub fn set_block_light(&mut self, x: u32, y: u32, z: u32, value: u8) {
            nibble_set(&mut self.block_light, x, y, z, value);
            self.modified = true;
        }

        pub fn get_temperature(&self, x: u32, z: u32) -> f32 {
            self.temperature[height_map_index(x, z)]
        }

        pub fn get_humidity(&self, x: u32, z: u32) -> f32 {
            self.humidity[height_map_index(x, z)]
        }

        pub fn set_climate(&mut self, x: u32, z: u32, temperature: f32, humidity: f32) {
            self.temperature[height_map_index(x, z)] = temperature;
            self.humidity[height_map_index(x, z)] = humidity;
        }
    }

    // -- Weather.zig -------------------------------------------------------

    #[derive(Clone, Copy, Default)]
    pub struct Weather {
        pub raining: bool,
        pub rain_time: i32,
        pub thundering: bool,
        pub thunder_time: i32,
        pub rain_strength: f32,
        pub prev_rain_strength: f32,
        pub thunder_strength: f32,
        pub prev_thunder_strength: f32,
        pub flash: i32,
    }

    impl Weather {
        pub const RAIN_THRESHOLD: f32 = 0.2;

        pub fn rain_strength(self, partial_ticks: f32) -> f32 {
            self.prev_rain_strength + (self.rain_strength - self.prev_rain_strength) * partial_ticks
        }

        pub fn is_raining(self) -> bool {
            self.rain_strength(1.0) > Self::RAIN_THRESHOLD
        }
    }

    // -- gen/biome.zig -----------------------------------------------------

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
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
        pub fn snows(self) -> bool {
            matches!(self, Biome::Tundra | Biome::Taiga)
        }

        pub fn rains(self) -> bool {
            self != Biome::Desert
        }

        pub fn can_spawn_lightning_bolt(self) -> bool {
            !self.snows() && self.rains()
        }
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
        let q_temp = (temperature * 63.0) as i32;
        let q_humidity = (humidity * 63.0) as i32;
        classify_exact(q_temp as f32 / 63.0, q_humidity as f32 / 63.0)
    }

    // -- World.zig ---------------------------------------------------------

    pub struct World {
        chunks: HashMap<(i32, i32), Chunk>,
        pub rand: JavaRandom,
        pub skylight_subtracted: u8,
        pub brightness: [f32; 16],
        pub weather: Weather,
        pub has_sky: bool,
    }

    impl World {
        pub fn new() -> World {
            World {
                chunks: HashMap::new(),
                rand: JavaRandom::new(0),
                skylight_subtracted: 0,
                brightness: light::brightness_table(0.05),
                weather: Weather::default(),
                has_sky: true,
            }
        }

        fn floor_div(value: i32, divisor: i32) -> i32 {
            value.div_euclid(divisor)
        }

        fn floor_mod(value: i32, divisor: i32) -> i32 {
            value.rem_euclid(divisor)
        }

        pub fn get_chunk(&self, chunk_x: i32, chunk_z: i32) -> Option<&Chunk> {
            self.chunks.get(&(chunk_x, chunk_z))
        }

        pub fn get_chunk_mut(&mut self, chunk_x: i32, chunk_z: i32) -> Option<&mut Chunk> {
            self.chunks.get_mut(&(chunk_x, chunk_z))
        }

        pub fn create_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> &mut Chunk {
            self.chunks
                .entry((chunk_x, chunk_z))
                .or_insert_with(|| Chunk::init(chunk_x, chunk_z))
        }

        pub fn get_block(&self, pos: BlockPos) -> Block {
            if pos.y < 0 || pos.y >= CHUNK_HEIGHT as i32 {
                return Block::Air;
            }
            let chunk = match self.get_chunk(
                Self::floor_div(pos.x, CHUNK_WIDTH as i32),
                Self::floor_div(pos.z, CHUNK_WIDTH as i32),
            ) {
                Some(chunk) => chunk,
                None => return Block::Air,
            };
            chunk.get_block(
                Self::floor_mod(pos.x, CHUNK_WIDTH as i32) as u32,
                pos.y as u32,
                Self::floor_mod(pos.z, CHUNK_WIDTH as i32) as u32,
            )
        }

        pub fn set_block(&mut self, pos: BlockPos, id: Block) {
            if pos.y < 0 || pos.y >= CHUNK_HEIGHT as i32 {
                return;
            }
            let chunk = match self.get_chunk_mut(
                Self::floor_div(pos.x, CHUNK_WIDTH as i32),
                Self::floor_div(pos.z, CHUNK_WIDTH as i32),
            ) {
                Some(chunk) => chunk,
                None => return,
            };
            chunk.set_block(
                Self::floor_mod(pos.x, CHUNK_WIDTH as i32) as u32,
                pos.y as u32,
                Self::floor_mod(pos.z, CHUNK_WIDTH as i32) as u32,
                id,
            );
        }

        pub fn get_sky_light(&self, pos: BlockPos) -> u8 {
            if pos.y < 0 {
                return 0;
            }
            if pos.y >= CHUNK_HEIGHT as i32 {
                return 15;
            }
            let chunk = match self.get_chunk(
                Self::floor_div(pos.x, CHUNK_WIDTH as i32),
                Self::floor_div(pos.z, CHUNK_WIDTH as i32),
            ) {
                Some(chunk) => chunk,
                None => return 0,
            };
            chunk.get_sky_light(
                Self::floor_mod(pos.x, CHUNK_WIDTH as i32) as u32,
                pos.y as u32,
                Self::floor_mod(pos.z, CHUNK_WIDTH as i32) as u32,
            )
        }

        pub fn set_sky_light(&mut self, pos: BlockPos, value: u8) {
            if pos.y < 0 || pos.y >= CHUNK_HEIGHT as i32 {
                return;
            }
            let chunk = match self.get_chunk_mut(
                Self::floor_div(pos.x, CHUNK_WIDTH as i32),
                Self::floor_div(pos.z, CHUNK_WIDTH as i32),
            ) {
                Some(chunk) => chunk,
                None => return,
            };
            chunk.set_sky_light(
                Self::floor_mod(pos.x, CHUNK_WIDTH as i32) as u32,
                pos.y as u32,
                Self::floor_mod(pos.z, CHUNK_WIDTH as i32) as u32,
                value,
            );
        }

        pub fn get_block_light(&self, pos: BlockPos) -> u8 {
            if pos.y < 0 || pos.y >= CHUNK_HEIGHT as i32 {
                return 0;
            }
            let chunk = match self.get_chunk(
                Self::floor_div(pos.x, CHUNK_WIDTH as i32),
                Self::floor_div(pos.z, CHUNK_WIDTH as i32),
            ) {
                Some(chunk) => chunk,
                None => return 0,
            };
            chunk.get_block_light(
                Self::floor_mod(pos.x, CHUNK_WIDTH as i32) as u32,
                pos.y as u32,
                Self::floor_mod(pos.z, CHUNK_WIDTH as i32) as u32,
            )
        }

        pub fn get_block_metadata(&self, pos: BlockPos) -> u8 {
            if pos.y < 0 || pos.y >= CHUNK_HEIGHT as i32 {
                return 0;
            }
            let chunk = match self.get_chunk(
                Self::floor_div(pos.x, CHUNK_WIDTH as i32),
                Self::floor_div(pos.z, CHUNK_WIDTH as i32),
            ) {
                Some(chunk) => chunk,
                None => return 0,
            };
            chunk.get_block_metadata(
                Self::floor_mod(pos.x, CHUNK_WIDTH as i32) as u32,
                pos.y as u32,
                Self::floor_mod(pos.z, CHUNK_WIDTH as i32) as u32,
            )
        }

        pub fn can_block_see_the_sky(&self, pos: BlockPos) -> bool {
            let chunk = match self.get_chunk(
                Self::floor_div(pos.x, CHUNK_WIDTH as i32),
                Self::floor_div(pos.z, CHUNK_WIDTH as i32),
            ) {
                Some(chunk) => chunk,
                None => return false,
            };
            let height = chunk.get_height_value(
                Self::floor_mod(pos.x, CHUNK_WIDTH as i32) as u32,
                Self::floor_mod(pos.z, CHUNK_WIDTH as i32) as u32,
            );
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
            if max_y < 0 || min_y >= CHUNK_HEIGHT as i32 {
                return false;
            }
            let width = CHUNK_WIDTH as i32;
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

        pub fn find_top_solid_block(&self, x: i32, z: i32) -> i32 {
            let mut y: i32 = CHUNK_HEIGHT as i32 - 1;
            while y > 0 {
                let material = self.get_block(BlockPos::new(x, y, z)).material();
                if material.is_solid() || material.is_liquid() {
                    return y + 1;
                }
                y -= 1;
            }
            -1
        }

        pub fn biome_at(&self, x: i32, z: i32) -> Biome {
            let chunk = match self.get_chunk(
                Self::floor_div(x, CHUNK_WIDTH as i32),
                Self::floor_div(z, CHUNK_WIDTH as i32),
            ) {
                Some(chunk) => chunk,
                None => return Biome::Plains,
            };
            let local_x = Self::floor_mod(x, CHUNK_WIDTH as i32) as u32;
            let local_z = Self::floor_mod(z, CHUNK_WIDTH as i32) as u32;
            classify(
                chunk.get_temperature(local_x, local_z) as f64,
                chunk.get_humidity(local_x, local_z) as f64,
            )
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

        pub fn play_sound_effect(
            &self,
            _at: Vec3,
            _sound: super::assets::Sound,
            _volume: f32,
            _pitch: f32,
        ) {
            // The Zig original forwards to an optional sound sink; tests leave
            // it unset.
        }
    }

    // -- light.zig ---------------------------------------------------------

    pub mod light {
        use super::{BlockPos, World};

        pub fn brightness_table(ambient: f32) -> [f32; 16] {
            let mut table = [0.0f32; 16];
            for (level, entry) in table.iter_mut().enumerate() {
                let darkness = 1.0 - level as f32 / 15.0;
                *entry = (1.0 - darkness) / (darkness * 3.0 + 1.0) * (1.0 - ambient) + ambient;
            }
            table
        }

        fn stored_level_at(world_map: &World, pos: BlockPos) -> u8 {
            let sky = world_map
                .get_sky_light(pos)
                .saturating_sub(world_map.skylight_subtracted);
            sky.max(world_map.get_block_light(pos))
        }

        pub fn level_at(world_map: &World, pos: BlockPos) -> u8 {
            // PORT-STUB: the slab/stairs neighbor-borrowing case of the
            // original cannot arise with the block subset modelled here.
            stored_level_at(world_map, pos)
        }

        pub fn brightness_at(world_map: &World, pos: BlockPos, minimum: u8) -> f32 {
            world_map.brightness[level_at(world_map, pos).max(minimum) as usize]
        }
    }

    // -- fluid.zig ---------------------------------------------------------

    pub mod fluid {
        use rosebed_core::math::Vec3;

        use super::{BlockPos, Material, World};

        pub const MAX_DECAY: i32 = 8;
        pub const FALLING: u8 = 8;

        pub fn percent_air(meta: u8) -> f32 {
            let level: u8 = if meta >= FALLING { 0 } else { meta };
            (level as u32 + 1) as f32 / 9.0
        }

        fn effective_flow_decay(world_map: &World, pos: BlockPos, material: Material) -> i32 {
            let decay = if world_map.get_block(pos).material() == material {
                world_map.get_block_metadata(pos) as i32
            } else {
                -1
            };
            if decay >= MAX_DECAY { 0 } else { decay }
        }

        fn is_block_solid(world_map: &World, pos: BlockPos, material: Material) -> bool {
            let target = world_map.get_block(pos).material();
            if target == material {
                return false;
            }
            target.is_solid()
        }

        const VECTOR_ORDER: [(i32, i32); 4] = [(-1, 0), (0, -1), (1, 0), (0, 1)];

        pub fn flow_vector(world_map: &World, pos: BlockPos) -> Vec3 {
            let mut vector = Vec3::new(0.0, 0.0, 0.0);
            let material = world_map.get_block(pos).material();
            if !matches!(material, Material::Water | Material::Lava) {
                return vector;
            }
            let decay = effective_flow_decay(world_map, pos, material);

            for (dx, dz) in VECTOR_ORDER {
                let nx = pos.x + dx;
                let nz = pos.z + dz;
                let mut neighbor_decay =
                    effective_flow_decay(world_map, BlockPos::new(nx, pos.y, nz), material);

                if neighbor_decay < 0 {
                    if world_map
                        .get_block(BlockPos::new(nx, pos.y, nz))
                        .material()
                        .is_solid()
                    {
                        continue;
                    }
                    neighbor_decay =
                        effective_flow_decay(world_map, BlockPos::new(nx, pos.y - 1, nz), material);
                    if neighbor_decay < 0 {
                        continue;
                    }
                    let difference = (neighbor_decay - (decay - MAX_DECAY)) as f64;
                    vector = vector.add(Vec3::new(
                        dx as f64 * difference,
                        0.0,
                        dz as f64 * difference,
                    ));
                } else {
                    let difference = (neighbor_decay - decay) as f64;
                    vector = vector.add(Vec3::new(
                        dx as f64 * difference,
                        0.0,
                        dz as f64 * difference,
                    ));
                }
            }

            if world_map.get_block_metadata(pos) >= FALLING {
                let blocked = is_block_solid(world_map, pos.offset(0, 0, -1), material)
                    || is_block_solid(world_map, pos.offset(0, 0, 1), material)
                    || is_block_solid(world_map, pos.offset(-1, 0, 0), material)
                    || is_block_solid(world_map, pos.offset(1, 0, 0), material)
                    || is_block_solid(world_map, pos.offset(0, 1, -1), material)
                    || is_block_solid(world_map, pos.offset(0, 1, 1), material)
                    || is_block_solid(world_map, pos.offset(-1, 1, 0), material)
                    || is_block_solid(world_map, pos.offset(1, 1, 0), material);
                if blocked {
                    vector = vector.normalize().add(Vec3::new(0.0, -6.0, 0.0));
                }
            }

            vector.normalize()
        }
    }

    // -- pathfinder.zig ----------------------------------------------------

    pub mod pathfinder {
        use std::collections::HashMap;

        use rosebed_core::math::Vec3;
        use rosebed_core::math::util;

        use super::{Block, BlockPos, Material, World};

        #[derive(Clone, Copy)]
        pub struct Size {
            pub x: i32,
            pub y: i32,
            pub z: i32,
        }

        #[derive(Clone, Copy)]
        pub struct Mob {
            pub min_x: f64,
            pub min_y: f64,
            pub min_z: f64,
            pub width: f32,
            pub height: f32,
        }

        impl Mob {
            fn size(self) -> Size {
                Size {
                    x: util::floor_float(self.width + 1.0),
                    y: util::floor_float(self.height + 1.0),
                    z: util::floor_float(self.width + 1.0),
                }
            }

            fn footprint_offset(self) -> f64 {
                (self.width + 1.0) as i32 as f64 * 0.5
            }
        }

        #[derive(Clone, Debug)]
        pub struct Path {
            pub points: Vec<BlockPos>,
            pub index: usize,
        }

        impl Path {
            pub fn new(points: Vec<BlockPos>) -> Path {
                Path { points, index: 0 }
            }

            pub fn deinit(&mut self) {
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

            pub fn position(&self, mob: Mob) -> Vec3 {
                let offset = mob.footprint_offset();
                let point = self.points[self.index];
                Vec3::new(
                    point.x as f64 + offset,
                    point.y as f64,
                    point.z as f64 + offset,
                )
            }
        }

        #[derive(Clone, Copy, PartialEq, Eq)]
        enum Clearance {
            Blocked,
            Water,
            Lava,
            Open,
        }

        struct Node {
            point: BlockPos,
            total_distance: f32,
            distance_to_next: f32,
            priority: f32,
            previous: Option<u32>,
            heap_index: Option<u32>,
            closed: bool,
        }

        impl Node {
            fn new(point: BlockPos) -> Node {
                Node {
                    point,
                    total_distance: 0.0,
                    distance_to_next: 0.0,
                    priority: 0.0,
                    previous: None,
                    heap_index: None,
                    closed: false,
                }
            }
        }

        struct Finder<'a> {
            world_map: &'a World,
            nodes: Vec<Node>,
            lookup: HashMap<BlockPos, u32>,
            heap: Vec<u32>,
        }

        impl<'a> Finder<'a> {
            fn new(world_map: &'a World) -> Finder<'a> {
                Finder {
                    world_map,
                    nodes: Vec::new(),
                    lookup: HashMap::new(),
                    heap: Vec::new(),
                }
            }

            fn open_point(&mut self, point: BlockPos) -> u32 {
                if let Some(&index) = self.lookup.get(&point) {
                    return index;
                }
                let index = self.nodes.len() as u32;
                self.nodes.push(Node::new(point));
                self.lookup.insert(point, index);
                index
            }

            fn add_to_heap(&mut self, index: u32) {
                self.heap.push(index);
                let slot = self.heap.len() as u32 - 1;
                self.nodes[index as usize].heap_index = Some(slot);
                self.sort_back(slot);
            }

            fn dequeue(&mut self) -> u32 {
                let first = self.heap[0];
                let last = self.heap.pop().unwrap();
                if !self.heap.is_empty() {
                    self.heap[0] = last;
                    self.nodes[last as usize].heap_index = Some(0);
                    self.sort_forward(0);
                }
                self.nodes[first as usize].heap_index = None;
                first
            }

            fn change_priority(&mut self, index: u32, priority: f32) {
                let previous = self.nodes[index as usize].priority;
                self.nodes[index as usize].priority = priority;
                let slot = self.nodes[index as usize].heap_index.unwrap();
                if priority < previous {
                    self.sort_back(slot);
                } else {
                    self.sort_forward(slot);
                }
            }

            fn sort_back(&mut self, start: u32) {
                let mut slot = start;
                let index = self.heap[slot as usize];
                let priority = self.nodes[index as usize].priority;

                while slot > 0 {
                    let parent = (slot - 1) >> 1;
                    let parent_index = self.heap[parent as usize];
                    if priority >= self.nodes[parent_index as usize].priority {
                        break;
                    }
                    self.heap[slot as usize] = parent_index;
                    self.nodes[parent_index as usize].heap_index = Some(slot);
                    slot = parent;
                }

                self.heap[slot as usize] = index;
                self.nodes[index as usize].heap_index = Some(slot);
            }

            fn sort_forward(&mut self, start: u32) {
                let mut slot = start;
                let index = self.heap[slot as usize];
                let priority = self.nodes[index as usize].priority;
                let count = self.heap.len();

                loop {
                    let left = 1 + (slot << 1);
                    let right = left + 1;
                    if left as usize >= count {
                        break;
                    }

                    let left_index = self.heap[left as usize];
                    let left_priority = self.nodes[left_index as usize].priority;
                    let right_priority: f32 = if right as usize >= count {
                        f32::INFINITY
                    } else {
                        self.nodes[self.heap[right as usize] as usize].priority
                    };

                    let chosen = if left_priority < right_priority {
                        left
                    } else {
                        right
                    };
                    let chosen_priority = left_priority.min(right_priority);
                    if chosen_priority >= priority {
                        break;
                    }

                    let chosen_index = self.heap[chosen as usize];
                    self.heap[slot as usize] = chosen_index;
                    self.nodes[chosen_index as usize].heap_index = Some(slot);
                    slot = chosen;
                }

                self.heap[slot as usize] = index;
                self.nodes[index as usize].heap_index = Some(slot);
            }

            fn clearance(&self, base: BlockPos, size: Size) -> Clearance {
                let mut x = base.x;
                while x < base.x + size.x {
                    let mut y = base.y;
                    while y < base.y + size.y {
                        let mut z = base.z;
                        while z < base.z + size.z {
                            let id = self.world_map.get_block(BlockPos::new(x, y, z));
                            if id == Block::Air {
                                z += 1;
                                continue;
                            }
                            let material = id.material();
                            if material.is_solid() {
                                return Clearance::Blocked;
                            }
                            if material == Material::Water {
                                return Clearance::Water;
                            }
                            if material == Material::Lava {
                                return Clearance::Lava;
                            }
                            z += 1;
                        }
                        y += 1;
                    }
                    x += 1;
                }
                Clearance::Open
            }

            fn safe_point(&mut self, base: BlockPos, size: Size, step_up: i32) -> Option<u32> {
                let mut y = base.y;
                let mut found: Option<u32> = None;

                if self.clearance(base, size) == Clearance::Open {
                    found = Some(self.open_point(base));
                }

                if found.is_none()
                    && step_up > 0
                    && self.clearance(base.offset(0, step_up, 0), size) == Clearance::Open
                {
                    y += step_up;
                    found = Some(self.open_point(BlockPos::new(base.x, y, base.z)));
                }

                if found.is_none() {
                    return None;
                }

                let mut dropped: i32 = 0;
                let mut below = Clearance::Blocked;
                while y > 0 {
                    below = self.clearance(BlockPos::new(base.x, y - 1, base.z), size);
                    if below != Clearance::Open {
                        break;
                    }

                    dropped += 1;
                    if dropped >= 4 {
                        return None;
                    }

                    y -= 1;
                    if y > 0 {
                        found = Some(self.open_point(BlockPos::new(base.x, y, base.z)));
                    }
                }

                if below == Clearance::Lava {
                    return None;
                }
                found
            }

            fn find_options(
                &mut self,
                from: u32,
                size: Size,
                target: BlockPos,
                max_distance: f32,
                out: &mut [u32; 4],
            ) -> usize {
                let origin = self.nodes[from as usize].point;
                let step_up: i32 =
                    if self.clearance(origin.offset(0, 1, 0), size) == Clearance::Open {
                        1
                    } else {
                        0
                    };

                let candidates = [
                    origin.offset(0, 0, 1),
                    origin.offset(-1, 0, 0),
                    origin.offset(1, 0, 0),
                    origin.offset(0, 0, -1),
                ];

                let mut count: usize = 0;
                for candidate in candidates {
                    let Some(index) = self.safe_point(candidate, size, step_up) else {
                        continue;
                    };
                    let node = &self.nodes[index as usize];
                    if node.closed {
                        continue;
                    }
                    if node.point.distance_to(target) >= max_distance {
                        continue;
                    }
                    out[count] = index;
                    count += 1;
                }
                count
            }

            fn build_path(&mut self, end: u32) -> Vec<BlockPos> {
                let mut length: usize = 1;
                let mut walk = end;
                while let Some(previous) = self.nodes[walk as usize].previous {
                    length += 1;
                    walk = previous;
                }

                let mut points = vec![BlockPos::new(0, 0, 0); length];
                let mut slot = length;
                walk = end;
                loop {
                    slot -= 1;
                    points[slot] = self.nodes[walk as usize].point;
                    match self.nodes[walk as usize].previous {
                        Some(previous) => walk = previous,
                        None => break,
                    }
                }
                points
            }

            fn search(
                &mut self,
                start: u32,
                target: u32,
                size: Size,
                max_distance: f32,
            ) -> Option<Vec<BlockPos>> {
                let target_point = self.nodes[target as usize].point;

                self.nodes[start as usize].total_distance = 0.0;
                self.nodes[start as usize].distance_to_next =
                    self.nodes[start as usize].point.distance_to(target_point);
                self.nodes[start as usize].priority = self.nodes[start as usize].distance_to_next;
                self.add_to_heap(start);

                let mut closest = start;
                let mut options: [u32; 4] = [0; 4];

                while !self.heap.is_empty() {
                    let current = self.dequeue();
                    let current_point = self.nodes[current as usize].point;
                    if current_point == target_point {
                        return Some(self.build_path(target));
                    }

                    if current_point.distance_to(target_point)
                        < self.nodes[closest as usize].point.distance_to(target_point)
                    {
                        closest = current;
                    }

                    self.nodes[current as usize].closed = true;
                    let count =
                        self.find_options(current, size, target_point, max_distance, &mut options);

                    for option in options[..count].iter().copied() {
                        let total = self.nodes[current as usize].total_distance
                            + current_point.distance_to(self.nodes[option as usize].point);
                        let assigned = self.nodes[option as usize].heap_index.is_some();
                        if assigned && total >= self.nodes[option as usize].total_distance {
                            continue;
                        }

                        self.nodes[option as usize].previous = Some(current);
                        self.nodes[option as usize].total_distance = total;
                        self.nodes[option as usize].distance_to_next =
                            self.nodes[option as usize].point.distance_to(target_point);

                        if assigned {
                            let priority = total + self.nodes[option as usize].distance_to_next;
                            self.change_priority(option, priority);
                        } else {
                            self.nodes[option as usize].priority =
                                total + self.nodes[option as usize].distance_to_next;
                            self.add_to_heap(option);
                        }
                    }
                }

                if closest == start {
                    return None;
                }
                Some(self.build_path(closest))
            }
        }

        pub fn to_position(
            world_map: &World,
            mob: Mob,
            target_x: f64,
            target_y: f64,
            target_z: f64,
            max_distance: f32,
        ) -> Option<Path> {
            let mut finder = Finder::new(world_map);

            let start = finder.open_point(BlockPos::new(
                util::floor_double(mob.min_x),
                util::floor_double(mob.min_y),
                util::floor_double(mob.min_z),
            ));
            let target = finder.open_point(BlockPos::new(
                util::floor_double(target_x - (mob.width / 2.0) as f64),
                util::floor_double(target_y),
                util::floor_double(target_z - (mob.width / 2.0) as f64),
            ));

            let points = finder.search(start, target, mob.size(), max_distance)?;
            Some(Path::new(points))
        }

        pub fn to_block(
            world_map: &World,
            mob: Mob,
            pos: BlockPos,
            max_distance: f32,
        ) -> Option<Path> {
            to_position(
                world_map,
                mob,
                (pos.x as f32 + 0.5) as f64,
                (pos.y as f32 + 0.5) as f64,
                (pos.z as f32 + 0.5) as f64,
                max_distance,
            )
        }
    }

    // -- testing.zig -------------------------------------------------------

    pub mod testing {
        use super::{Block, World};

        pub fn flat_world(floor_height: u32) -> World {
            let mut w = World::new();
            let chunk = w.create_chunk(0, 0);
            for x in 0..super::CHUNK_WIDTH as u32 {
                for z in 0..super::CHUNK_WIDTH as u32 {
                    let mut y: u32 = 0;
                    while y < floor_height {
                        chunk.set_block(x, y, z, Block::Stone);
                        y += 1;
                    }
                }
            }
            w
        }
    }

    // -- entity_nbt.zig ----------------------------------------------------

    pub mod entity_nbt {
        use rosebed_core::math::Vec3;

        /// PORT-STUB: only the fields Animal's `toRecord`/`restore` touch.
        #[derive(Clone, Copy)]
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

        impl Default for Living {
            fn default() -> Living {
                Living {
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
                }
            }
        }
    }

    // -- item.zig ----------------------------------------------------------

    /// PORT-STUB: `world.Item` is `item.Item`, a large `u16` enum. Animal only
    /// stores it in `PlayerView.held` and never reads it.
    #[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
    pub struct Item(pub u16);
}

// ---------------------------------------------------------------------------
// PORT-STUB: `physics` (`src/game/physics.zig`).
//
// The collision, stepping, liquid and entity-touch helpers Animal reaches
// through `Entity.move` are mirrored for the block subset the world shim
// models (full cubes plus non-colliding air/water/lava/fire/web).
// ---------------------------------------------------------------------------
pub mod physics {
    use rosebed_core::math::util;
    use rosebed_core::math::{Aabb, Vec3};

    use super::world::{self, Block, BlockPos, CHUNK_HEIGHT};

    const MAX_COLLIDING_BOXES: usize = 64;

    fn offset_box(min: [f32; 3], max: [f32; 3], pos: BlockPos) -> Aabb {
        let fx = pos.x as f64;
        let fy = pos.y as f64;
        let fz = pos.z as f64;
        Aabb::new(
            fx + min[0] as f64,
            fy + min[1] as f64,
            fz + min[2] as f64,
            fx + max[0] as f64,
            fy + max[1] as f64,
            fz + max[2] as f64,
        )
    }

    fn block_boxes(
        world_map: &world::World,
        id: Block,
        pos: BlockPos,
        out: &mut [Aabb; 2],
    ) -> usize {
        // PORT-STUB: only full-cube collision is modelled. The original
        // special-cases cactus, soul sand, fences, farmland, doors, trapdoors,
        // ladders, stairs, pistons and partial shapes; none of those are
        // reachable from Animal's own code or tests.
        let _ = (world_map, id);
        out[0] = offset_box([0.0, 0.0, 0.0], [1.0, 1.0, 1.0], pos);
        1
    }

    fn colliding_boxes(
        world_map: &world::World,
        query: Aabb,
        out: &mut [Aabb; MAX_COLLIDING_BOXES],
    ) -> usize {
        let min_x = util::floor_double(query.min_x);
        let max_x = util::floor_double(query.max_x);
        let min_y = (util::floor_double(query.min_y) - 1)
            .max(0)
            .min(CHUNK_HEIGHT as i32 - 1);
        let max_y = util::floor_double(query.max_y)
            .max(0)
            .min(CHUNK_HEIGHT as i32 - 1);
        let min_z = util::floor_double(query.min_z);
        let max_z = util::floor_double(query.max_z);

        let mut count: usize = 0;
        let mut x = min_x;
        while x <= max_x {
            let mut y = min_y;
            while y <= max_y {
                let mut z = min_z;
                while z <= max_z {
                    let id = world_map.get_block(BlockPos::new(x, y, z));
                    if !id.has_collision() {
                        z += 1;
                        continue;
                    }
                    let mut boxes = [Aabb::new(0.0, 0.0, 0.0, 0.0, 0.0, 0.0); 2];
                    let emitted = block_boxes(world_map, id, BlockPos::new(x, y, z), &mut boxes);
                    for b in boxes[..emitted].iter() {
                        if count == MAX_COLLIDING_BOXES {
                            break;
                        }
                        out[count] = *b;
                        count += 1;
                    }
                    z += 1;
                }
                y += 1;
            }
            x += 1;
        }
        count
    }

    const LEDGE_STEP: f64 = 0.05;

    fn shave_toward_ledge(
        world_map: &world::World,
        aabb: Aabb,
        axis_dx: f64,
        axis_dz: f64,
        amount_in: f64,
    ) -> f64 {
        let mut box_buf = [Aabb::new(0.0, 0.0, 0.0, 0.0, 0.0, 0.0); MAX_COLLIDING_BOXES];
        let mut amount = amount_in;
        while amount != 0.0 {
            let probe = aabb.offset(axis_dx * amount, -1.0, axis_dz * amount);
            if colliding_boxes(world_map, probe, &mut box_buf) != 0 {
                break;
            }
            if amount < LEDGE_STEP && amount >= -LEDGE_STEP {
                amount = 0.0;
            } else if amount > 0.0 {
                amount -= LEDGE_STEP;
            } else {
                amount += LEDGE_STEP;
            }
        }
        amount
    }

    pub fn clamp_to_ledge(world_map: &world::World, aabb: Aabb, dx: f64, dz: f64) -> [f64; 2] {
        [
            shave_toward_ledge(world_map, aabb, 1.0, 0.0, dx),
            shave_toward_ledge(world_map, aabb, 0.0, 1.0, dz),
        ]
    }

    pub struct MoveResult {
        pub aabb: Aabb,
        pub dx: f64,
        pub dy: f64,
        pub dz: f64,
    }

    pub fn move_entity(
        world_map: &world::World,
        aabb: Aabb,
        dx: f64,
        dy: f64,
        dz: f64,
    ) -> MoveResult {
        move_entity_among(world_map, aabb, dx, dy, dz, &[])
    }

    pub fn move_entity_among(
        world_map: &world::World,
        aabb: Aabb,
        dx: f64,
        dy: f64,
        dz: f64,
        obstacles: &[Aabb],
    ) -> MoveResult {
        let mut box_buf = [Aabb::new(0.0, 0.0, 0.0, 0.0, 0.0, 0.0); MAX_COLLIDING_BOXES];
        let broad = aabb.add_coord(dx, dy, dz);
        let count = colliding_boxes(world_map, broad, &mut box_buf);
        let boxes = &box_buf[..count];

        let mut result = aabb;

        let mut moved_y = dy;
        for b in boxes {
            moved_y = b.calculate_y_offset(result, moved_y);
        }
        for b in obstacles {
            if b.intersects(broad) {
                moved_y = b.calculate_y_offset(result, moved_y);
            }
        }
        result = result.offset(0.0, moved_y, 0.0);

        let mut moved_x = dx;
        for b in boxes {
            moved_x = b.calculate_x_offset(result, moved_x);
        }
        for b in obstacles {
            if b.intersects(broad) {
                moved_x = b.calculate_x_offset(result, moved_x);
            }
        }
        result = result.offset(moved_x, 0.0, 0.0);

        let mut moved_z = dz;
        for b in boxes {
            moved_z = b.calculate_z_offset(result, moved_z);
        }
        for b in obstacles {
            if b.intersects(broad) {
                moved_z = b.calculate_z_offset(result, moved_z);
            }
        }
        result = result.offset(0.0, 0.0, moved_z);

        MoveResult {
            aabb: result,
            dx: moved_x,
            dy: moved_y,
            dz: moved_z,
        }
    }

    pub struct StepResult {
        pub aabb: Aabb,
        pub dx: f64,
        pub dy: f64,
        pub dz: f64,
        pub y_size: f64,
    }

    const STEP_LOCK: f64 = 0.05;

    #[allow(clippy::too_many_arguments)]
    pub fn move_entity_stepping(
        world_map: &world::World,
        aabb: Aabb,
        dx: f64,
        dy: f64,
        dz: f64,
        step_height: f64,
        on_ground: bool,
        sneaking: bool,
        y_size: f64,
        obstacles: &[Aabb],
    ) -> StepResult {
        let plain = move_entity_among(world_map, aabb, dx, dy, dz, obstacles);
        let flat = StepResult {
            aabb: plain.aabb,
            dx: plain.dx,
            dy: plain.dy,
            dz: plain.dz,
            y_size,
        };

        let landed = on_ground || (dy != plain.dy && dy < 0.0);
        let unlocked = sneaking || y_size < STEP_LOCK;
        let obstructed = dx != plain.dx || dz != plain.dz;
        if step_height <= 0.0 || !landed || !unlocked || !obstructed {
            return flat;
        }

        let raised = move_entity_among(world_map, aabb, dx, step_height, dz, obstacles);
        let settled = move_entity_among(world_map, raised.aabb, 0.0, -step_height, 0.0, obstacles);

        if plain.dx * plain.dx + plain.dz * plain.dz
            >= raised.dx * raised.dx + raised.dz * raised.dz
        {
            return flat;
        }

        let mut stepped_y_size = y_size;
        let overhang = settled.aabb.min_y - settled.aabb.min_y.trunc();
        if overhang > 0.0 {
            stepped_y_size += overhang + 0.01;
        }

        StepResult {
            aabb: settled.aabb,
            dx: raised.dx,
            dy: settled.dy,
            dz: raised.dz,
            y_size: stepped_y_size,
        }
    }

    const FLOW_ACCELERATION: f64 = 0.014;

    pub fn ground_friction(
        world_map: &world::World,
        bbox: Aabb,
        x: f64,
        z: f64,
        air_friction: f32,
    ) -> f32 {
        let below = world_map.get_block(BlockPos::new(
            util::floor_double(x),
            util::floor_double(bbox.min_y) - 1,
            util::floor_double(z),
        ));
        let slipperiness = if below == Block::Air {
            world::DEFAULT_SLIPPERINESS
        } else {
            below.slipperiness()
        };
        slipperiness * air_friction
    }

    pub fn walk_acceleration(friction: f32) -> f32 {
        0.1 * (0.16277136 / (friction * friction * friction))
    }

    pub fn fluid_surface(world_map: &world::World, pos: BlockPos) -> f64 {
        let air = world::fluid::percent_air(world_map.get_block_metadata(pos));
        (pos.y + 1) as f64 - air as f64
    }

    pub fn handle_water_movement(world_map: &world::World, bbox: Aabb) -> Option<Vec3> {
        let query = bbox.contract(0.001, 0.001, 0.001);
        let min_x = util::floor_double(query.min_x);
        let max_x = util::floor_double(query.max_x + 1.0);
        let min_y = util::floor_double(query.min_y);
        let max_y = util::floor_double(query.max_y + 1.0);
        let min_z = util::floor_double(query.min_z);
        let max_z = util::floor_double(query.max_z + 1.0);

        if !world_map.chunks_exist(min_x, min_y, min_z, max_x, max_y, max_z) {
            return None;
        }

        let mut touching = false;
        let mut flow = Vec3::ZERO;

        let mut x = min_x;
        while x < max_x {
            let mut y = min_y;
            while y < max_y {
                let mut z = min_z;
                while z < max_z {
                    let pos = BlockPos::new(x, y, z);
                    if world_map.get_block(pos).material() != world::Material::Water {
                        z += 1;
                        continue;
                    }
                    if (max_y as f64) < fluid_surface(world_map, pos) {
                        z += 1;
                        continue;
                    }
                    touching = true;
                    flow = flow.add(world::fluid::flow_vector(world_map, pos));
                    z += 1;
                }
                y += 1;
            }
            x += 1;
        }

        if !touching {
            return None;
        }
        if flow.length() <= 0.0 {
            return Some(Vec3::ZERO);
        }
        Some(flow.normalize().scale(FLOW_ACCELERATION))
    }

    pub const COLLIDED_INSET: f64 = 0.001;

    pub struct TouchedCells {
        pub min: [i32; 3],
        pub max: [i32; 3],
        cursor: [i32; 3],
        exhausted: bool,
    }

    impl TouchedCells {
        pub fn next(&mut self) -> Option<[i32; 3]> {
            if self.exhausted {
                return None;
            }
            let cell = self.cursor;
            self.cursor[2] += 1;
            if self.cursor[2] > self.max[2] {
                self.cursor[2] = self.min[2];
                self.cursor[1] += 1;
                if self.cursor[1] > self.max[1] {
                    self.cursor[1] = self.min[1];
                    self.cursor[0] += 1;
                    if self.cursor[0] > self.max[0] {
                        self.exhausted = true;
                    }
                }
            }
            Some(cell)
        }
    }

    pub fn touched_cells(bbox: Aabb) -> TouchedCells {
        let min: [i32; 3] = [
            util::floor_double(bbox.min_x + COLLIDED_INSET),
            util::floor_double(bbox.min_y + COLLIDED_INSET),
            util::floor_double(bbox.min_z + COLLIDED_INSET),
        ];
        let max: [i32; 3] = [
            util::floor_double(bbox.max_x - COLLIDED_INSET),
            util::floor_double(bbox.max_y - COLLIDED_INSET),
            util::floor_double(bbox.max_z - COLLIDED_INSET),
        ];
        TouchedCells {
            min,
            max,
            cursor: min,
            exhausted: min[0] > max[0] || min[1] > max[1] || min[2] > max[2],
        }
    }

    pub fn count_touched_blocks(world_map: &world::World, bbox: Aabb, id: Block) -> u32 {
        let mut cells = touched_cells(bbox);
        if !world_map.chunks_exist(
            cells.min[0],
            cells.min[1],
            cells.min[2],
            cells.max[0],
            cells.max[1],
            cells.max[2],
        ) {
            return 0;
        }

        let mut count: u32 = 0;
        while let Some(cell) = cells.next() {
            if world_map.get_block(BlockPos::new(cell[0], cell[1], cell[2])) == id {
                count += 1;
            }
        }
        count
    }

    pub fn touches_block(world_map: &world::World, bbox: Aabb, id: Block) -> bool {
        count_touched_blocks(world_map, bbox, id) > 0
    }

    pub fn is_bounding_box_burning(world_map: &world::World, bbox: Aabb) -> bool {
        let mut cells = touched_cells(bbox);
        if !world_map.chunks_exist(
            cells.min[0],
            cells.min[1],
            cells.min[2],
            cells.max[0],
            cells.max[1],
            cells.max[2],
        ) {
            return false;
        }

        while let Some(cell) = cells.next() {
            match world_map.get_block(BlockPos::new(cell[0], cell[1], cell[2])) {
                Block::Fire | Block::FlowingLava | Block::StationaryLava => return true,
                _ => {}
            }
        }
        false
    }

    pub fn is_box_obstructed(world_map: &world::World, bbox: Aabb) -> bool {
        let mut box_buf = [Aabb::new(0.0, 0.0, 0.0, 0.0, 0.0, 0.0); MAX_COLLIDING_BOXES];
        let count = colliding_boxes(world_map, bbox, &mut box_buf);
        for candidate in &box_buf[..count] {
            if candidate.intersects(bbox) {
                return true;
            }
        }
        false
    }

    pub fn is_any_liquid(world_map: &world::World, bbox: Aabb) -> bool {
        let mut min_x = util::floor_double(bbox.min_x);
        let mut min_y = util::floor_double(bbox.min_y);
        let mut min_z = util::floor_double(bbox.min_z);
        let max_x = util::floor_double(bbox.max_x + 1.0);
        let max_y = util::floor_double(bbox.max_y + 1.0);
        let max_z = util::floor_double(bbox.max_z + 1.0);

        if bbox.min_x < 0.0 {
            min_x -= 1;
        }
        if bbox.min_y < 0.0 {
            min_y -= 1;
        }
        if bbox.min_z < 0.0 {
            min_z -= 1;
        }

        let mut x = min_x;
        while x < max_x {
            let mut y = min_y;
            while y < max_y {
                let mut z = min_z;
                while z < max_z {
                    if world_map.get_block(BlockPos::new(x, y, z)).is_liquid() {
                        return true;
                    }
                    z += 1;
                }
                y += 1;
            }
            x += 1;
        }
        false
    }

    pub fn is_in_lava(world_map: &world::World, bbox: Aabb) -> bool {
        let query = bbox.expand(-0.1, -0.4, -0.1);
        let min_x = util::floor_double(query.min_x);
        let min_y = util::floor_double(query.min_y);
        let min_z = util::floor_double(query.min_z);
        let max_x = util::floor_double(query.max_x + 1.0);
        let max_y = util::floor_double(query.max_y + 1.0);
        let max_z = util::floor_double(query.max_z + 1.0);

        let mut x = min_x;
        while x < max_x {
            let mut y = min_y;
            while y < max_y {
                let mut z = min_z;
                while z < max_z {
                    if world_map.get_block(BlockPos::new(x, y, z)).material()
                        == world::Material::Lava
                    {
                        return true;
                    }
                    z += 1;
                }
                y += 1;
            }
            x += 1;
        }
        false
    }

    pub fn is_offset_position_in_liquid(
        world_map: &world::World,
        bbox: Aabb,
        dx: f64,
        dy: f64,
        dz: f64,
    ) -> bool {
        let mut box_buf = [Aabb::new(0.0, 0.0, 0.0, 0.0, 0.0, 0.0); MAX_COLLIDING_BOXES];
        let offset = bbox.offset(dx, dy, dz);
        let count = colliding_boxes(world_map, offset, &mut box_buf);
        for candidate in &box_buf[..count] {
            if candidate.intersects(offset) {
                return false;
            }
        }
        !is_any_liquid(world_map, offset)
    }

    pub fn is_inside_water(world_map: &world::World, eye_x: f64, eye_y: f64, eye_z: f64) -> bool {
        is_inside_material(world_map, world::Material::Water, eye_x, eye_y, eye_z)
    }

    pub fn is_inside_material(
        world_map: &world::World,
        material: world::Material,
        eye_x: f64,
        eye_y: f64,
        eye_z: f64,
    ) -> bool {
        let x = util::floor_double(eye_x);
        let y = util::floor_double(eye_y);
        let z = util::floor_double(eye_z);
        if world_map.get_block(BlockPos::new(x, y, z)).material() != material {
            return false;
        }

        let air = world::fluid::percent_air(world_map.get_block_metadata(BlockPos::new(x, y, z)))
            - 1.0 / 9.0;
        let surface: f32 = (y + 1) as f32 - air;
        eye_y < surface as f64
    }
}

// ---------------------------------------------------------------------------
// PORT-STUB: `Entity` (`src/game/Entity.zig`).
//
// The base entity fields and the movement/liquid helpers Animal calls are
// mirrored; the renderer-facing and remote-protocol pieces Animal never
// touches are left out (the generic helpers that need yaw/pitch live on
// Animal itself).
// ---------------------------------------------------------------------------
pub mod entity {
    use rosebed_core::math::{Aabb, Vec3};

    use super::physics;
    use super::world::{self, Block, BlockPos};

    pub type Id = u32;
    pub const NO_ID: Id = 0;

    #[derive(Clone, Copy, Debug)]
    pub struct Remote {
        pub server_x: i32,
        pub server_y: i32,
        pub server_z: i32,
        pub position: Vec3,
        pub yaw: f64,
        pub pitch: f64,
        pub increments: i32,
    }

    impl Default for Remote {
        fn default() -> Remote {
            Remote {
                server_x: 0,
                server_y: 0,
                server_z: 0,
                position: Vec3::ZERO,
                yaw: 0.0,
                pitch: 0.0,
                increments: 0,
            }
        }
    }

    impl Remote {
        pub const SCALE: f64 = 32.0;
        pub const INCREMENTS_PER_UPDATE: i32 = 3;

        pub fn decode(value: i32) -> f64 {
            value as f64 / Self::SCALE
        }

        pub fn at(x: i32, y: i32, z: i32) -> Remote {
            Remote {
                server_x: x,
                server_y: y,
                server_z: z,
                position: Vec3::new(Self::decode(x), Self::decode(y), Self::decode(z)),
                ..Remote::default()
            }
        }
    }

    #[derive(Clone, Copy, Debug)]
    pub struct Entity {
        pub id: Id,
        pub position: Vec3,
        pub prev_position: Vec3,
        pub motion: Vec3,
        pub on_ground: bool,
        pub blocked_horizontally: bool,
        pub in_water: bool,
        pub in_web: bool,
        pub sneaking: bool,
        pub triggers_walking: bool,
        pub distance_walked: f32,
        pub prev_distance_walked: f32,
        pub next_step_distance: i32,
        pub stepped_on: Option<[i32; 3]>,
        pub width: f64,
        pub height: f64,
        pub step_height: f64,
        pub y_size: f64,
        pub remote: Option<Remote>,
    }

    pub fn init(position: Vec3, width: f64, height: f64) -> Entity {
        Entity {
            id: NO_ID,
            position,
            prev_position: position,
            motion: Vec3::ZERO,
            on_ground: false,
            blocked_horizontally: false,
            in_water: false,
            in_web: false,
            sneaking: false,
            triggers_walking: true,
            distance_walked: 0.0,
            prev_distance_walked: 0.0,
            next_step_distance: 1,
            stepped_on: None,
            width,
            height,
            step_height: 0.0,
            y_size: 0.0,
            remote: None,
        }
    }

    impl Entity {
        pub fn bounding_box(&self) -> Aabb {
            let half = self.width / 2.0;
            Aabb::new(
                self.position.x - half,
                self.position.y,
                self.position.z - half,
                self.position.x + half,
                self.position.y + self.height,
                self.position.z + half,
            )
        }

        pub fn begin_tick(&mut self) {
            self.prev_position = self.position;
        }

        pub fn update_water_state(&mut self, world_map: &world::World) {
            let push = match physics::handle_water_movement(
                world_map,
                self.bounding_box().expand(0.0, -0.4, 0.0),
            ) {
                Some(push) => push,
                None => {
                    self.in_water = false;
                    return;
                }
            };
            self.motion = self.motion.add(push);
            self.in_water = true;
        }

        pub fn is_on_ladder(&self, world_map: &world::World) -> bool {
            let x = rosebed_core::math::util::floor_double(self.position.x);
            let y = rosebed_core::math::util::floor_double(self.bounding_box().min_y);
            let z = rosebed_core::math::util::floor_double(self.position.z);
            world_map.get_block(BlockPos::new(x, y, z)) == Block::Ladder
        }

        pub fn is_offset_position_in_liquid(
            &self,
            world_map: &world::World,
            dx: f64,
            dy: f64,
            dz: f64,
        ) -> bool {
            physics::is_offset_position_in_liquid(world_map, self.bounding_box(), dx, dy, dz)
        }

        /// `Entity.move` in the original. Renamed because `move` is a Rust
        /// keyword.
        pub fn move_entity(&mut self, world_map: &world::World) -> Moved {
            self.move_among(world_map, &[])
        }

        pub fn move_among(&mut self, world_map: &world::World, obstacles: &[Aabb]) -> Moved {
            let before_x = self.position.x;
            let before_z = self.position.z;
            let mut dx = self.motion.x;
            let mut dy = self.motion.y;
            let mut dz = self.motion.z;
            if self.in_web {
                self.in_web = false;
                dx *= world::WEB_DRAG;
                dy *= world::WEB_VERTICAL_DRAG;
                dz *= world::WEB_DRAG;
                self.motion = Vec3::ZERO;
            }

            let sneak_stepping = self.sneaking && self.on_ground;
            if sneak_stepping {
                let clamped = physics::clamp_to_ledge(world_map, self.bounding_box(), dx, dz);
                dx = clamped[0];
                dz = clamped[1];
            }

            self.y_size *= 0.4;
            let result = physics::move_entity_stepping(
                world_map,
                self.bounding_box(),
                dx,
                dy,
                dz,
                self.step_height,
                self.on_ground,
                sneak_stepping,
                self.y_size,
                obstacles,
            );
            self.y_size = result.y_size;

            self.position = Vec3::new(
                (result.aabb.min_x + result.aabb.max_x) / 2.0,
                result.aabb.min_y,
                (result.aabb.min_z + result.aabb.max_z) / 2.0,
            );

            let moved = Moved {
                dx: result.dx,
                dy: result.dy,
                dz: result.dz,
                blocked_x: dx != result.dx,
                blocked_y: dy != result.dy,
                blocked_z: dz != result.dz,
            };

            self.on_ground = moved.blocked_y && dy < 0.0;
            self.blocked_horizontally = moved.blocked_x || moved.blocked_z;
            if moved.blocked_x {
                self.motion.x = 0.0;
            }
            if moved.blocked_y {
                self.motion.y = 0.0;
            }
            if moved.blocked_z {
                self.motion.z = 0.0;
            }

            if self.triggers_walking && !sneak_stepping {
                self.track_walking(
                    world_map,
                    self.position.x - before_x,
                    self.position.z - before_z,
                );
            }

            if physics::touches_block(world_map, self.bounding_box(), Block::Web) {
                self.in_web = true;
            }

            let mut soul_sand =
                physics::count_touched_blocks(world_map, self.bounding_box(), Block::SoulSand);
            while soul_sand > 0 {
                self.motion.x *= world::SOUL_SAND_DRAG;
                self.motion.z *= world::SOUL_SAND_DRAG;
                soul_sand -= 1;
            }

            moved
        }

        fn track_walking(&mut self, world_map: &world::World, dx: f64, dz: f64) {
            self.distance_walked += ((dx * dx + dz * dz).sqrt() * 0.6) as f32;

            let x = rosebed_core::math::util::floor_double(self.position.x);
            let y = rosebed_core::math::util::floor_double(self.position.y - 0.2);
            let z = rosebed_core::math::util::floor_double(self.position.z);
            let under = if world_map.get_block(BlockPos::new(x, y - 1, z)) == Block::Fence {
                Block::Fence
            } else {
                world_map.get_block(BlockPos::new(x, y, z))
            };
            if self.distance_walked <= self.next_step_distance as f32 || under == Block::Air {
                return;
            }

            self.next_step_distance += 1;
            self.stepped_on = Some([x, y, z]);

            let covered = world_map.get_block(BlockPos::new(x, y + 1, z)) == Block::SnowLayer;
            if !covered && under.material().is_liquid() {
                return;
            }

            let step_sound = if covered {
                Block::SnowLayer.step_sound()
            } else {
                under.step_sound()
            };
            world_map.play_sound_effect(
                self.position,
                step_sound.walk(),
                step_sound.volume() * 0.15,
                step_sound.pitch(),
            );
        }
    }

    #[derive(Clone, Copy)]
    pub struct Moved {
        pub dx: f64,
        pub dy: f64,
        pub dz: f64,
        pub blocked_x: bool,
        pub blocked_y: bool,
        pub blocked_z: bool,
    }

    pub const CAUGHT_FIRE_TICKS: i32 = 300;

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub enum FireContact {
        None,
        Sizzled,
    }

    pub fn step_fire_contact(
        fire: &mut i32,
        resistance: i32,
        burning: bool,
        wet: bool,
    ) -> FireContact {
        if burning {
            if !wet {
                *fire += 1;
                if *fire == 0 {
                    *fire = CAUGHT_FIRE_TICKS;
                }
            }
        } else if *fire <= 0 {
            *fire = -resistance;
        }

        if wet && *fire > 0 {
            *fire = -resistance;
            return FireContact::Sizzled;
        }
        FireContact::None
    }

    pub fn wrap_degrees(value: f32) -> f32 {
        let mut wrapped = value;
        while wrapped < -180.0 {
            wrapped += 360.0;
        }
        while wrapped >= 180.0 {
            wrapped -= 360.0;
        }
        wrapped
    }

    const FALL_SOUND_PROBE_DEPTH: f64 = 0.2;
    const FALL_SOUND_VOLUME_SCALE: f32 = 0.5;
    const FALL_SOUND_PITCH_SCALE: f32 = 12.0 / 16.0;

    pub fn play_fall_sound(base: &Entity, world_map: &world::World) {
        let x = rosebed_core::math::util::floor_double(base.position.x);
        let y = rosebed_core::math::util::floor_double(base.position.y - FALL_SOUND_PROBE_DEPTH);
        let z = rosebed_core::math::util::floor_double(base.position.z);
        let landed_on = world_map.get_block(BlockPos::new(x, y, z));
        if landed_on == Block::Air {
            return;
        }

        let step_sound = landed_on.step_sound();
        world_map.play_sound_effect(
            base.position,
            step_sound.walk(),
            step_sound.volume() * FALL_SOUND_VOLUME_SCALE,
            step_sound.pitch() * FALL_SOUND_PITCH_SCALE,
        );
    }
}

// ---------------------------------------------------------------------------
// Animal.zig proper.
// ---------------------------------------------------------------------------

/// PORT-STUB: the generated `assets` table is absent from this checkout.
pub const DEFAULT_HURT_SOUND: assets::Sound = assets::sounds::random::HURT;

pub const LIVING_SOUND_ROLL: i32 = 1000;
pub const DEFAULT_SOUND_VOLUME: f32 = 1.0;
pub const DEFAULT_TALK_INTERVAL: i32 = 80;
pub const PASSIVE_TALK_INTERVAL: i32 = 120;
pub const DEFAULT_MAX_HEALTH: i32 = 10;
pub const DEFAULT_STEP_HEIGHT: f64 = 0.5;
pub const MAX_AIR: i32 = 300;
pub const EYE_HEIGHT_FRACTION: f64 = 0.85;
pub const HURT_RESISTANCE_TICKS: i32 = 20;
pub const DEATH_TICKS: i32 = 20;
pub const DEFAULT_MOVE_SPEED: f32 = 0.7;
pub const DEFAULT_LOOK_PITCH_SPEED: f32 = 40.0;
pub const DEFAULT_DEATH_MAX_ROTATION: f32 = 90.0;
pub const CHASE_PATH_RANGE: f32 = 16.0;

const WANDER_RADIUS: f32 = 10.0;
const GRAVITY: f64 = 0.08;
const VERTICAL_DRAG: f64 = 0.98;
const AIR_FRICTION: f32 = 0.91;
// Only the "walks the way it is facing" test uses this one directly.
#[cfg_attr(not(test), allow(dead_code))]
const GROUND_ACCELERATION: f32 = 0.1;
const AIR_ACCELERATION: f32 = 0.02;
const LIQUID_ACCELERATION: f32 = 0.02;
const WATER_DRAG: f64 = 0.8;
const LAVA_DRAG: f64 = 0.5;
const LIQUID_GRAVITY: f64 = 0.02;
const LIQUID_CLIMB_OUT: f64 = 0.3;
const LIQUID_PADDLE: f64 = 0.04;
const JUMP_VELOCITY: f64 = 0.42;

const LOOK_RANGE: f64 = 8.0;
const DESPAWN_DISTANCE_SQUARED: f64 = 16384.0;
const FORGET_DISTANCE_SQUARED: f64 = 1024.0;
const PERSISTENT_AGE: i32 = 600;

const DROWN_DAMAGE: i32 = 2;
const SUFFOCATION_DAMAGE: i32 = 1;
const BURN_DAMAGE: i32 = 1;
const LAVA_DAMAGE: i32 = 4;
const VOID_DAMAGE: i32 = 4;
const LAVA_FIRE_TICKS: i32 = 600;
const FIRE_RESISTANCE: i32 = 1;
const FIREPROOF_COOLING: i32 = 4;
const VOID_FLOOR: f64 = -64.0;
const EXTINGUISH_VOLUME: f32 = 0.7;
const EXTINGUISH_PITCH_BASE: f32 = 1.6;
const SAFE_FALL_DISTANCE: f32 = 3.0;
const KNOCKBACK_STRENGTH: f64 = 0.4;

pub type LivingSoundOf = fn(&mut Animal, &mut JavaRandom) -> Option<assets::Sound>;
pub type PathWeight = fn(&World, BlockPos) -> f32;
pub type ActionState = fn(&mut Animal, &World, Players, &mut JavaRandom);
pub type AfterMove = fn(&mut Animal, &World, &mut JavaRandom);
pub type OnDeath = fn(&mut Animal, &mut JavaRandom);

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Movement {
    #[default]
    Walking,
    Flying,
    Drifting,
}

pub struct Animal {
    pub base: entity::Entity,
    pub max_health: i32,
    pub movement: Movement,
    pub immune_to_fire: bool,
    pub breathes_underwater: bool,
    pub takes_fall_damage: bool,
    pub move_speed: f32,
    pub eye_fraction: f64,
    pub mounted_offset: f64,
    pub look_pitch_speed: f32,
    pub can_despawn: bool,
    pub climbs_walls: bool,
    pub death_max_rotation: f32,
    pub yaw: f32,
    pub prev_yaw: f32,
    pub pitch: f32,
    pub prev_pitch: f32,
    pub render_yaw: f32,
    pub prev_render_yaw: f32,
    pub limb_swing: f32,
    pub limb_swing_amount: f32,
    pub prev_limb_swing_amount: f32,
    pub health: i32,
    pub hurt_time: i32,
    pub hurt_resistance: i32,
    pub last_damage: i32,
    pub death_time: i32,
    pub attacked_at_yaw: f32,
    pub air: i32,
    pub fire: i32,
    pub fall_distance: f32,
    pub last_fall: f32,
    pub entity_age: i32,
    pub living_sound: Option<assets::Sound>,
    pub living_sound_of: Option<LivingSoundOf>,
    pub hurt_sound: Option<assets::Sound>,
    pub death_sound: Option<assets::Sound>,
    pub sound_volume: f32,
    pub talk_interval: i32,
    pub living_sound_time: i32,
    pub move_strafing: f32,
    pub move_forward: f32,
    pub random_yaw_velocity: f32,
    pub is_jumping: bool,
    pub in_lava: bool,
    pub drowned: bool,
    pub dead: bool,
    pub look_ticks_left: i32,
    pub watched_player: Option<entity::Id>,
    pub path: Option<world::pathfinder::Path>,
    pub killer: Option<Attacker>,
    pub riding: entity::Id,
    pub on_death: OnDeath,
    pub path_weight: PathWeight,
    pub action_state: ActionState,
    pub after_move: AfterMove,
}

#[derive(Clone, Copy)]
pub struct Spec {
    pub width: f64,
    pub height: f64,
    pub max_health: i32,
    pub step_height: f64,
    pub movement: Movement,
    pub immune_to_fire: bool,
    pub breathes_underwater: bool,
    pub takes_fall_damage: bool,
    pub move_speed: f32,
    pub eye_fraction: f64,
    pub living_sound: Option<assets::Sound>,
    pub living_sound_of: Option<LivingSoundOf>,
    pub hurt_sound: Option<assets::Sound>,
    pub death_sound: Option<assets::Sound>,
    pub sound_volume: f32,
    pub talk_interval: i32,
}

impl Default for Spec {
    fn default() -> Spec {
        Spec {
            width: 0.0,
            height: 0.0,
            max_health: DEFAULT_MAX_HEALTH,
            step_height: DEFAULT_STEP_HEIGHT,
            movement: Movement::Walking,
            immune_to_fire: false,
            breathes_underwater: false,
            takes_fall_damage: true,
            move_speed: DEFAULT_MOVE_SPEED,
            eye_fraction: EYE_HEIGHT_FRACTION,
            living_sound: None,
            living_sound_of: None,
            hurt_sound: Some(DEFAULT_HURT_SOUND),
            death_sound: Some(DEFAULT_HURT_SOUND),
            sound_volume: DEFAULT_SOUND_VOLUME,
            talk_interval: DEFAULT_TALK_INTERVAL,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PlayerView {
    pub id: entity::Id,
    pub position: Vec3,
    pub eye_height: f64,
    pub alive: bool,
    pub height: f64,
    pub held: Option<world::Item>,
    pub name: &'static str,
}

impl Default for PlayerView {
    fn default() -> PlayerView {
        PlayerView {
            id: entity::NO_ID,
            position: Vec3::ZERO,
            eye_height: 0.0,
            alive: false,
            height: 1.8,
            held: None,
            name: "",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Attacker {
    pub position: Vec3,
    pub player: entity::Id,
    pub mob: entity::Id,
    pub mob_type: Option<mob::Id>,
}

impl Default for Attacker {
    fn default() -> Attacker {
        Attacker {
            position: Vec3::ZERO,
            player: entity::NO_ID,
            mob: entity::NO_ID,
            mob_type: None,
        }
    }
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Players<'a> {
    pub views: &'a [PlayerView],
}

impl<'a> Players<'a> {
    pub fn of(views: &'a [PlayerView]) -> Players<'a> {
        Players { views }
    }

    pub fn one(view: &'a PlayerView) -> Players<'a> {
        Players {
            views: std::slice::from_ref(view),
        }
    }

    pub fn closest_to(self, position: Vec3, range: f64) -> Option<PlayerView> {
        let mut nearest: Option<PlayerView> = None;
        let mut nearest_distance: f64 = -1.0;
        for view in self.views {
            let dx = view.position.x - position.x;
            let dy = view.position.y - position.y;
            let dz = view.position.z - position.z;
            let distance = dx * dx + dy * dy + dz * dz;
            if (range < 0.0 || distance < range * range)
                && (nearest_distance == -1.0 || distance < nearest_distance)
            {
                nearest_distance = distance;
                nearest = Some(*view);
            }
        }
        nearest
    }

    pub fn by_id(self, id: entity::Id) -> Option<PlayerView> {
        for view in self.views {
            if view.id == id {
                return Some(*view);
            }
        }
        None
    }

    pub fn by_name(self, name: &str) -> Option<PlayerView> {
        if name.is_empty() {
            return None;
        }
        for view in self.views {
            if view.name == name {
                return Some(*view);
            }
        }
        None
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Chase {
    pub position: Vec3,
    pub eye_height: f64,
    pub ceased: bool,
}

fn leave_nothing(_: &mut Animal, _: &mut JavaRandom) {}

fn settle_nothing(_: &mut Animal, _: &World, _: &mut JavaRandom) {}

pub fn spawn(position: Vec3, spec: Spec) -> Animal {
    let mut base = entity::init(position, spec.width, spec.height);
    base.step_height = spec.step_height;
    Animal {
        base,
        max_health: spec.max_health,
        movement: spec.movement,
        immune_to_fire: spec.immune_to_fire,
        breathes_underwater: spec.breathes_underwater,
        takes_fall_damage: spec.takes_fall_damage,
        move_speed: spec.move_speed,
        eye_fraction: spec.eye_fraction,
        mounted_offset: 0.0,
        look_pitch_speed: DEFAULT_LOOK_PITCH_SPEED,
        can_despawn: true,
        climbs_walls: false,
        death_max_rotation: DEFAULT_DEATH_MAX_ROTATION,
        yaw: 0.0,
        prev_yaw: 0.0,
        pitch: 0.0,
        prev_pitch: 0.0,
        render_yaw: 0.0,
        prev_render_yaw: 0.0,
        limb_swing: 0.0,
        limb_swing_amount: 0.0,
        prev_limb_swing_amount: 0.0,
        health: spec.max_health,
        hurt_time: 0,
        hurt_resistance: 0,
        last_damage: 0,
        death_time: 0,
        attacked_at_yaw: 0.0,
        air: MAX_AIR,
        fire: 0,
        fall_distance: 0.0,
        last_fall: 0.0,
        entity_age: 0,
        living_sound: spec.living_sound,
        living_sound_of: spec.living_sound_of,
        hurt_sound: spec.hurt_sound,
        death_sound: spec.death_sound,
        sound_volume: spec.sound_volume,
        talk_interval: spec.talk_interval,
        living_sound_time: 0,
        move_strafing: 0.0,
        move_forward: 0.0,
        random_yaw_velocity: 0.0,
        is_jumping: false,
        in_lava: false,
        drowned: false,
        dead: false,
        look_ticks_left: 0,
        watched_player: None,
        path: None,
        killer: None,
        riding: entity::NO_ID,
        on_death: leave_nothing,
        path_weight: Animal::block_path_weight,
        action_state: update_action_state,
        after_move: settle_nothing,
    }
}

impl Animal {
    pub fn play_sound(&self, world_map: &World, sound: assets::Sound, rand: &mut JavaRandom) {
        world_map.play_sound_effect(
            self.base.position,
            sound,
            self.sound_volume,
            (rand.next_float() - rand.next_float()) * 0.2 + 1.0,
        );
    }

    pub fn play_damage_sound(
        &self,
        world_map: &World,
        sound: Option<assets::Sound>,
        rand: &mut JavaRandom,
    ) {
        let pitch = (rand.next_float() - rand.next_float()) * 0.2 + 1.0;
        let sound = match sound {
            Some(sound) => sound,
            None => return,
        };
        world_map.play_sound_effect(self.base.position, sound, self.sound_volume, pitch);
    }

    pub fn play_living_sound(&mut self, world_map: &World, rand: &mut JavaRandom) {
        let name = match self.living_sound_of {
            Some(pick) => pick(self, rand),
            None => self.living_sound,
        };
        let name = match name {
            Some(name) => name,
            None => return,
        };
        self.play_sound(world_map, name, rand);
    }

    pub fn deinit(&mut self) {
        self.clear_path();
    }

    pub fn place_at(&mut self, position: Vec3) {
        self.base.position = position;
        self.base.prev_position = position;
    }

    pub fn face_yaw(&mut self, yaw: f32) {
        self.yaw = yaw;
        self.prev_yaw = yaw;
        self.render_yaw = yaw;
        self.prev_render_yaw = yaw;
    }

    pub fn is_on_ladder(&self, world_map: &World) -> bool {
        if self.climbs_walls {
            return self.base.blocked_horizontally;
        }
        self.base.is_on_ladder(world_map)
    }

    pub fn is_alive(&self) -> bool {
        !self.dead && self.health > 0
    }

    pub fn eye_height(&self) -> f64 {
        self.base.height * self.eye_fraction
    }

    pub fn clear_path(&mut self) {
        self.path = None;
    }

    pub fn set_path(&mut self, found: Option<world::pathfinder::Path>) {
        self.clear_path();
        self.path = found;
    }

    pub fn path_towards(&mut self, world_map: &World, target: Vec3, range: f32) {
        let found = world::pathfinder::to_position(
            world_map,
            self.path_mob(),
            target.x,
            target.y,
            target.z,
            range,
        );
        self.set_path(found);
    }

    pub fn path_mob(&self) -> world::pathfinder::Mob {
        let bbox = self.base.bounding_box();
        world::pathfinder::Mob {
            min_x: bbox.min_x,
            min_y: bbox.min_y,
            min_z: bbox.min_z,
            width: self.base.width as f32,
            height: self.base.height as f32,
        }
    }

    fn eye_position(&self) -> Vec3 {
        Vec3::new(
            self.base.position.x,
            self.base.position.y + self.eye_height(),
            self.base.position.z,
        )
    }

    pub fn distance_squared_to(&self, position: Vec3) -> f64 {
        self.base.position.distance_squared_to(position)
    }

    fn is_inside_opaque_block(&self, world_map: &World) -> bool {
        for corner in 0..8 {
            let index: i32 = corner;
            let dx = ((index % 2) as f64 - 0.5) * self.base.width * 0.9;
            let dy = (((index / 2) % 2) as f64 - 0.5) * 0.1;
            let dz = (((index / 4) % 2) as f64 - 0.5) * self.base.width * 0.9;
            let x = util::floor_double(self.base.position.x + dx);
            let y = util::floor_double(self.base.position.y + self.eye_height() + dy);
            let z = util::floor_double(self.base.position.z + dz);
            if world_map.get_block(BlockPos::new(x, y, z)).is_opaque_cube() {
                return true;
            }
        }
        false
    }

    pub fn block_path_weight(world_map: &World, pos: BlockPos) -> f32 {
        if world_map.get_block(pos.offset(0, -1, 0)) == Block::Grass {
            return 10.0;
        }
        world::light::brightness_at(world_map, pos, 0) - 0.5
    }

    pub fn can_spawn_here(&self, world_map: &World) -> bool {
        let bbox = self.base.bounding_box();
        let x = util::floor_double(self.base.position.x);
        let y = util::floor_double(bbox.min_y);
        let z = util::floor_double(self.base.position.z);

        if world_map.get_block(BlockPos::new(x, y - 1, z)) != Block::Grass {
            return false;
        }
        if world_map
            .get_sky_light(BlockPos::new(x, y, z))
            .max(world_map.get_block_light(BlockPos::new(x, y, z)))
            <= 8
        {
            return false;
        }
        if (self.path_weight)(world_map, BlockPos::new(x, y, z)) < 0.0 {
            return false;
        }

        !physics::is_box_obstructed(world_map, bbox) && !physics::is_any_liquid(world_map, bbox)
    }

    pub fn hurt(
        &mut self,
        world_map: &World,
        amount: i32,
        source: Option<Attacker>,
        rand: &mut JavaRandom,
    ) -> bool {
        if self.base.remote.is_some() {
            return false;
        }
        self.entity_age = 0;
        if self.health <= 0 {
            return false;
        }

        self.limb_swing_amount = 1.5;
        let mut reacts = true;

        if self.hurt_resistance > HURT_RESISTANCE_TICKS / 2 {
            if amount <= self.last_damage {
                return false;
            }
            self.health -= amount - self.last_damage;
            self.last_damage = amount;
            reacts = false;
        } else {
            self.last_damage = amount;
            self.hurt_resistance = HURT_RESISTANCE_TICKS;
            self.health -= amount;
            self.hurt_time = 10;
        }

        self.attacked_at_yaw = 0.0;
        if reacts {
            if let Some(from) = source {
                let mut dx = from.position.x - self.base.position.x;
                let mut dz = from.position.z - self.base.position.z;
                while dx * dx + dz * dz < 1.0e-4 {
                    dx = (rand.next_double() - rand.next_double()) * 0.01;
                    dz = (rand.next_double() - rand.next_double()) * 0.01;
                }
                self.attacked_at_yaw =
                    ((dz.atan2(dx) * 180.0 / std::f64::consts::PI) as f32) - self.yaw;
                self.knock_back(dx, dz);
            } else {
                self.attacked_at_yaw = ((rand.next_double() * 2.0) as i32 * 180) as f32;
            }
        }

        if self.health <= 0 {
            if reacts {
                self.play_damage_sound(world_map, self.death_sound, rand);
            }
            self.killer = source;
            let on_death = self.on_death;
            on_death(self, rand);
        } else if reacts {
            self.play_damage_sound(world_map, self.hurt_sound, rand);
        }
        true
    }

    fn knock_back(&mut self, dx: f64, dz: f64) {
        let distance = (dx * dx + dz * dz).sqrt();
        self.base.motion.x /= 2.0;
        self.base.motion.y /= 2.0;
        self.base.motion.z /= 2.0;
        self.base.motion.x -= dx / distance * KNOCKBACK_STRENGTH;
        self.base.motion.y += KNOCKBACK_STRENGTH;
        self.base.motion.z -= dz / distance * KNOCKBACK_STRENGTH;
        if self.base.motion.y > KNOCKBACK_STRENGTH {
            self.base.motion.y = KNOCKBACK_STRENGTH;
        }
    }

    fn fall(&mut self, world_map: &World, distance: f32, rand: &mut JavaRandom) {
        if !self.takes_fall_damage {
            return;
        }
        let damage: i32 = (distance - SAFE_FALL_DISTANCE).ceil() as i32;
        if damage <= 0 {
            return;
        }
        self.hurt(world_map, damage, None, rand);
        entity::play_fall_sound(&self.base, world_map);
    }

    fn update_fall_state(&mut self, world_map: &World, dy: f64, rand: &mut JavaRandom) {
        if self.base.on_ground {
            if self.fall_distance > 0.0 {
                self.last_fall = self.fall_distance;
                let distance = self.fall_distance;
                self.fall(world_map, distance, rand);
                self.fall_distance = 0.0;
            }
        } else if dy < 0.0 {
            self.fall_distance -= dy as f32;
        }
    }
}

fn turn_towards(current: f32, target: f32, limit: f32) -> f32 {
    current + entity::wrap_degrees(target - current).clamp(-limit, limit)
}

impl Animal {
    fn move_flying(&mut self, strafe: f32, forward: f32, acceleration: f32) {
        let mut scale = (strafe * strafe + forward * forward).sqrt();
        if scale < 0.01 {
            return;
        }
        if scale < 1.0 {
            scale = 1.0;
        }
        scale = acceleration / scale;

        let sideways = strafe * scale;
        let ahead = forward * scale;
        let sin = util::sin(self.yaw * std::f32::consts::PI / 180.0);
        let cos = util::cos(self.yaw * std::f32::consts::PI / 180.0);

        self.base.motion.x += (sideways * cos - ahead * sin) as f64;
        self.base.motion.z += (ahead * cos + sideways * sin) as f64;
    }

    fn fly_with_heading(
        &mut self,
        world_map: &World,
        strafe: f32,
        forward: f32,
        rand: &mut JavaRandom,
    ) {
        let friction: f32 = if self.base.on_ground {
            physics::ground_friction(
                world_map,
                self.base.bounding_box(),
                self.base.position.x,
                self.base.position.z,
                AIR_FRICTION,
            )
        } else {
            AIR_FRICTION
        };
        let drag: f64 = if self.base.in_water {
            WATER_DRAG
        } else if self.in_lava {
            LAVA_DRAG
        } else {
            friction as f64
        };

        let swimming = self.base.in_water || self.in_lava;
        let acceleration: f32 = if !swimming && self.base.on_ground {
            physics::walk_acceleration(friction)
        } else {
            AIR_ACCELERATION
        };

        self.move_flying(strafe, forward, acceleration);
        let moved = self.base.move_entity(world_map);
        self.update_fall_state(world_map, moved.dy, rand);

        self.base.motion.x *= drag;
        self.base.motion.y *= drag;
        self.base.motion.z *= drag;
    }

    fn drift_with_heading(&mut self, world_map: &World, rand: &mut JavaRandom) {
        let moved = self.base.move_entity(world_map);
        self.update_fall_state(world_map, moved.dy, rand);
    }

    fn move_with_heading(
        &mut self,
        world_map: &World,
        strafe: f32,
        forward: f32,
        rand: &mut JavaRandom,
    ) {
        if self.movement == Movement::Drifting {
            self.drift_with_heading(world_map, rand);
            return;
        }

        let was_on_ground = self.base.on_ground;
        let before_y = self.base.position.y;

        if self.movement == Movement::Flying {
            self.fly_with_heading(world_map, strafe, forward, rand);
        } else if self.base.in_water || self.in_lava {
            let drag: f64 = if self.base.in_water {
                WATER_DRAG
            } else {
                LAVA_DRAG
            };
            self.move_flying(strafe, forward, LIQUID_ACCELERATION);
            let moved = self.base.move_entity(world_map);
            self.update_fall_state(world_map, moved.dy, rand);

            self.base.motion.x *= drag;
            self.base.motion.y *= drag;
            self.base.motion.z *= drag;
            self.base.motion.y -= LIQUID_GRAVITY;

            let climb = self.base.motion.y + 0.6 - self.base.position.y + before_y;
            if (moved.blocked_x || moved.blocked_z)
                && self.base.is_offset_position_in_liquid(
                    world_map,
                    self.base.motion.x,
                    climb,
                    self.base.motion.z,
                )
            {
                self.base.motion.y = LIQUID_CLIMB_OUT;
            }
        } else {
            let friction: f32 = if was_on_ground {
                physics::ground_friction(
                    world_map,
                    self.base.bounding_box(),
                    self.base.position.x,
                    self.base.position.z,
                    AIR_FRICTION,
                )
            } else {
                AIR_FRICTION
            };
            self.move_flying(
                strafe,
                forward,
                if was_on_ground {
                    physics::walk_acceleration(friction)
                } else {
                    AIR_ACCELERATION
                },
            );

            if self.is_on_ladder(world_map) {
                let cap = world::LADDER_CLIMB_CAP;
                self.base.motion.x = self.base.motion.x.clamp(-cap, cap);
                self.base.motion.z = self.base.motion.z.clamp(-cap, cap);
                self.fall_distance = 0.0;
                self.base.motion.y = self.base.motion.y.max(-cap);
            }

            let moved = self.base.move_entity(world_map);
            self.update_fall_state(world_map, moved.dy, rand);
            if self.base.blocked_horizontally && self.is_on_ladder(world_map) {
                self.base.motion.y = world::LADDER_CLIMB_LIFT;
            }

            self.base.motion.y -= GRAVITY;
            self.base.motion.y *= VERTICAL_DRAG;
            self.base.motion.x *= friction as f64;
            self.base.motion.z *= friction as f64;
        }

        self.prev_limb_swing_amount = self.limb_swing_amount;
        let dx = self.base.position.x - self.base.prev_position.x;
        let dz = self.base.position.z - self.base.prev_position.z;
        let mut swing: f32 = ((dx * dx + dz * dz).sqrt() * 4.0) as f32;
        if swing > 1.0 {
            swing = 1.0;
        }
        self.limb_swing_amount += (swing - self.limb_swing_amount) * 0.4;
        self.limb_swing += self.limb_swing_amount;
    }

    pub fn face_entity(
        &mut self,
        target: Vec3,
        target_eye_height: f64,
        yaw_speed: f32,
        pitch_speed: f32,
    ) {
        let dx = target.x - self.base.position.x;
        let dz = target.z - self.base.position.z;
        let dy = (self.base.position.y + self.eye_height()) - (target.y + target_eye_height);
        let flat = (dx * dx + dz * dz).sqrt();

        let target_yaw = ((dz.atan2(dx) * 180.0 / std::f64::consts::PI) as f32) - 90.0;
        let target_pitch = -((dy.atan2(flat) * 180.0 / std::f64::consts::PI) as f32);

        self.pitch = -turn_towards(self.pitch, target_pitch, pitch_speed);
        self.yaw = turn_towards(self.yaw, target_yaw, yaw_speed);
    }

    pub fn despawn_check(&mut self, players: Players, rand: &mut JavaRandom) {
        if !self.can_despawn {
            return;
        }
        let view = match players.closest_to(self.base.position, -1.0) {
            Some(view) => view,
            None => return,
        };
        let distance_squared = self.distance_squared_to(view.position);

        if distance_squared > DESPAWN_DISTANCE_SQUARED {
            self.dead = true;
        }

        if self.entity_age > PERSISTENT_AGE && rand.next_int_bound(800) == 0 {
            if distance_squared < FORGET_DISTANCE_SQUARED {
                self.entity_age = 0;
            } else {
                self.dead = true;
            }
        }
    }

    pub fn idle_action_state(&mut self, players: Players, rand: &mut JavaRandom) {
        self.entity_age += 1;
        self.despawn_check(players, rand);
        self.move_strafing = 0.0;
        self.move_forward = 0.0;

        if rand.next_float() < 0.02 {
            let nearby = players.closest_to(self.base.position, LOOK_RANGE);
            match nearby {
                Some(view) if view.alive => {
                    self.watched_player = Some(view.id);
                    self.look_ticks_left = 10 + rand.next_int_bound(20);
                }
                _ => {
                    self.random_yaw_velocity = (rand.next_float() - 0.5) * 20.0;
                }
            }
        }

        let watched = match self.watched_player {
            Some(id) => players.by_id(id),
            None => None,
        };
        if let Some(view) = watched {
            self.face_entity(view.position, view.eye_height, 10.0, self.look_pitch_speed);
            self.look_ticks_left -= 1;
            if self.look_ticks_left < 0
                || !view.alive
                || self.distance_squared_to(view.position) > LOOK_RANGE * LOOK_RANGE
            {
                self.watched_player = None;
            }
        } else {
            self.watched_player = None;
            if rand.next_float() < 0.05 {
                self.random_yaw_velocity = (rand.next_float() - 0.5) * 20.0;
            }
            self.yaw += self.random_yaw_velocity;
            self.pitch = 0.0;
        }

        if self.base.in_water || self.in_lava {
            self.is_jumping = rand.next_float() < 0.8;
        }
    }

    pub fn find_wander_path(&mut self, world_map: &World, rand: &mut JavaRandom) {
        let mut best_weight: f32 = -99999.0;
        let mut best: Option<[i32; 3]> = None;

        for _ in 0..10 {
            let x = util::floor_double(self.base.position.x + rand.next_int_bound(13) as f64 - 6.0);
            let y = util::floor_double(self.base.position.y + rand.next_int_bound(7) as f64 - 3.0);
            let z = util::floor_double(self.base.position.z + rand.next_int_bound(13) as f64 - 6.0);
            let weight = (self.path_weight)(world_map, BlockPos::new(x, y, z));
            if weight > best_weight {
                best_weight = weight;
                best = Some([x, y, z]);
            }
        }

        let target = match best {
            Some(target) => target,
            None => return,
        };
        let found = world::pathfinder::to_block(
            world_map,
            self.path_mob(),
            BlockPos::new(target[0], target[1], target[2]),
            WANDER_RADIUS,
        );
        self.set_path(found);
    }

    pub fn follow_path(&mut self, rand: &mut JavaRandom, chase: Option<Chase>) {
        let feet_y: f64 = util::floor_double(self.base.bounding_box().min_y + 0.5) as f64;
        let reach = self.base.width * 2.0;

        let mut node: Option<Vec3> = Some(self.path.as_ref().unwrap().position(self.path_mob()));
        while let Some(position) = node {
            let dx = position.x - self.base.position.x;
            let dz = position.z - self.base.position.z;
            if dx * dx + dz * dz >= reach * reach {
                break;
            }

            self.path.as_mut().unwrap().increment_index();
            if self.path.as_ref().unwrap().is_finished() {
                node = None;
                self.clear_path();
            } else {
                node = Some(self.path.as_ref().unwrap().position(self.path_mob()));
            }
        }

        self.is_jumping = false;
        if let Some(position) = node {
            let dx = position.x - self.base.position.x;
            let dz = position.z - self.base.position.z;
            let dy = position.y - feet_y;

            let target_yaw = ((dz.atan2(dx) * 180.0 / std::f64::consts::PI) as f32) - 90.0;
            self.move_forward = self.move_speed;
            self.yaw += entity::wrap_degrees(target_yaw - self.yaw).clamp(-30.0, 30.0);

            if let Some(target) = chase {
                if target.ceased {
                    let to_x = target.position.x - self.base.position.x;
                    let to_z = target.position.z - self.base.position.z;
                    let held_yaw = self.yaw;
                    self.yaw = ((to_z.atan2(to_x) * 180.0 / std::f64::consts::PI) as f32) - 90.0;
                    let swing = (held_yaw - self.yaw + 90.0) * std::f32::consts::PI / 180.0;
                    self.move_strafing = -util::sin(swing) * self.move_forward;
                    self.move_forward = util::cos(swing) * self.move_forward;
                }
            }

            if dy > 0.0 {
                self.is_jumping = true;
            }
        }

        if let Some(target) = chase {
            self.face_entity(target.position, target.eye_height, 30.0, 30.0);
        }

        if self.base.blocked_horizontally && self.path.is_none() {
            self.is_jumping = true;
        }
        if rand.next_float() < 0.8 && (self.base.in_water || self.in_lava) {
            self.is_jumping = true;
        }
    }

    fn update_fire_and_water(&mut self, world_map: &World, rand: &mut JavaRandom) {
        self.base.update_water_state(world_map);
        if self.base.in_water {
            self.fall_distance = 0.0;
            self.fire = 0;
        }

        if self.fire > 0 {
            if self.immune_to_fire {
                self.fire = (self.fire - FIREPROOF_COOLING).max(0);
            } else {
                if self.fire % 20 == 0 {
                    self.hurt(world_map, BURN_DAMAGE, None, rand);
                }
                self.fire -= 1;
            }
        }

        self.in_lava = physics::is_in_lava(world_map, self.base.bounding_box());
        if self.in_lava && !self.immune_to_fire {
            self.hurt(world_map, LAVA_DAMAGE, None, rand);
            self.fire = LAVA_FIRE_TICKS;
        }

        if self.base.position.y < VOID_FLOOR {
            self.hurt(world_map, VOID_DAMAGE, None, rand);
        }
    }

    fn hurt_in_fire(&mut self, world_map: &World, rand: &mut JavaRandom) {
        let burning = physics::is_bounding_box_burning(world_map, self.base.bounding_box());
        if burning && !self.immune_to_fire {
            self.hurt(world_map, BURN_DAMAGE, None, rand);
        }

        let wet = self.is_wet(world_map);
        if entity::step_fire_contact(&mut self.fire, FIRE_RESISTANCE, burning, wet)
            == entity::FireContact::Sizzled
        {
            world_map.play_sound_effect(
                self.base.position,
                assets::sounds::random::FIZZ,
                EXTINGUISH_VOLUME,
                EXTINGUISH_PITCH_BASE + (rand.next_float() - rand.next_float()) * 0.4,
            );
        }
    }

    fn is_wet(&self, world_map: &World) -> bool {
        if self.base.in_water {
            return true;
        }
        world_map.can_block_be_rained_on(BlockPos::new(
            util::floor_double(self.base.position.x),
            util::floor_double(self.base.position.y),
            util::floor_double(self.base.position.z),
        ))
    }

    fn update_breathing(&mut self, world_map: &World, rand: &mut JavaRandom) {
        let eye = self.eye_position();
        if self.is_alive()
            && physics::is_inside_water(world_map, eye.x, eye.y, eye.z)
            && !self.breathes_underwater
        {
            self.air -= 1;
            if self.air == -20 {
                self.air = 0;
                self.drowned = true;
                self.hurt(world_map, DROWN_DAMAGE, None, rand);
            }
            self.fire = 0;
            return;
        }
        self.air = MAX_AIR;
    }

    pub fn tick(&mut self, world_map: &World, players: Players, rand: &mut JavaRandom) {
        self.base.begin_tick();
        self.drowned = false;
        self.last_fall = 0.0;

        let talked = self.living_sound_time;
        self.living_sound_time += 1;
        if rand.next_int_bound(LIVING_SOUND_ROLL) < talked {
            self.living_sound_time = -self.talk_interval;
            self.play_living_sound(world_map, rand);
        }

        self.update_fire_and_water(world_map, rand);

        if self.is_alive() && self.is_inside_opaque_block(world_map) {
            self.hurt(world_map, SUFFOCATION_DAMAGE, None, rand);
        }
        self.update_breathing(world_map, rand);

        if self.hurt_time > 0 {
            self.hurt_time -= 1;
        }
        if self.hurt_resistance > 0 {
            self.hurt_resistance -= 1;
        }

        if self.health <= 0 {
            self.death_time += 1;
            if self.death_time > DEATH_TICKS {
                self.dead = true;
            }
        }

        self.prev_render_yaw = self.render_yaw;
        self.prev_yaw = self.yaw;
        self.prev_pitch = self.pitch;

        self.step_remote();

        if self.health <= 0 {
            self.is_jumping = false;
            self.move_strafing = 0.0;
            self.move_forward = 0.0;
            self.random_yaw_velocity = 0.0;
            self.clear_path();
        } else if self.base.remote.is_none() {
            let action = self.action_state;
            action(self, world_map, players, rand);
        }

        if self.is_jumping {
            if self.base.in_water || self.in_lava {
                self.base.motion.y += LIQUID_PADDLE;
            } else if self.base.on_ground {
                self.base.motion.y = JUMP_VELOCITY;
            }
        }

        self.move_strafing *= 0.98;
        self.move_forward *= 0.98;
        self.random_yaw_velocity *= 0.9;
        let strafe = self.move_strafing;
        let forward = self.move_forward;
        self.move_with_heading(world_map, strafe, forward, rand);
        self.hurt_in_fire(world_map, rand);
        let after_move = self.after_move;
        after_move(self, world_map, rand);

        self.update_render_yaw();
    }

    /// Port of the `Entity.stepRemote` generic helper, specialized to Animal.
    fn step_remote(&mut self) {
        let mut target = match self.base.remote {
            Some(target) => target,
            None => return,
        };
        if target.increments <= 0 {
            return;
        }

        let steps: f64 = target.increments as f64;
        let x = self.base.position.x + (target.position.x - self.base.position.x) / steps;
        let y = self.base.position.y + (target.position.y - self.base.position.y) / steps;
        let z = self.base.position.z + (target.position.z - self.base.position.z) / steps;

        let mut turn = target.yaw - self.yaw as f64;
        while turn < -180.0 {
            turn += 360.0;
        }
        while turn >= 180.0 {
            turn -= 360.0;
        }

        self.yaw = (self.yaw as f64 + turn / steps) as f32;
        self.pitch = (self.pitch as f64 + (target.pitch - self.pitch as f64) / steps) as f32;

        target.increments -= 1;
        self.base.position = Vec3::new(x, y, z);
        self.base.remote = Some(target);
    }

    /// Port of the `Entity.updateRenderYaw` generic helper, specialized to
    /// Animal.
    fn update_render_yaw(&mut self) {
        let dx = self.base.position.x - self.base.prev_position.x;
        let dz = self.base.position.z - self.base.prev_position.z;
        let travelled: f32 = (dx * dx + dz * dz).sqrt() as f32;

        let mut facing = self.render_yaw;
        if travelled > 0.05 {
            facing = ((dz.atan2(dx) * 180.0 / std::f64::consts::PI) as f32) - 90.0;
        }

        self.render_yaw += entity::wrap_degrees(facing - self.render_yaw) * 0.3;

        let mut offset = entity::wrap_degrees(self.yaw - self.render_yaw);
        offset = offset.clamp(-75.0, 75.0);
        self.render_yaw = self.yaw - offset;
        if offset * offset > 2500.0 {
            self.render_yaw += offset * 0.2;
        }

        while self.yaw - self.prev_yaw < -180.0 {
            self.prev_yaw -= 360.0;
        }
        while self.yaw - self.prev_yaw >= 180.0 {
            self.prev_yaw += 360.0;
        }
        while self.render_yaw - self.prev_render_yaw < -180.0 {
            self.prev_render_yaw -= 360.0;
        }
        while self.render_yaw - self.prev_render_yaw >= 180.0 {
            self.prev_render_yaw += 360.0;
        }
        while self.pitch - self.prev_pitch < -180.0 {
            self.prev_pitch -= 360.0;
        }
        while self.pitch - self.prev_pitch >= 180.0 {
            self.prev_pitch += 360.0;
        }
    }

    pub fn to_record(&self) -> world::entity_nbt::Living {
        world::entity_nbt::Living {
            position: Vec3::new(
                self.base.position.x,
                self.base.position.y + self.base.y_size,
                self.base.position.z,
            ),
            motion: self.base.motion,
            yaw: self.yaw,
            pitch: self.pitch,
            fall_distance: self.fall_distance,
            fire: self.fire as i16,
            air: self.air as i16,
            on_ground: self.base.on_ground,
            health: self.health as i16,
            hurt_time: self.hurt_time as i16,
            death_time: self.death_time as i16,
        }
    }

    pub fn restore(&mut self, record: world::entity_nbt::Living) {
        self.base.motion = record.motion;
        self.base.on_ground = record.on_ground;
        self.yaw = record.yaw;
        self.prev_yaw = record.yaw;
        self.render_yaw = record.yaw;
        self.prev_render_yaw = record.yaw;
        self.pitch = record.pitch;
        self.prev_pitch = record.pitch;
        self.fall_distance = record.fall_distance;
        self.fire = record.fire as i32;
        self.air = record.air as i32;
        self.health = record.health as i32;
        self.hurt_time = record.hurt_time as i32;
        self.death_time = record.death_time as i32;
    }

    pub fn render_yaw(&self, partial_ticks: f32) -> f32 {
        self.prev_render_yaw + (self.render_yaw - self.prev_render_yaw) * partial_ticks
    }

    pub fn head_yaw(&self, partial_ticks: f32) -> f32 {
        let yaw = self.prev_yaw + (self.yaw - self.prev_yaw) * partial_ticks;
        yaw - self.render_yaw(partial_ticks)
    }

    pub fn head_pitch(&self, partial_ticks: f32) -> f32 {
        self.prev_pitch + (self.pitch - self.prev_pitch) * partial_ticks
    }

    pub fn limb_swing_amount(&self, partial_ticks: f32) -> f32 {
        let amount = self.prev_limb_swing_amount
            + (self.limb_swing_amount - self.prev_limb_swing_amount) * partial_ticks;
        amount.min(1.0)
    }

    pub fn limb_swing_phase(&self, partial_ticks: f32) -> f32 {
        self.limb_swing - self.limb_swing_amount * (1.0 - partial_ticks)
    }

    pub fn death_tilt(&self, partial_ticks: f32) -> f32 {
        if self.death_time == 0 {
            return 0.0;
        }
        let progress = (self.death_time as f32 + partial_ticks - 1.0) / 20.0 * 1.6;
        progress.sqrt().min(1.0) * self.death_max_rotation
    }
}

fn update_action_state(
    animal: &mut Animal,
    world_map: &World,
    players: Players,
    rand: &mut JavaRandom,
) {
    let wants_new_path = if animal.path.is_none() {
        rand.next_int_bound(80) == 0 || rand.next_int_bound(80) == 0
    } else {
        rand.next_int_bound(80) == 0
    };
    if wants_new_path {
        animal.find_wander_path(world_map, rand);
    }

    animal.pitch = 0.0;

    if animal.path.is_some() && rand.next_int_bound(100) != 0 {
        animal.follow_path(rand, None);
    } else {
        animal.idle_action_state(players, rand);
        animal.clear_path();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::sync::atomic::{AtomicU32, Ordering};

    static DEATH_COUNT: AtomicU32 = AtomicU32::new(0);

    fn count_deaths(_: &mut Animal, _: &mut JavaRandom) {
        DEATH_COUNT.fetch_add(1, Ordering::SeqCst);
    }

    fn approx(expected: f64, actual: f64, tolerance: f64) {
        assert!(
            (expected - actual).abs() <= tolerance,
            "expected {expected}, got {actual}"
        );
    }

    fn approx_f32(expected: f32, actual: f32, tolerance: f32) {
        assert!(
            (expected - actual).abs() <= tolerance,
            "expected {expected}, got {actual}"
        );
    }

    fn test_spec() -> Spec {
        Spec {
            width: 0.9,
            height: 0.9,
            ..Spec::default()
        }
    }

    fn test_animal(position: Vec3) -> Animal {
        spawn(position, test_spec())
    }

    fn grass_world() -> World {
        let mut w = World::new();

        let mut chunk_x: i32 = -1;
        while chunk_x <= 1 {
            let mut chunk_z: i32 = -1;
            while chunk_z <= 1 {
                let chunk = w.create_chunk(chunk_x, chunk_z);
                for x in 0..world::CHUNK_WIDTH as u32 {
                    for z in 0..world::CHUNK_WIDTH as u32 {
                        chunk.set_block(x, 0, z, Block::Grass);
                        chunk.set_sky_light(x, 1, z, 15);
                    }
                }
                chunk_z += 1;
            }
            chunk_x += 1;
        }
        w
    }

    #[test]
    fn gravity_pulls_a_spawned_animal_down() {
        let w = world::testing::flat_world(1);

        let mut rand = JavaRandom::new(0);
        let mut animal = test_animal(Vec3::new(8.0, 5.0, 8.0));

        animal.tick(&w, Players::default(), &mut rand);
        approx(-0.0784, animal.base.motion.y, 1.0e-9);

        animal.tick(&w, Players::default(), &mut rand);
        assert!(animal.base.position.y < 5.0);
    }

    #[test]
    fn an_animal_on_grass_eventually_picks_a_path_and_walks_it() {
        let w = grass_world();

        let mut rand = JavaRandom::new(7);
        let mut animal = test_animal(Vec3::new(8.5, 1.0, 8.5));
        animal.base.on_ground = true;

        let mut walked = false;
        for _ in 0..400 {
            animal.tick(&w, Players::default(), &mut rand);
            if animal.path.is_some() {
                walked = true;
            }
        }

        assert!(walked);
        assert!(animal.base.position.x != 8.5 || animal.base.position.z != 8.5);
    }

    #[test]
    fn a_wandering_animal_walks_along_the_surface_rather_than_sinking_or_floating() {
        let w = grass_world();

        let mut rand = JavaRandom::new(3);
        let mut animal = test_animal(Vec3::new(8.5, 1.0, 8.5));
        animal.base.on_ground = true;

        for _ in 0..200 {
            animal.tick(&w, Players::default(), &mut rand);

            approx(1.0, animal.base.position.y, 1.0e-6);
        }
    }

    #[test]
    fn damage_inside_the_invulnerability_window_only_counts_what_exceeds_the_last_hit() {
        let w = World::new();
        let mut rand = JavaRandom::new(0);
        let mut animal = test_animal(Vec3::new(8.0, 1.0, 8.0));

        assert!(animal.hurt(&w, 3, None, &mut rand));
        assert_eq!(7, animal.health);
        assert_eq!(10, animal.hurt_time);

        assert!(!animal.hurt(&w, 2, None, &mut rand));
        assert_eq!(7, animal.health);

        assert!(animal.hurt(&w, 5, None, &mut rand));
        assert_eq!(5, animal.health);
    }

    #[test]
    fn a_hit_from_a_known_source_knocks_the_animal_away_from_it() {
        let w = World::new();
        let mut rand = JavaRandom::new(0);
        let mut animal = test_animal(Vec3::new(8.0, 1.0, 8.0));

        animal.hurt(
            &w,
            1,
            Some(Attacker {
                position: Vec3::new(6.0, 1.0, 8.0),
                ..Attacker::default()
            }),
            &mut rand,
        );

        assert!(animal.base.motion.x > 0.0);
        approx(0.4, animal.base.motion.y, 1.0e-9);
    }

    #[test]
    fn the_death_hook_runs_once_on_the_hit_that_empties_the_health_bar() {
        let w = World::new();
        let mut rand = JavaRandom::new(0);
        let mut animal = test_animal(Vec3::new(8.0, 1.0, 8.0));
        animal.on_death = count_deaths;
        DEATH_COUNT.store(0, Ordering::SeqCst);

        animal.hurt(&w, 4, None, &mut rand);
        assert_eq!(0, DEATH_COUNT.load(Ordering::SeqCst));

        animal.hurt_resistance = 0;
        animal.hurt(&w, DEFAULT_MAX_HEALTH, None, &mut rand);
        assert_eq!(1, DEATH_COUNT.load(Ordering::SeqCst));

        animal.hurt_resistance = 0;
        animal.hurt(&w, 4, None, &mut rand);
        assert_eq!(1, DEATH_COUNT.load(Ordering::SeqCst));
    }

    #[test]
    fn a_killed_animal_lingers_for_twenty_ticks_before_it_is_removed() {
        let w = world::testing::flat_world(1);

        let mut rand = JavaRandom::new(0);
        let mut animal = test_animal(Vec3::new(8.0, 1.0, 8.0));

        animal.hurt(&w, animal.max_health, None, &mut rand);
        for _ in 0..DEATH_TICKS {
            animal.tick(&w, Players::default(), &mut rand);
            assert!(!animal.dead);
        }

        animal.tick(&w, Players::default(), &mut rand);
        assert!(animal.dead);
    }

    #[test]
    fn a_long_fall_hurts_by_the_distance_beyond_three_blocks() {
        let w = world::testing::flat_world(1);

        let mut rand = JavaRandom::new(0);
        let mut animal = test_animal(Vec3::new(8.5, 20.0, 8.5));

        for _ in 0..100 {
            animal.tick(&w, Players::default(), &mut rand);
            if animal.base.on_ground {
                break;
            }
        }

        assert!(animal.base.on_ground);
        assert!(animal.health < animal.max_health);
        approx_f32(0.0, animal.fall_distance, 1.0e-6);
    }

    #[test]
    fn a_flying_animal_hangs_in_the_air_instead_of_falling_out_of_it() {
        let w = world::testing::flat_world(1);

        let mut rand = JavaRandom::new(0);
        let mut flier = spawn(
            Vec3::new(8.5, 60.0, 8.5),
            Spec {
                width: 4.0,
                height: 4.0,
                movement: Movement::Flying,
                takes_fall_damage: false,
                ..Spec::default()
            },
        );

        for _ in 0..200 {
            flier.tick(&w, Players::default(), &mut rand);
        }

        assert!(!flier.base.on_ground);
        approx(60.0, flier.base.position.y, 1.0e-9);
        assert_eq!(flier.max_health, flier.health);
    }

    #[test]
    fn a_flying_animal_keeps_the_push_it_was_given_bleeding_it_off_at_the_air_friction() {
        let w = world::testing::flat_world(1);

        let mut rand = JavaRandom::new(0);
        let mut flier = spawn(
            Vec3::new(8.5, 60.0, 8.5),
            Spec {
                width: 0.5,
                height: 0.5,
                movement: Movement::Flying,
                takes_fall_damage: false,
                ..Spec::default()
            },
        );
        flier.base.motion.y = 1.0;

        flier.tick(&w, Players::default(), &mut rand);
        approx(61.0, flier.base.position.y, 1.0e-9);
        approx(AIR_FRICTION as f64, flier.base.motion.y, 1.0e-9);
    }

    #[test]
    fn an_animal_that_takes_no_fall_damage_lands_from_any_height_unhurt() {
        let w = world::testing::flat_world(1);

        let mut rand = JavaRandom::new(0);
        let mut animal = spawn(
            Vec3::new(8.5, 60.0, 8.5),
            Spec {
                width: 0.3,
                height: 0.4,
                takes_fall_damage: false,
                ..Spec::default()
            },
        );

        for _ in 0..300 {
            animal.tick(&w, Players::default(), &mut rand);
            if animal.base.on_ground {
                break;
            }
        }

        assert!(animal.base.on_ground);
        assert_eq!(animal.max_health, animal.health);
        approx_f32(0.0, animal.fall_distance, 1.0e-6);
    }

    #[test]
    fn a_short_drop_is_walked_off_without_damage() {
        let w = world::testing::flat_world(1);

        let mut rand = JavaRandom::new(0);
        let mut animal = test_animal(Vec3::new(8.5, 3.5, 8.5));

        for _ in 0..60 {
            animal.tick(&w, Players::default(), &mut rand);
            if animal.base.on_ground {
                break;
            }
        }

        assert!(animal.base.on_ground);
        assert_eq!(animal.max_health, animal.health);
    }

    #[test]
    fn an_animal_held_under_water_drowns_once_its_air_runs_out() {
        let mut w = world::testing::flat_world(6);

        w.set_block(BlockPos::new(8, 1, 8), Block::StationaryWater);

        let mut rand = JavaRandom::new(0);
        let mut animal = test_animal(Vec3::new(8.5, 1.0, 8.5));

        for _ in 0..MAX_AIR {
            animal.tick(&w, Players::default(), &mut rand);
        }
        assert_eq!(animal.max_health, animal.health);
        assert_eq!(0, animal.air);

        for _ in 0..19 {
            animal.tick(&w, Players::default(), &mut rand);
            assert!(!animal.drowned);
        }

        animal.tick(&w, Players::default(), &mut rand);
        assert!(animal.drowned);
        assert_eq!(animal.max_health - DROWN_DAMAGE, animal.health);

        animal.tick(&w, Players::default(), &mut rand);
        assert!(!animal.drowned);
    }

    #[test]
    fn an_animal_in_open_water_swims_up_and_never_drowns() {
        let mut w = world::testing::flat_world(1);

        {
            let chunk = w.get_chunk_mut(0, 0).unwrap();
            for x in 0..world::CHUNK_WIDTH as u32 {
                for z in 0..world::CHUNK_WIDTH as u32 {
                    let mut y: u32 = 1;
                    while y < 6 {
                        chunk.set_block(x, y, z, Block::StationaryWater);
                        y += 1;
                    }
                }
            }
        }

        let mut rand = JavaRandom::new(0);
        let mut animal = test_animal(Vec3::new(8.5, 1.0, 8.5));

        for _ in 0..(MAX_AIR + 100) {
            animal.tick(&w, Players::default(), &mut rand);
        }

        assert_eq!(animal.max_health, animal.health);
        assert!(animal.base.position.y > 4.0);
    }

    #[test]
    fn an_animal_buried_in_stone_suffocates() {
        let w = world::testing::flat_world(6);

        let mut rand = JavaRandom::new(0);
        let mut animal = test_animal(Vec3::new(8.5, 3.0, 8.5));

        animal.tick(&w, Players::default(), &mut rand);
        assert_eq!(animal.max_health - SUFFOCATION_DAMAGE, animal.health);
    }

    #[test]
    fn an_animal_standing_in_lava_catches_fire_and_burns() {
        let mut w = world::testing::flat_world(1);

        {
            let chunk = w.get_chunk_mut(0, 0).unwrap();
            for x in 0..world::CHUNK_WIDTH as u32 {
                for z in 0..world::CHUNK_WIDTH as u32 {
                    chunk.set_block(x, 1, z, Block::StationaryLava);
                }
            }
        }

        let mut rand = JavaRandom::new(0);
        let mut animal = test_animal(Vec3::new(8.5, 1.0, 8.5));

        animal.tick(&w, Players::default(), &mut rand);
        assert_eq!(animal.max_health - LAVA_DAMAGE, animal.health);
        assert!(animal.fire > 0);
    }

    #[test]
    fn an_animal_in_a_fire_block_is_scorched_and_catches_alight_once_its_resistance_runs_out() {
        let mut w = world::testing::flat_world(1);

        let mut rand = JavaRandom::new(0);
        let mut animal = test_animal(Vec3::new(8.5, 1.0, 8.5));

        animal.tick(&w, Players::default(), &mut rand);
        assert_eq!(-FIRE_RESISTANCE, animal.fire);
        assert_eq!(animal.max_health, animal.health);

        w.set_block(BlockPos::new(8, 1, 8), Block::Fire);
        animal.tick(&w, Players::default(), &mut rand);
        assert_eq!(entity::CAUGHT_FIRE_TICKS, animal.fire);
        assert_eq!(animal.max_health - BURN_DAMAGE, animal.health);
    }

    #[test]
    fn rain_sizzles_a_burning_animal_out() {
        let mut w = world::testing::flat_world(1);
        w.weather.raining = true;
        w.weather.rain_strength = 1.0;

        {
            let chunk = w.get_chunk_mut(0, 0).unwrap();
            for x in 0..world::CHUNK_WIDTH as u32 {
                for z in 0..world::CHUNK_WIDTH as u32 {
                    chunk.set_climate(x, z, 0.7, 0.8);
                }
            }
        }
        assert!(w.can_block_be_rained_on(BlockPos::new(8, 1, 8)));

        let mut rand = JavaRandom::new(0);
        let mut animal = test_animal(Vec3::new(8.5, 1.0, 8.5));
        animal.fire = LAVA_FIRE_TICKS;

        animal.tick(&w, Players::default(), &mut rand);
        assert_eq!(-FIRE_RESISTANCE, animal.fire);
    }

    #[test]
    fn an_animal_far_from_the_player_despawns() {
        let w = world::testing::flat_world(1);

        let mut rand = JavaRandom::new(0);
        let mut animal = test_animal(Vec3::new(8.5, 1.0, 8.5));

        let far_away = PlayerView {
            position: Vec3::new(8.5, 1.0, 400.0),
            eye_height: 1.62,
            alive: true,
            ..PlayerView::default()
        };
        for _ in 0..200 {
            animal.tick(&w, Players::one(&far_away), &mut rand);
            if animal.dead {
                break;
            }
        }

        assert!(animal.dead);
    }

    #[test]
    fn an_animal_near_the_player_is_kept_alive_however_old_it_gets() {
        let w = grass_world();

        let mut rand = JavaRandom::new(5);
        let mut animal = test_animal(Vec3::new(8.5, 1.0, 8.5));
        animal.entity_age = 5000;

        let nearby = PlayerView {
            position: Vec3::new(10.5, 1.0, 8.5),
            eye_height: 1.62,
            alive: true,
            ..PlayerView::default()
        };
        for _ in 0..600 {
            animal.tick(&w, Players::one(&nearby), &mut rand);
        }

        assert!(!animal.dead);
    }

    #[test]
    fn an_idle_animal_turns_to_watch_a_player_who_walks_up_to_it() {
        let w = world::testing::flat_world(1);

        let mut rand = JavaRandom::new(2);
        let mut animal = test_animal(Vec3::new(8.5, 1.0, 8.5));
        animal.base.on_ground = true;

        let nearby = PlayerView {
            position: Vec3::new(11.5, 1.0, 8.5),
            eye_height: 1.62,
            alive: true,
            ..PlayerView::default()
        };
        let mut watched = false;
        for _ in 0..300 {
            animal.tick(&w, Players::one(&nearby), &mut rand);
            if animal.watched_player.is_some() {
                watched = true;
            }
        }

        assert!(watched);
    }

    #[test]
    fn an_animal_only_spawns_on_lit_grass() {
        let mut w = grass_world();

        let on_grass = test_animal(Vec3::new(8.5, 1.0, 8.5));
        assert!(on_grass.can_spawn_here(&w));

        w.get_chunk_mut(0, 0)
            .unwrap()
            .set_block(8, 0, 8, Block::Stone);
        assert!(!on_grass.can_spawn_here(&w));

        w.get_chunk_mut(0, 0)
            .unwrap()
            .set_block(8, 0, 8, Block::Grass);
        w.get_chunk_mut(0, 0).unwrap().set_sky_light(8, 1, 8, 4);
        assert!(!on_grass.can_spawn_here(&w));
    }

    #[test]
    fn a_taller_animal_needs_the_headroom_its_own_height_asks_for() {
        let mut w = grass_world();

        w.set_block(BlockPos::new(8, 2, 8), Block::Stone);

        let short = spawn(
            Vec3::new(8.5, 1.0, 8.5),
            Spec {
                width: 0.9,
                height: 0.9,
                ..Spec::default()
            },
        );
        let tall = spawn(
            Vec3::new(8.5, 1.0, 8.5),
            Spec {
                width: 0.9,
                height: 1.3,
                ..Spec::default()
            },
        );

        assert!(short.can_spawn_here(&w));
        assert!(!tall.can_spawn_here(&w));
    }

    #[test]
    fn the_death_tilt_rolls_the_corpse_onto_its_side_over_the_death_animation() {
        let mut animal = test_animal(Vec3::new(8.0, 1.0, 8.0));

        approx_f32(0.0, animal.death_tilt(0.0), 1.0e-6);

        animal.death_time = 1;
        assert!(animal.death_tilt(1.0) > 0.0);

        animal.death_time = DEATH_TICKS;
        approx_f32(90.0, animal.death_tilt(1.0), 1.0e-6);
    }

    #[test]
    fn an_animal_walks_the_way_it_is_facing() {
        let mut north = test_animal(Vec3::new(8.0, 1.0, 8.0));
        north.yaw = 0.0;
        north.move_flying(0.0, DEFAULT_MOVE_SPEED, GROUND_ACCELERATION);
        assert!(north.base.motion.z > 0.0);
        approx(0.0, north.base.motion.x, 1.0e-6);

        let mut west = test_animal(Vec3::new(8.0, 1.0, 8.0));
        west.yaw = 90.0;
        west.move_flying(0.0, DEFAULT_MOVE_SPEED, GROUND_ACCELERATION);
        assert!(west.base.motion.x < 0.0);
        approx(0.0, west.base.motion.z, 1.0e-6);
    }

    fn view_at(id: entity::Id, x: f64, z: f64) -> PlayerView {
        PlayerView {
            id,
            position: Vec3::new(x, 1.0, z),
            eye_height: 1.62,
            alive: true,
            ..PlayerView::default()
        }
    }

    #[test]
    fn the_closest_player_is_the_nearest_one_inside_the_range_and_none_beyond_it() {
        let views = [
            view_at(1, 20.0, 0.0),
            view_at(2, 4.0, 0.0),
            view_at(3, 9.0, 0.0),
        ];
        let players = Players::of(&views);
        let origin = Vec3::new(0.0, 1.0, 0.0);

        assert_eq!(2, players.closest_to(origin, -1.0).unwrap().id);
        assert_eq!(2, players.closest_to(origin, 10.0).unwrap().id);
        assert!(players.closest_to(origin, 3.0).is_none());

        let far = Vec3::new(18.0, 1.0, 0.0);
        assert_eq!(1, players.closest_to(far, -1.0).unwrap().id);
    }

    #[test]
    fn an_animal_watches_whichever_player_is_nearer_and_forgets_one_that_walks_away() {
        let w = world::testing::flat_world(1);

        let mut rand = JavaRandom::new(2);
        let mut animal = test_animal(Vec3::new(8.5, 1.0, 8.5));
        animal.base.on_ground = true;

        let mut views = [view_at(1, 40.5, 8.5), view_at(2, 11.5, 8.5)];

        let mut watched: Option<entity::Id> = None;
        {
            let players = Players::of(&views);
            for _ in 0..300 {
                animal.tick(&w, players, &mut rand);
                if let Some(id) = animal.watched_player {
                    watched = Some(id);
                }
            }
        }
        assert_eq!(2, watched.unwrap());

        views[1] = view_at(2, 400.5, 8.5);
        let players = Players::of(&views);
        for _ in 0..40 {
            animal.tick(&w, players, &mut rand);
        }
        assert!(animal.watched_player.is_none());
    }

    #[test]
    fn an_animal_beside_one_player_is_kept_alive_however_far_the_other_has_wandered() {
        let w = world::testing::flat_world(1);

        let mut rand = JavaRandom::new(0);
        let mut animal = test_animal(Vec3::new(8.5, 1.0, 8.5));

        let views = [view_at(1, 8.5, 900.0), view_at(2, 10.5, 8.5)];
        for _ in 0..200 {
            animal.tick(&w, Players::of(&views), &mut rand);
            if animal.dead {
                break;
            }
        }

        assert!(!animal.dead);
    }

    #[test]
    fn an_animal_every_player_has_left_behind_despawns() {
        let w = world::testing::flat_world(1);

        let mut rand = JavaRandom::new(0);
        let mut animal = test_animal(Vec3::new(8.5, 1.0, 8.5));

        let views = [view_at(1, 8.5, 900.0), view_at(2, 900.0, 8.5)];
        for _ in 0..200 {
            animal.tick(&w, Players::of(&views), &mut rand);
            if animal.dead {
                break;
            }
        }

        assert!(animal.dead);
    }

    #[test]
    fn a_landing_records_how_far_it_fell_and_only_for_the_tick_it_lands_on() {
        let w = world::testing::flat_world(1);

        let mut rand = JavaRandom::new(0);
        let mut animal = test_animal(Vec3::new(8.5, 20.0, 8.5));

        let mut landed: f32 = 0.0;
        for _ in 0..200 {
            animal.tick(&w, Players::default(), &mut rand);
            if animal.last_fall > 0.0 {
                landed = animal.last_fall;
                break;
            }
        }

        assert!(landed > 3.0);
        assert!(animal.base.on_ground);

        animal.tick(&w, Players::default(), &mut rand);
        assert_eq!(0.0, animal.last_fall);
    }
}
